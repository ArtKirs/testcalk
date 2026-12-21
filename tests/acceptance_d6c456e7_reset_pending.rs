//! Приёмочные интеграционные тесты KAS-D6C456E7 («Сброс в `calk`») — статус HITL#1 не вынесен.
//!
//! Трассировка к секции «Критерии приёмки» задачи (нумерация по порядку пунктов):
//!
//! | Критерий | Содержание (данные ТЗ)                                   | Покрытие                                                                 |
//! | -------- | --------------------------------------------------------- | ------------------------------------------------------------------------- |
//! | C1       | Подтверждены исходные цели и поведение `reset`            | HITL — проверяется только Оператором, интеграционному тесту не подлежит   |
//! | C2       | Согласован сценарий: условия, затрагиваемые данные, успех | HITL — критерий ещё не сформулирован, тест имитирует нельзя               |
//! | C3       | Заданы ожидаемые ошибки при недоступных/битых данных      | HITL — требования не заданы; черновая фиксация в `tests/reset.rs` — не принятый AC |
//! | C4       | После уточнения будут сформулированы проверяемые AC       | HITL — производен от C1–C3, тестов ещё нет                                 |
//! | C5       | Черновик не является критерием приёмки; реализация внешнего интерфейса запрещена до HITL#1 | Тестируется здесь: `acceptance_c5_*` |
//!
//! Что именно закрепляет C5 проверяемой частью:
//! 1. документация помечает контракт сброса как **черновик**, ожидающий решения Оператора;
//! 2. **внешний (CLI) интерфейс сброса отсутствует** — «реализация не допускается» как
//!    регрессия на несанкционированное расширение CLI;
//! 3. точки входа сброса в публичном API ограничены задокументированным черновым
//!    `Calculator::reset` (никаких дополнительных `reset`-сущностей не появилось);
//! 4. подтверждённое ранее поведение ядра (`%`, `^`, `**`, `_`, коды ошибок 2–8, usage 1)
//!    черновой реализацией не затронуто.
//!
//! Поведенческий черновой контракт доменного сброса (очистка `last_result`/истории,
//! идемпотентность, неизменность состояния при ошибке) уже зафиксирован в `tests/reset.rs`
//! КАК ПРЕДПОЛОЖЕНИЕ до HITL#1 — дублирование здесь не создаётся; при изменении решения
//! Оператора пересматриваются оба файла.

use std::path::{Path, PathBuf};
use std::process::Command;

use calk::{evaluate, CalcError, USAGE_EXIT_CODE};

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
    assert!(
        inside,
        "в README нет секции с заголовком, содержащим «{heading}»"
    );
    section.join("\n")
}

/// Все `.rs` файлы `src/` (рекурсивно) — для проверки границ публичного API сброса.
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

// ---------------------------------------------------------------------------
// C5-1: статус черновика зафиксирован в документации (не выдан за принятое требование)
// ---------------------------------------------------------------------------

/// C5: README маркирует контракт сброса как черновик KAS-D6C456E7, ожидающий HITL#1,
/// и перечисляет неподтверждённые параметры в «Открытых вопросах».
#[test]
fn acceptance_c5_readme_marks_reset_contract_as_draft_pending_hitl1() {
    let readme = read_manifest_file("README.md");

    let section = readme_section(&readme, "Сброс состояния");
    assert!(
        section.contains("черновик") && section.contains("KAS-D6C456E7"),
        "секция «Сброс состояния» не помечена как черновик KAS-D6C456E7"
    );
    for marker in ["уточнить", "HITL#1", "не подтвержд"] {
        assert!(
            section.to_lowercase().contains(&marker.to_lowercase())
                || readme_section(&readme, "Открытые вопросы")
                    .to_lowercase()
                    .contains(&marker.to_lowercase()),
        "в README сброс не описан как требующий подтверждения («{marker}» не найдено)"
        );
    }

    let open_questions = readme_section(&readme, "Открытые вопросы");
    assert!(
        open_questions.contains("Сброс") && open_questions.contains("KAS-D6C456E7"),
        "в «Открытых вопросах» нет пункта о сбросе KAS-D6C456E7"
    );
    assert!(
        open_questions.contains("HITL#1"),
        "пункт о сбросе не помечен ссылкой на HITL#1"
    );
    // неподтверждённые параметры из C1–C3 перечислены явно (объект/триггер/область…)
    for parameter in ["объект", "триггер", "область"] {
        assert!(
            open_questions.to_lowercase().contains(parameter),
            "в «Открытых вопросах» не перечислен неподтверждённый параметр «{parameter}»"
        );
    }
}

// ---------------------------------------------------------------------------
// C5-2: внешний интерфейс сброса не реализован (запрет до решения Оператора)
// ---------------------------------------------------------------------------

/// C5: CLI остаётся однократным калькулятором выражений; ни одна запись «сброс»
/// (команда, флаг, субкоманда) не трактуется как интерфейс сброса — вызов обязан
/// давать ошибку с ненулевым кодом и пустым stdout.
#[test]
fn acceptance_c5_cli_exposes_no_reset_interface() {
    for arguments in [
        vec!["reset"],
        vec!["RESET"],
        vec!["--reset"],
        vec!["-r"],
        vec!["clear"],
        vec!["1 + 1", "--reset"],
        vec!["--reset", "1 + 1"],
        vec!["session reset"],
    ] {
        let (stdout, stderr, code) = run(&arguments);
        assert_ne!(
            code, 0,
            "для {arguments:?} сброс не подтверждён ТЗ и не должен завершаться успехом"
        );
        assert_eq!(
            stdout, "",
            "для {arguments:?} на незапрограммированный интерфейс сброса вывод запрещён, stderr: {stderr}"
        );
        assert!(!stderr.is_empty(), "для {arguments:?} stderr пуст");
    }

    // Лишние аргументы по-прежнему ошибка использования (код 1), а не «новая команда».
    let (stdout, _, code) = run(&["1 + 1", "reset"]);
    assert_eq!(code, i32::from(USAGE_EXIT_CODE), "stdout: {stdout}");
    assert_eq!(stdout, "");
}

// ---------------------------------------------------------------------------
// C5-3: публичная поверхность сброса ограничена задокументированным черновиком
// ---------------------------------------------------------------------------

/// C5: единственная точка входа сброса — метод `Calculator::reset` (черновик README);
/// CLI-модуль не знает про сброс, `lib.rs` не реэкспортирует отдельных `reset`-сущностей.
#[test]
fn acceptance_c5_reset_entry_points_limited_to_documented_draft() {
    // 1) `pub fn reset` объявлен только в модуле сессии (src/calculator.rs) и только
    //    как метод Calculator — новых публичных точек входа сброса нет.
    let mut reset_definitions: Vec<PathBuf> = Vec::new();
    for file in source_files() {
        let source = std::fs::read_to_string(&file).expect("читаемый исходник src/");
        if source.contains("pub fn reset") {
            reset_definitions.push(file);
        }
    }
    assert!(
        !reset_definitions.is_empty(),
        "черновой Calculator::reset не найден в src/ — контракт сброса исчез из кода"
    );
    for file in &reset_definitions {
        assert!(
            file.ends_with("calculator.rs"),
            "новая точка входа сброса вне src/calculator.rs: {file:?} (внешний интерфейс не подтверждён HITL#1)"
        );
    }

    // 2) CLI не реализует сброс: в src/main.rs нет ни слова о reset.
    let main_source = read_manifest_file("src/main.rs");
    assert!(
        !main_source.to_lowercase().contains("reset"),
        "src/main.rs упоминает сброс — внешний интерфейс реализован до решения Оператора"
    );

    // 3) lib.rs не реэкспортирует отдельных reset-сущностей (только Calculator в составе API).
    let lib_source = read_manifest_file("src/lib.rs");
    for line in lib_source.lines().map(str::trim) {
        if line.starts_with("pub use") {
            assert!(
                !line.to_lowercase().contains("reset"),
                "lib.rs экспортирует отдельную reset-сущность: {line}"
            );
        }
    }

    // 4) Сам черновой API публично доступен из crate (иначе «фиксация черновика» пуста):
    //    smoke-вызов через публичный путь calk::Calculator.
    let mut calculator = calk::Calculator::new();
    assert_eq!(calculator.evaluate("6 * 7"), Ok(42));
    assert!(calculator.reset(), "черновая сигнатура: сброс непустой сессии → true");
    assert!(calculator.is_empty());
}

// ---------------------------------------------------------------------------
// C5-4: подтверждённое ранее поведение ядра черновой реализацией не затронуто
// ---------------------------------------------------------------------------

/// C5: регрессия по уже принятым критериям предыдущих задач — значения, классы ошибок
/// и коды возврата CLI совпадают с зафиксированным контрактом.
#[test]
fn acceptance_c5_accepted_core_behaviour_untouched_by_draft() {
    // Подтверждённые значения (KAS-1D4E23E7, KAS-6356967E).
    assert_eq!(evaluate("5 % 2"), Ok(1));
    assert_eq!(evaluate("2 ^ 3"), Ok(8));
    assert_eq!(evaluate("0 % 7"), Ok(0));
    assert_eq!(evaluate("1_000 + 1"), Ok(1001));
    assert_eq!(evaluate("2**10"), Ok(1024));
    assert_eq!(evaluate("2 ^ 3 ^ 2"), Ok(512));
    assert_eq!(evaluate("1 + 2 * 3 ^ 2 % 5"), Ok(4));

    // Классы и коды ошибок (2–8) — контракт сохранён.
    for (expression, expected) in [
        ("", CalcError::EmptyExpression),
        ("1.5", CalcError::InvalidNumber("1.5".to_owned())),
        ("0 %", CalcError::Syntax("…".to_owned())),
        ("6 / 0", CalcError::DivisionByZero),
        ("7 % 0", CalcError::RemainderByZero),
        ("5 ^ -1", CalcError::NegativeExponent(-1)),
        ("2 ^ 1000", CalcError::Overflow),
    ] {
        let error = evaluate(expression)
            .expect_err("для {expression:?} ожидалась ошибка контракта");
        if expression == "0 %" {
            assert!(
                matches!(error, CalcError::Syntax(_)),
                "для {expression:?} получено {error:?}"
            );
        } else {
            assert_eq!(error, expected, "для {expression:?}");
        }
        assert_ne!(error.exit_code(), 0, "для {expression:?}");

        let (stdout, _, code) = run(&[expression]);
        assert_eq!(stdout, "", "для {expression:?}");
        assert_eq!(code, i32::from(error.exit_code()), "код CLI для {expression:?}");
    }

    // Экран успешного вызова прежний: одна целая строка, код 0.
    let (stdout, stderr, code) = run(&["1 + 2 * 3"]);
    assert_eq!((stdout.as_str(), stderr.as_str(), code), ("7", "", 0));
}
