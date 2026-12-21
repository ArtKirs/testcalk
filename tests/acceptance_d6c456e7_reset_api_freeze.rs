//! Интеграционные тесты KAS-D6C456E7 («Сброс в `calk`») — заморозка публичного API, часть 5.
//!
//! Трассировка к секции «Критерии приёмки» задачи (нумерация по порядку пунктов):
//!
//! | Критерий | Статус                                                                        | Покрытие |
//! | -------- | ------------------------------------------------------------------------------- | --------- |
//! | C1       | [уточнить у Оператором] — цели/поведение `reset` не подтверждены                 | HITL#1, тест имитировал бы критерий |
//! | C2       | [уточнить у Оператором] — сценарий и затрагиваемые данные не согласованы          | негативная граница: здесь (`acceptance_c5_reset_sessions_are_isolated_across_threads`) + `acceptance_d6c456e7_reset_unconfirmed_surface.rs` |
//! | C3       | [уточнить у Оператором] — ожидаемые ошибки сброса не заданы                       | HITL#1; негативная граница — в `acceptance_d6c456e7_reset_unconfirmed_surface.rs` |
//! | C4       | [уточнить у Оператором] — проверяемые AC будут сформулированы после уточнения     | HITL#1, тестируется после принятия AC |
//! | C5       | «статус черновика не является AC; реализация внешнего интерфейса не допускается до HITL#1» | здесь — заморозка публичного API + изоляция сессий в потоках |
//!
//! Существующее покрытие KAS-D6C456E7 (не дублируется):
//! * `tests/acceptance_d6c456e7_reset_pending.rs` — маркировка черновика в README, отсутствие
//!   CLI-интерфейса сброса, ограниченность reset-точек входа, неизменность подтверждённого ядра;
//! * `tests/acceptance_d6c456e7_reset_draft_boundaries.rs` — локальность сброса, сходимость
//!   примера README с кодом, «сбросовые» слова как legacy-ошибки, снимки ядра;
//! * `tests/acceptance_d6c456e7_reset_surface_guards.rs` — bool-статус сброса, синонимы-точки
//!   входа, маркировка тестов в README, экраны CLI;
//! * `tests/acceptance_d6c456e7_reset_unconfirmed_surface.rs` — неизобретённый контракт ошибок,
//!   in-memory область сброса,stdin/env-триггеры, маркировка кода;
//! * `tests/reset.rs` — черновой поведенческий контракт `Calculator::reset` (фиксация
//!   ПРЕДПОЛОЖЕНИЯ до HITL#1, не принятые acceptance criteria).
//!
//! Что добавляет этот файл (запрет C5 в форме **заморозки публичной поверхности**):
//! 1. `acceptance_c5_public_api_surface_frozen_until_hitl1` — верхний публичный слой `lib.rs`
//!    (реэкспорты, функции, константы, модули) обязан совпадать с зафиксированным набором:
//!    любой новый имя-экспорт (например `ResetPolicy`, `reset_session`) до решения Оператора —
//!    расширение неподтверждённого контракта;
//! 2. `acceptance_c5_calculator_public_methods_frozen_until_hitl1` — набор `pub fn` сессии
//!    ограничен `{new, evaluate, last_result, history, is_empty, reset}`: мутаторы
//!    (`set_*`, `undo`, `clear_history`, …) появились бы только как реализация неподтверждённого
//!    объёма C1–C3;
//! 3. `acceptance_c5_reset_sessions_are_isolated_across_threads` — интеграционный уровень
//!    (публичный API из внешнего crate): сессии в параллельных потоках не разделяют состояние,
//!    черновой сброс односторонний и идемпотентен в каждом потоке (до C2 «параллельные вызовы»
//!    не согласованы — закрепляется только отсутствие скрытого общего состояния);
//! 4. `acceptance_c5_readme_architecture_rows_match_public_surface` — таблица «Архитектура
//!    (слои)» README описывает ровно зафиксированный публичный API и маркирует
//!    `Calculator::reset` черновиком KAS-D6C456E7 (доки не отстают от границы C5).
//!
//! Примечание окружения: запуск `cargo test` в текущей песочнице невозможен — отсутствует
//! линковщик/системная libc (`cc`, `gcc`, `clang` не найдены; musl-std не установлен).
//! Компиляция (типизация) всех целей подтверждена `cargo check --workspace --all-targets`.

use std::collections::BTreeSet;
use std::path::Path;

use calk::Calculator;

// ---------------------------------------------------------------------------
// Хелперы
// ---------------------------------------------------------------------------

/// Текст исходника без комментариев (строчные `//` и блочные `/* */` с вложенностью).
fn strip_comments(source: &str) -> String {
    let characters: Vec<char> = source.chars().collect();
    let mut code = String::new();
    let mut index = 0usize;
    let mut block_depth = 0usize;
    while index < characters.len() {
        let current = characters[index];
        let next = characters.get(index + 1).copied();
        if block_depth == 0 && current == '/' && next == Some('/') {
            while index < characters.len() && characters[index] != '\n' {
                index += 1;
            }
            continue;
        }
        if block_depth == 0 && current == '/' && next == Some('*') {
            block_depth = 1;
            index += 2;
            continue;
        }
        if block_depth > 0 {
            if current == '/' && next == Some('*') {
                block_depth += 1;
                index += 2;
                continue;
            }
            if current == '*' && next == Some('/') {
                block_depth -= 1;
                index += 2;
                continue;
            }
            index += 1;
            continue;
        }
        // Символьные/строчные литералы в коде тривиального сканера не встречаются в
        // сканируемых декларациях; перевод строки сохраняем для читаемости ошибок.
        code.push(current);
        index += 1;
    }
    code
}

/// Идентификатор сразу после `prefix` в строке-объявлении.
fn identifier_after(statement: &str, prefix: &str) -> Option<String> {
    let rest = statement.strip_prefix(prefix)?.trim_start();
    let name: String = rest
        .chars()
        .take_while(|character| character.is_ascii_alphanumeric() || *character == '_')
        .collect();
    (!name.is_empty()).then_some(name)
}

/// Имена из `pub use …` (в том числе групп `{ a, b as c }` и многострочных — скан идёт
/// по объявлениям, а не по строкам).
fn names_from_pub_use(statement: &str) -> Vec<String> {
    let path = &statement["pub use".len()..];
    let tail = match path.rfind("::") {
        Some(position) => &path[position + 2..],
        None => path,
    }
    .trim();
    let inner = match tail.strip_prefix('{') {
        Some(open) => open.strip_suffix('}').unwrap_or(open),
        None => tail,
    };
    inner
        .split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(|entry| match entry.split_once(" as ") {
            Some((_, renamed)) => renamed.trim().to_owned(),
            None => entry.to_owned(),
        })
        .collect()
}

/// Публичные верхнего уровня имена `lib.rs`: `(элементы, модули)`.
///
/// Элементы — реэкспорты, `pub fn`, `pub const`, а также любые иные публичные объявления
/// (`pub struct`/`pub enum`/`pub trait`/`pub static`/`pub type`): появление такого имени
/// в lib.rs тоже считается расширением API и должно «ломать» снимок.
fn top_level_public_items(lib_source: &str) -> (BTreeSet<String>, BTreeSet<String>) {
    let code = strip_comments(lib_source);
    let mut items = BTreeSet::new();
    let mut modules = BTreeSet::new();
    for raw_statement in code.split(';') {
        let statement = raw_statement.trim();
        if statement.is_empty() {
            continue;
        }
        if statement.starts_with("pub use ") {
            items.extend(names_from_pub_use(statement));
        } else if let Some(name) = identifier_after(statement, "pub mod ") {
            modules.insert(name);
        } else {
            for prefix in [
                "pub fn ",
                "pub const ",
                "pub static ",
                "pub struct ",
                "pub enum ",
                "pub trait ",
                "pub type ",
            ] {
                if let Some(name) = identifier_after(statement, prefix) {
                    items.insert(name);
                    break;
                }
            }
        }
    }
    (items, modules)
}

// ---------------------------------------------------------------------------
// C5-13: верхний публичный API заморожен (любой новый экспорт — расширение до HITL#1)
// ---------------------------------------------------------------------------

/// Эталонный снимок публичной поверхности crate: сформирован подтверждёнными контрактами
/// предыдущих задач (KAS-1D4E23E7, KAS-6356967E) и черновиком KAS-D6C456E7
/// (`Calculator`, несущий единственный задокументированный `reset`).
fn expected_public_items() -> BTreeSet<&'static str> {
    [
        "BinOp",
        "CalcError",
        "Calculator",
        "Expr",
        "Token",
        "UnaryOp",
        "USAGE_EXIT_CODE",
        "apply",
        "eval",
        "evaluate",
        "parse",
        "placeholder",
        "tokenize",
    ]
    .into_iter()
    .collect()
}

fn expected_public_modules() -> BTreeSet<&'static str> {
    ["ast", "calculator", "error", "eval", "parser", "token"]
        .into_iter()
        .collect()
}

#[test]
fn acceptance_c5_public_api_surface_frozen_until_hitl1() {
    let lib_source = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lib.rs"))
        .expect("не удалось прочитать src/lib.rs");
    let (items, modules) = top_level_public_items(&lib_source);

    let documented: BTreeSet<String> = expected_public_items().into_iter().map(str::to_owned).collect();
    assert_eq!(
        items, documented,
        "публичная поверхность lib.rs разошлась с замороженным снимком: до решения HITL#1 \
         сброс не может добавлять в API новые сущности (ожидались только {documented:?})"
    );

    let declared_modules: BTreeSet<String> = expected_public_modules().into_iter().map(str::to_owned).collect();
    assert_eq!(
        modules, declared_modules,
        "в lib.rs появились новые публичные модули — объём черновика не подтверждён"
    );

    // Черновой сброс не «протёк» в имена верхнего уровня (ни `reset`, ни синонимы).
    for name in &items {
        let lowered = name.to_lowercase();
        for word in ["reset", "clear", "purge", "forget", "wipe", "restore"] {
            assert!(
                !lowered.contains(word),
                "в публичном API появился reset-подобный элемент «{name}» — C1–C3 не подтверждены"
            );
        }
    }
}

// ---------------------------------------------------------------------------
// C5-14: набор публичных методов сессии заморожен (мутаторов сброса нет)
// ---------------------------------------------------------------------------

/// Имена всех `pub fn`-объявлений в исходнике (текстовый скан: `pub fn <имя>`).
fn public_function_names(source: &str) -> Vec<String> {
    const MARKER: &str = "pub fn ";
    let mut names = Vec::new();
    let mut haystack = source;
    while let Some(position) = haystack.find(MARKER) {
        let rest = &haystack[position + MARKER.len()..];
        let name: String = rest
            .chars()
            .take_while(|character| character.is_ascii_alphanumeric() || *character == '_')
            .collect();
        if !name.is_empty() {
            names.push(name);
        }
        haystack = rest;
    }
    names
}

#[test]
fn acceptance_c5_calculator_public_methods_frozen_until_hitl1() {
    let calculator_source =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/calculator.rs"))
            .expect("не удалось прочитать src/calculator.rs");
    let mut found: BTreeSet<String> = public_function_names(&calculator_source).into_iter().collect();

    let documented: BTreeSet<String> = ["new", "evaluate", "last_result", "history", "is_empty", "reset"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    assert_eq!(
        found, documented,
        "публичные методы Calculator разошлись с черновым контрактом: семантика сброса (объект, \
         отменяемость, аудит) не подтверждена Оператором, новые мутаторы/аксессоры запрещены"
    );

    // Точка сброса ровно одна и она названа `reset` (иначе `documented` выше уже бы упал);
    // отдельно страхуем переименование: без `reset` фиксация черновика теряет объект.
    let reset_present = found.remove("reset");
    assert!(reset_present, "Calculator::reset исчез из публичного API до решения HITL#1");
}

// ---------------------------------------------------------------------------
// C2/C5 (негативная граница): интеграционная проверка изоляции сессий в потоках
// ---------------------------------------------------------------------------

/// До согласования C2 в `calk` нет общего состояния: параллельные сессии в разных потоках
/// видят только собственные результаты; черновой сброс локален, идемпотентен и не влияет
/// на свободную функцию [`calk::evaluate`] (unit-аналог в `src/calculator.rs` дополняется
/// проверкой через публичный API crate из внешнего крата).
#[test]
fn acceptance_c5_reset_sessions_are_isolated_across_threads() {
    let thread_count = 4i64;
    let outcomes = std::thread::scope(|scope| {
        let handles: Vec<_> = (1..=thread_count)
            .map(|id| {
                scope.spawn(move || {
                    let mut calculator = Calculator::new();
                    let computed = calculator
                        .evaluate(&format!("{id} * 7"))
                        .expect("выражение корректно");
                    let first_reset = calculator.reset();
                    let second_reset = calculator.reset();
                    let after = calculator.evaluate(&format!("{id} + 1"));
                    (
                        computed,
                        first_reset,
                        second_reset,
                        after.expect("сессия пригодна к использованию после сброса"),
                        calculator.last_result(),
                        calculator.history().to_vec(),
                    )
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().expect("поток с черновым сбросом не паникует"))
            .collect::<Vec<_>>()
    });

    let expected: Vec<(i64, bool, bool, i64, Option<i64>, Vec<i64>)> = (1..=thread_count)
        .map(|id| (id * 7, true, false, id + 1, Some(id + 1), vec![id + 1]))
        .collect();
    assert_eq!(
        outcomes, expected,
        "параллельные сессии разделили состояние или черновой сброс не идемпотентен"
    );

    // Свободный API не затронул потоковый черновой сброс.
    assert_eq!(calk::evaluate("4 * 7"), Ok(28));
    assert_eq!(calk::evaluate("1_000 + 1"), Ok(1001));
}

// ---------------------------------------------------------------------------
// C5-15: таблица «Архитектура (слои)» README описывает замороженную поверхность
// ---------------------------------------------------------------------------

/// Строки markdown-таблиц: вектор ячеек для каждой строки, начинающейся с `|`.
fn table_rows(markdown: &str) -> Vec<Vec<String>> {
    markdown
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with('|'))
        .map(|line| {
            line.trim_matches('|')
                .split('|')
                .map(|cell| cell.trim().to_owned())
                .collect::<Vec<String>>()
        })
        .filter(|cells: &Vec<String>| {
            !cells.iter().all(|cell| cell.is_empty() || cell.starts_with('-'))
        })
        .collect()
}

/// Ячейка без markdown-акцентов (только обратные кавычки).
fn plain(cell: &str) -> String {
    cell.replace('`', "").trim().to_owned()
}

/// Текст секции README, заголовок которой содержит `heading` (до следующего `## `).
fn readme_section(markdown: &str, heading: &str) -> String {
    let mut section = Vec::new();
    let mut inside = false;
    for line in markdown.lines() {
        if line.trim_start().starts_with("## ") {
            if inside {
                break;
            }
            inside = line.contains(heading);
        }
        if inside {
            section.push(line);
        }
    }
    assert!(inside, "в README нет секции с заголовком, содержащим «{heading}»");
    section.join("\n")
}

#[test]
fn acceptance_c5_readme_architecture_rows_match_public_surface() {
    let readme =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("README.md"))
            .expect("не удалось прочитать README.md");
    let section = readme_section(&readme, "Архитектура");
    let rows = table_rows(&section);

    // 1) Строка lib.rs перечисляет только реально существующие публичные имена.
    let lib_row = rows
        .iter()
        .find(|cells| cells.first().is_some_and(|name| plain(name) == "src/lib.rs"))
        .expect("в таблице «Архитектура» нет строки src/lib.rs");
    let joined = lib_row.join(" ");
    let lib_source = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lib.rs"))
        .expect("не удалось прочитать src/lib.rs");
    let (items, _) = top_level_public_items(&lib_source);
    let documented_names: Vec<String> = ["evaluate", "parse", "eval", "apply", "tokenize", "Calculator"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    for name in &documented_names {
        assert!(
            joined.contains(name),
            "строка src/lib.rs не описывает публичный элемент «{name}»: {lib_row:?}"
        );
        assert!(
            items.contains(name),
            "README называет элементом API «{name}», которого нет в замороженном снимке lib.rs"
        );
    }
    // и наоборот: каждый задокументированный для lib.rs имя — из эталонного набора;
    // новое имя в этой строке без обновления кода тест не ломает, но новое имя в lib.rs —
    // ломает (см. acceptance_c5_public_api_surface_frozen_until_hitl1).

    // 2) Строка calculator.rs связывает сброс с черновиком KAS-D6C456E7.
    let calculator_row = rows
        .iter()
        .find(|cells| cells.first().is_some_and(|name| plain(name) == "src/calculator.rs"))
        .expect("в таблице «Архитектура» нет строки src/calculator.rs");
    let joined = calculator_row.join(" ");
    assert!(
        joined.contains("Calculator::reset"),
        "строка src/calculator.rs не называет единственную точку сброса: {calculator_row:?}"
    );
    assert!(
        joined.contains("черновик KAS-D6C456E7"),
        "строка src/calculator.rs не маркирует сброс черновиком задачи: {calculator_row:?}"
    );
}
