//! Интеграционные тесты KAS-D6C456E7 («Сброс в `calk`») — guard-границы черновика, часть 3.
//!
//! Трассировка к секции «Критерии приёмки» задачи (нумерация по порядку пунктов):
//!
//! | Критерий | Статус                                                                          |
//! | -------- | --------------------------------------------------------------------------------- |
//! | C1       | [уточнить у Оператором] — HITL#1 не вынесено; интеграционному тесту не подлежит   |
//! | C2       | [уточнить у Оператором] — сценарий не согласован; тест был бы имитацией критерия   |
//! | C3       | [уточнить у Оператором] — ожидаемые ошибки сброса не заданы                        |
//! | C4       | [уточнить у Оператором] — производен от C1–C3, проверяемых AC ещё нет             |
//! | C5       | Проверяемая «отрицательная» часть закрепляется здесь и в двух других файлах       |
//!
//! Существующее покрытие C5 (не дублируется):
//! * `tests/acceptance_d6c456e7_reset_pending.rs` — маркировка черновика в README,
//!   отсутствие CLI-интерфейса сброса, ограниченность `pub fn reset` модулем
//!   `calculator.rs`, неизменность подтверждённого ядра;
//! * `tests/acceptance_d6c456e7_reset_draft_boundaries.rs` — локальность сброса
//!   (нет глобального состояния), сходимость примера README с кодом, трактовка
//!   «сбросовых» слов CLI как legacy-ошибок, стабильность снимков ядра;
//! * `tests/reset.rs` — черновой поведенческий контракт `Calculator::reset`
//!   (фиксация предположения до HITL#1, не принятые AC).
//!
//! Этот файл добавляет оставшиеся проверяемые границы «реализация не допускается»:
//! 1. `acceptance_c5_reset_status_matches_session_emptiness` — bool-статус сброса
//!    строго соответствует непустоте состояния (README, «Сброс состояния»): свежая
//!    сессия и сессия только с ошибками → `false`, непустая → `true`, повторно → `false`;
//! 2. `acceptance_c5_no_undocumented_public_reset_entry_points` — в публичной поверхности
//!    `src/` ровно одна reset-подобная функция (`Calculator::reset`); синонимы-точки
//!    входа (`clear*`, `purge*`, `forget*`, `wipe*`, `restore*`) появились бы только
//!    как несанкционированное расширение неподтверждённого контракта;
//! 3. `acceptance_c5_readme_tests_section_marks_reset_as_draft_not_ac` — README в секции
//!    «Тесты» помечает сбросовые тесты как фиксацию предположения до HITL#1, а не как
//!    подтверждённые критерии приёмки;
//! 4. `acceptance_c5_cli_screens_do_not_advertise_unconfirmed_reset` — экраны CLI
//!    (usage, лишний аргумент, «help»-флаги) не анонсируют сброс: неподтверждённый
//!    интерфейс не может «просочиться» даже через подсказки/документацию вызова.

use std::path::{Path, PathBuf};
use std::process::Command;

use calk::{Calculator, USAGE_EXIT_CODE};

// ---------------------------------------------------------------------------
// Хелперы
// ---------------------------------------------------------------------------

/// Запускает бинар `calk` с аргументами: (stdout, stderr, код возврата).
fn run(args: &[&str]) -> (String, String, i32) {
    let output = Command::new(env!("CARGO_BIN_EXE_calk"))
        .args(args)
        .output()
        .expect("не удалось запустить бинар calk");
    (
        String::from_utf8_lossy(&output.stdout).trim().to_owned(),
        String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        output.status.code().unwrap_or(-1),
    )
}

fn manifest_path(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(relative)
}

/// Содержимое файла пакета; паника с понятным текстом, если файла нет.
fn read_manifest_file(relative: &str) -> String {
    std::fs::read_to_string(manifest_path(relative))
        .unwrap_or_else(|error| panic!("не удалось прочитать {relative}: {error}"))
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

// ---------------------------------------------------------------------------
// C5-9: bool-статус сброса строго соответствует непустоте состояния
// ---------------------------------------------------------------------------

/// C5: черновик README определяет возврат `reset` как «был ли сброшен непустой объект».
/// Статус обязан точно отражать непустоту: свежая сессия — `false`; сессия, в которой
/// были только ошибки вычисления, — по-прежнему пуста, `false`; успешное вычисление —
/// `true`; повторный сброс — `false`. Расхождение статуса и состояния означало бы
/// расползание черновой семантики за задокументированное предположение.
#[test]
fn acceptance_c5_reset_status_matches_session_emptiness() {
    let mut calculator = Calculator::new();

    // 1) свежая сессия — сброс no-op, статус false.
    assert!(!calculator.reset(), "сброс свежей пустой сессии обязан вернуть false");
    assert!(calculator.is_empty());

    // 2) только ошибки вычисления — «сбрасывать» нечего: ошибки не создают состояния.
    for expression in ["7 % 0", "5 ^ -1", "1.5", "", "2**"] {
        assert!(
            calculator.evaluate(expression).is_err(),
            "ожидалась ошибка для {expression:?}"
        );
    }
    assert!(calculator.is_empty(), "ошибки не должны попадать в состояние сессии");
    assert!(!calculator.reset(), "сессия только с ошибками пуста — статус false");
    assert_eq!(calculator, Calculator::default(), "за сбросом ошибочной сессии нет следов");

    // 3) одно успешное вычисление — непустое состояние, статус true.
    assert_eq!(calculator.evaluate("40 + 2"), Ok(42));
    assert!(calculator.reset(), "непустая сессия — статус true");
    assert!(calculator.is_empty());
    assert_eq!(calculator, Calculator::default());

    // 4) цикл повторяется: новая история -> true; уже пусто -> false.
    assert_eq!(calculator.evaluate("2 * 3"), Ok(6));
    assert_eq!(calculator.evaluate("2 * 3"), Ok(6));
    assert_eq!(calculator.history(), &[6, 6][..], "успехи накапливаются в истории");
    assert!(calculator.reset(), "непустая после ошибок/успехов сессия — true");
    assert!(!calculator.reset(), "второй сброс подряд — false");
}

// ---------------------------------------------------------------------------
// C5-10: в публичной API ровно одна reset-точка входа (документированный черновик)
// ---------------------------------------------------------------------------

/// Синонимы сброса: появление `pub fn` с таким именем (кроме единственного чернового
/// `Calculator::reset`) означало бы реализацию дополнительного интерфейса сброса до
/// решения Оператора на HITL#1.
const RESET_LIKE_WORDS: &[&str] = &["reset", "clear", "purge", "forget", "wipe", "restore"];

#[test]
fn acceptance_c5_no_undocumented_public_reset_entry_points() {
    let mut found: Vec<(PathBuf, String)> = Vec::new();
    let mut scanned_files = 0usize;
    for file in source_files() {
        let source = std::fs::read_to_string(&file).expect("читаемый исходник src/");
        scanned_files += 1;
        for name in public_function_names(&source) {
            let lowered = name.to_lowercase();
            if RESET_LIKE_WORDS.iter().any(|word| lowered.contains(word)) {
                found.push((file.clone(), name));
            }
        }
    }
    assert!(
        scanned_files >= 5,
        "подозрительно мало исходников в src/ ({}), скан не мог быть содержательным",
        scanned_files
    );
    assert_eq!(
        found.len(),
        1,
        "ожидается ровно одна публичная reset-точка входа (черновая Calculator::reset), найдено: {found:?}"
    );
    let (file, name) = &found[0];
    assert_eq!(name, "reset", "имя точки входа расходится с черновым контрактом: {name}");
    assert!(
        file.ends_with("calculator.rs"),
        "reset-точка входа вне src/calculator.rs: {file:?} (внешний интерфейс не подтверждён HITL#1)"
    );
}

// ---------------------------------------------------------------------------
// C5-11: README маркирует сбросовые тесты как предположение, а не принятые AC
// ---------------------------------------------------------------------------

/// C5: «текущий статус черновика не является критерием приёмки» — проверяемая часть:
/// документация обязана отличать фиксацию предположения от подтверждённых критериев.
/// Секция «Тесты» README должна ссылаться на `tests/reset.rs` для KAS-D6C456E7 и
/// помечать контракт как черновой/предположительный до HITL#1.
#[test]
fn acceptance_c5_readme_tests_section_marks_reset_as_draft_not_ac() {
    let readme = read_manifest_file("README.md");
    let section = readme_section(&readme, "Тесты");

    assert!(
        section.contains("tests/reset.rs"),
        "в секции «Тесты» нет ссылки на tests/reset.rs — фиксация черновая не прослеживается"
    );
    assert!(
        section.contains("KAS-D6C456E7"),
        "в секции «Тесты» нет упоминания задачи KAS-D6C456E7"
    );
    let lowered = section.to_lowercase();
    assert!(
        lowered.contains("предположени") || lowered.contains("чернов"),
        "секция «Тесты» не называет сбросовый контракт предположением/черновиком"
    );
    assert!(
        lowered.contains("не подтвержд") && lowered.contains("hitl#1"),
        "секция «Тесты» не указывает, что критерии приёмки сброса не подтверждены до HITL#1"
    );
}

// ---------------------------------------------------------------------------
// C5-12: экраны CLI не анонсируют неподтверждённый сброс
// ---------------------------------------------------------------------------

/// C5: запрет реализации внешнего интерфейса касается не только поведения, но и
/// подсказок: usage-экран, экран лишнего аргумента и несуществующие «help»-флаги
/// не должны упоминать reset/сброс и завершаться успехом.
#[test]
fn acceptance_c5_cli_screens_do_not_advertise_unconfirmed_reset() {
    // Вызов без аргумента — прежняя usage-строка (код 1), без слов о сбросе.
    let (stdout, stderr, code) = run(&[]);
    assert_eq!(code, i32::from(USAGE_EXIT_CODE), "stderr: {stderr}");
    assert_eq!(stdout, "");
    assert!(stderr.contains("usage"), "stderr: {stderr}");
    assert!(
        !stderr.to_lowercase().contains("reset"),
        "usage-экран анонсирует неподтверждённый сброс: {stderr}"
    );

    // Лишний аргумент — тоже usage, без подсказок про сброс.
    let (stdout, stderr, code) = run(&["1 + 1", "2 + 2"]);
    assert_eq!(code, i32::from(USAGE_EXIT_CODE), "stderr: {stderr}");
    assert_eq!(stdout, "");
    assert!(
        !stderr.to_lowercase().contains("reset"),
        "экран лишнего аргумента анонсирует сброс: {stderr}"
    );

    // «Help»-флаги не подтверждены и не реализованы: ненулевой код, пустой stdout,
    // stderr без документации/подсказок о сбросе.
    for flag in ["--help", "-h", "help", "--version"] {
        let (stdout, stderr, code) = run(&[flag]);
        assert_ne!(code, 0, "неподтверждённый флаг «{flag}» не должен завершаться успехом");
        assert_eq!(stdout, "", "для «{flag}» вывод результата запрещён");
        assert!(
            !stderr.to_lowercase().contains("reset"),
            "stderr для «{flag}» содержит упоминание сброса: {stderr}"
        );
    }
}
