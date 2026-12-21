//! Интеграционные тесты KAS-D6C456E7 («Сброс в `calk`») — инварианты состояния сессии и
//! заморозка поверхности типа/зависимостей, часть 6.
//!
//! Трассировка к секции «Критерии приёмки» задачи (нумерация по порядку пунктов):
//!
//! | Критерий | Статус                                                                       | Покрытие |
//! | -------- | -------------------------------------------------------------------------------- | --------- |
//! | C1       | [уточнить у Оператором] — цели/поведение `reset` не подтверждены                  | HITL#1: интеграционному тесту не подлежит, имитация запрещена |
//! | C2       | [уточнить у Оператором] — сценарий и затрагиваемые данные не согласованы          | негативная граница: `acceptance_d6c456e7_reset_unconfirmed_surface.rs` + здесь (`acceptance_c5_draft_introduces_no_external_dependencies`) |
//! | C3       | [уточнить у Оператором] — ожидаемые ошибки сброса не заданы                        | негативная граница: `acceptance_c3_no_invented_error_contract_for_reset` (tam файл) + здесь (`acceptance_c5_session_state_invariants_hold_after_every_operation` — состояние при ошибке) |
//! | C4       | [уточнить у Оператором] — проверяемые AC будут сформулированы после уточнения     | HITL#1, тестируется после принятия AC |
//! | C5       | «статус черновика не является AC; реализация не допускается до HITL#1»            | здесь — инварианты состояния и заморозка типа/зависимостей |
//!
//! Существующее покрытие KAS-D6C456E7 (не дублируется): `tests/reset.rs`,
//! `tests/acceptance_d6c456e7_reset_pending.rs`, `tests/acceptance_d6c456e7_reset_draft_boundaries.rs`,
//! `tests/acceptance_d6c456e7_reset_surface_guards.rs`,
//! `tests/acceptance_d6c456e7_reset_unconfirmed_surface.rs`,
//! `tests/acceptance_d6c456e7_reset_api_freeze.rs`.
//!
//! Что добавляет этот файл:
//! 1. `acceptance_c5_session_state_invariants_hold_after_every_operation` — индуктивный
//!    инвариант через публичный API из внешнего крата: после КАЖДОЙ операции (успех, ошибка,
//!    сброс, повторный сброс) `is_empty()` согласован с `last_result()`/`history()`, история
//!    хронологична, ошибки не двигают состояние, статус сброса соответствует непустоте;
//!    снятый в середине серии клон-снимок не меняется последующими сбросами оригинала.
//!    (Точечные проверки есть в unit-тестах и `reset.rs`; сквозной перемешанный сценарий — нет.)
//! 2. `acceptance_c5_session_trait_surface_frozen_until_hitl1` — поверхность типа сессии
//!    заморожена: derive-набор `Calculator` ровно `{Debug, Clone, Default, PartialEq, Eq}`,
//!    в `src/` нет `impl Drop` и никаких trait-реализаций `for Calculator` (скрытые
//!    побочные эффекты/аудит/сериализация появились бы только как реализация
//!    неподтверждённого объёма C1–C3); поведенчески: Debug сброшенной сессии неразличим
//!    со свежей, `Calculator: Send + Sync`.
//! 3. `acceptance_c5_draft_introduces_no_external_dependencies` — черновик не тянет внешних
//!    крейтов: `[dependencies]` пусты, секций dev/build/target/patch нет, `Cargo.lock`
//!    содержит единственный пакет `calk` (хранилище, логирование или конфиг для сброса —
//!    решения уровня HITL#1, их код-реализация до решения запрещена).
//!
//! Пункты C1, C4 сознательно НЕ покрыты тестами: их содержание — решение Оператора;
//! любая проверка поведения сброса до HITL#1 была бы имитацией критерия приёмки.
//!
//! Примечание окружения: в песочнице пайплайна отсутствуют линковщик (`cc`, `gcc`, `clang`)
//! и системная libc для musl-цели, поэтому `cargo test` падает на стадии ЛИНКОВКИ у всех
//! целей сразу (см. `README.md`, «Тесты», «Примечание окружения»); проверка типов —
//! `cargo check --workspace --all-targets`. Это ограничение среды, а не дефект кода.

use std::path::{Path, PathBuf};

use calk::Calculator;

// ---------------------------------------------------------------------------
// Хелперы
// ---------------------------------------------------------------------------

fn manifest_path(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(relative)
}

/// Содержимое файла пакета; паника с понятным текстом, если файла нет.
fn read_manifest_file(relative: &str) -> String {
    std::fs::read_to_string(manifest_path(relative))
        .unwrap_or_else(|error| panic!("не удалось прочитать {relative}: {error}"))
}

/// Все `.rs` файлы `src/` (рекурсивно).
fn source_files() -> Vec<PathBuf> {
    fn walk(directory: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(directory).expect("каталог src/ доступен для чтения") {
            let path = entry.expect("запись каталога src/").path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().and_then(|value| value.to_str()) == Some("rs") {
                out.push(path);
            }
        }
    }
    let mut files = Vec::new();
    walk(&manifest_path("src"), &mut files);
    assert!(!files.is_empty(), "в src/ нет исходников");
    files
}

/// Код без полнострочных комментариев (`//`, `///`, `//!`): строки, начинающиеся
/// с `//` после снятия отступа, исключаются — doc-текст не влияет на скан кода.
fn strip_line_comments(source: &str) -> String {
    source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<&str>>()
        .join("\n")
}

// ---------------------------------------------------------------------------
// C5: индуктивный инвариант состояния сессии через публичный API
// ---------------------------------------------------------------------------

/// Шаг перемешанной серии: успешное/ошибочное выражение либо сброс.
#[derive(Debug)]
enum Step {
    /// Выражение обязано вычислиться в указанное значение и попасть в историю.
    Success(&'static str, i64),
    /// Выражение обязано дать ошибку и НЕ изменить состояние.
    Failure(&'static str),
    /// Вызов `reset()`: статус обязан соответствовать непустоте ДО сброса.
    Reset,
}

/// C5: на сквозном перемешанном сценарии (успех/ошибка/сброс/повторный сброс) публичные
/// аксессоры сессии согласованно отражают одно и то же состояние в каждый момент времени;
/// черновой сброс идемпотентен, ошибки состояние не двигают, снятый ранее клон-снимок
/// сбросом оригинала не затрагивается. Расхождение любого инварианта — расползание
/// неподтверждённой семантики за задокументированное предположение (фиксация до HITL#1).
#[test]
fn acceptance_c5_session_state_invariants_hold_after_every_operation() {
    let script = [
        Step::Success("2 ^ 10", 1024),
        Step::Failure("7 % 0"),
        Step::Success("5 % 2", 1),
        Step::Reset,
        Step::Reset,
        Step::Failure("5 ^ -1"),
        Step::Success("1_000 + 1", 1001),
        Step::Failure(""),
        Step::Success("0 % 7", 0),
        Step::Reset,
        Step::Failure("1__000"),
        Step::Success("2**10", 1024),
        Step::Reset,
        Step::Failure("   "),
        Step::Success("(-2) ^ 3", -8),
        Step::Success("6 / 2", 3),
    ];

    let mut calculator = Calculator::new();
    let mut expected_history: Vec<i64> = Vec::new();
    let mut expected_last: Option<i64> = None;
    let mut mid_series_snapshot: Option<Calculator> = None;

    for (index, step) in script.iter().enumerate() {
        match step {
            Step::Success(expression, value) => {
                assert_eq!(
                    calculator.evaluate(expression),
                    Ok(*value),
                    "шаг {index}: выражение {expression:?}"
                );
                expected_history.push(*value);
                expected_last = Some(*value);
            }
            Step::Failure(expression) => {
                assert!(
                    calculator.evaluate(expression).is_err(),
                    "шаг {index}: ожидалась ошибка для {expression:?}"
                );
            }
            Step::Reset => {
                let was_non_empty = !expected_history.is_empty();
                assert_eq!(
                    calculator.reset(),
                    was_non_empty,
                    "шаг {index}: статус сброса не соответствует непустоте состояния"
                );
                expected_history.clear();
                expected_last = None;
            }
        }

        // Инварианты после каждого шага (публичный API, без доступа к полям).
        assert_eq!(
            calculator.history(),
            &expected_history[..],
            "шаг {index}: история рассинхронизирована с моделью"
        );
        assert_eq!(
            calculator.last_result(),
            expected_last,
            "шаг {index}: последний результат рассинхронизирован"
        );
        assert_eq!(
            calculator.is_empty(),
            expected_last.is_none() && expected_history.is_empty(),
            "шаг {index}: is_empty() расходится с last_result()/history()"
        );

        // Снимок непустого состояния — на нём дальше проверяется независимость клона.
        if index == 8 {
            mid_series_snapshot = Some(calculator.clone());
        }
    }

    let snapshot = mid_series_snapshot.expect("снимок на шаге 8 зафиксирован");
    assert_eq!(
        (snapshot.last_result(), snapshot.history()),
        (Some(0), &[1001, 0][..]),
        "клон обязан сохранить состояние момента снятия"
    );

    assert!(calculator.reset(), "финальный сброс непустой сессии — true");
    assert!(calculator.is_empty());
    assert_eq!(
        (snapshot.last_result(), snapshot.history()),
        (Some(0), &[1001, 0][..]),
        "сброс оригинала затронул снятый ранее клон — появилось скрытое общее состояние"
    );

    // Подтверждённое ядро после серии черновых сбросов не изменилось.
    assert_eq!(calk::evaluate("2 ^ 10"), Ok(1024));
    assert_eq!(calk::evaluate("2**10"), Ok(1024));
}

// ---------------------------------------------------------------------------
// C5: поверхность типа сессии заморожена (derive, отсутствие trait impl/Drop)
// ---------------------------------------------------------------------------

/// C5: `api_freeze` замораживает имена функций/модулей; здесь дополняется заморозка
/// поверхности ТИПА: фиксированный derive-набор `Calculator`, отсутствие `impl Drop`
/// и любых trait-реализаций для `Calculator` во всём `src/`. Новый trait impl (сериализация,
/// итератор, `Drop`-журналирование) означал бы реализацию неподтверждённых C1–C3
/// (аудит, формат данных, внешний интерфейс) до решения Оператора.
#[test]
fn acceptance_c5_session_trait_surface_frozen_until_hitl1() {
    // 1) Derive-атрибуты объявления `pub struct Calculator` — ровно замороженный набор.
    let calculator_source = read_manifest_file("src/calculator.rs");
    let lines: Vec<&str> = calculator_source.lines().collect();
    let struct_line = lines
        .iter()
        .position(|line| line.trim() == "pub struct Calculator {")
        .expect("объявление `pub struct Calculator {` не найдено в src/calculator.rs");

    let mut derive_groups: Vec<String> = Vec::new();
    let mut cursor = struct_line;
    let mut stop = false;
    while !stop && cursor > 0 {
        cursor -= 1;
        let candidate = lines[cursor].trim();
        if candidate.is_empty() || candidate.starts_with("//") {
            continue;
        }
        match candidate.strip_prefix("#[derive(").and_then(|rest| rest.strip_suffix(")]")) {
            Some(inner) => derive_groups.push(inner.to_owned()),
            None => stop = true,
        }
    }
    assert!(
        !derive_groups.is_empty(),
        "у `pub struct Calculator` не найден ни один derive-атрибут — контракты Debug/Clone/PartialEq сессии исчезли"
    );
    let mut found: Vec<String> = derive_groups
        .iter()
        .flat_map(|group| group.split(','))
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .collect();
    found.sort();
    let expected: Vec<String> = ["Clone", "Debug", "Default", "Eq", "PartialEq"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    assert_eq!(
        found, expected,
        "набор derive `Calculator` разошёлся с замороженным снимком: до HITL#1 поверхность типа не расширяется"
    );

    // 2) Ни `Drop`, ни trait-реализаций для сессии во всём src/ (комментарии не считаются).
    for file in source_files() {
        let code = strip_line_comments(
            &std::fs::read_to_string(&file).expect("читаемый исходник src/"),
        );
        for line in code.lines() {
            let statement = line.trim();
            assert!(
                !statement.contains("impl Drop") && !statement.contains("for Calculator"),
                "{file:?}: «{statement}» — реализация Drop/trait для Calculator; скрытые \
                 побочные эффекты и новые контракты сброса не подтверждены (HITL#1)"
            );
        }
    }

    // 3) Поведенческая часть через публичный API внешнего крата.
    /// Сессия перемещается между потоками (in-memory состояние изолировано по C2);
    /// черновой сброс в потоках уже проверен в `acceptance_d6c456e7_reset_api_freeze.rs`.
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Calculator>();

    let mut calculator = Calculator::new();
    assert_eq!(calculator.evaluate("9 * 9"), Ok(81));
    assert!(calculator.reset());
    let fresh = Calculator::default();
    assert_eq!(
        calculator, fresh,
        "сброшенная сессия не равна свежей по PartialEq"
    );
    assert_eq!(
        std::format!("{calculator:?}"),
        std::format!("{fresh:?}"),
        "Debug сброшенной сессии отличается от свежей — reset оставил скрытые следы"
    );
}

// ---------------------------------------------------------------------------
// C5/C2 (негативная граница): черновик не тянет внешних зависимостей
// ---------------------------------------------------------------------------

/// C5/C2: технические решения уровня Оператора (хранилище сбрасываемых данных, лог/аудит,
/// конфигурация) невозможны без новых зависимостей; их появление до HITL#1 означало бы
/// реализацию неподтверждённого объёма. Фиксируется замороженный минимум: пустой
/// `[dependencies]`, отсутствие dev/build/target/patch-секций и единственный пакет в
/// `Cargo.lock`.
#[test]
fn acceptance_c5_draft_introduces_no_external_dependencies() {
    let manifest = read_manifest_file("Cargo.toml");

    let mut sections: Vec<(String, Vec<String>)> = Vec::new();
    for line in manifest.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            let name = line.trim_matches(|character| character == '[' || character == ']');
            sections.push((name.to_owned(), Vec::new()));
        } else if let Some((_, entries)) = sections.last_mut() {
            entries.push(line.to_owned());
        }
    }

    let names: Vec<&str> = sections.iter().map(|(name, _)| name.as_str()).collect();
    for forbidden in [
        "dev-dependencies",
        "build-dependencies",
        "target",
        "patch",
        "replace",
        "features",
    ] {
        assert!(
            !names.iter().any(|name| name.contains(forbidden)),
            "в Cargo.toml появилась секция «{forbidden}» (найдены: {names:?}) — черновик \
             KAS-D6C456E7 не разрешает менять структуру зависимостей до HITL#1"
        );
    }

    let dependencies = sections
        .iter()
        .find(|(name, _)| name == "dependencies")
        .expect("в Cargo.toml нет секции [dependencies] — проверить формат манифеста");
    assert!(
        dependencies.1.is_empty(),
        "в [dependencies] появились внешние крейты: {:?} — хранилище/логирование/конфиг \
         для неподтверждённого сброса запрещены до решения Оператора",
        dependencies.1
    );

    let lock = read_manifest_file("Cargo.lock");
    let packages = lock.matches("[[package]]").count();
    assert_eq!(
        packages, 1,
        "Cargo.lock содержит {packages} пакетов — транзитивные зависимости появились бы \
         только вместе с несанкционированной реализацией объёма C1–C3"
    );
    assert!(
        lock.contains("name = \"calk\""),
        "в Cargo.lock не найден единственный ожидаемый пакет calk"
    );
}
