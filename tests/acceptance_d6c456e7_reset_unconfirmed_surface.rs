//! Интеграционные тесты KAS-D6C456E7 («Сброс в `calk`») — границы неподтверждённых
//! требований C2/C3 и незапрограммированных триггеров сброса, часть 4.
//!
//! Трассировка к секции «Критерии приёмки» задачи (нумерация по порядку пунктов):
//!
//! | Критерий | Статус                                                                 | Покрытие |
//! | -------- | ------------------------------------------------------------------------ | --------- |
//! | C1       | [уточнить у Оператором] — цели/поведение `reset` не подтверждены          | HITL#1, тест имитировал бы критерий |
//! | C2       | [уточнить у Оператором] — сценарий и затрагиваемые данные не согласованы   | здесь — только негативная граница: `acceptance_c2_*` |
//! | C3       | [уточнить у Оператором] — ожидаемые ошибки сброса не заданы               | здесь — только негативная граница: `acceptance_c3_*` |
//! | C4       | [уточнить у Оператором] — проверяемые AC будут сформулированы после уточнения | HITL#1, тестируется после принятия AC |
//! | C5       | «статус черновика не является AC; реализация не допускается до HITL#1»     | здесь + три файла `acceptance_d6c456e7_reset_*` |
//!
//! Существующее покрытие KAS-D6C456E7 (не дублируется):
//! * `tests/acceptance_d6c456e7_reset_pending.rs` — маркировка черновика в README, отсутствие
//!   CLI-интерфейса сброса, ограниченность точек входа, неизменность подтверждённого ядра;
//! * `tests/acceptance_d6c456e7_reset_draft_boundaries.rs` — локальность сброса, сходство
//!   примера README с кодом, трактовка «сбросовых» слов как legacy-ошибок, снимки ядра;
//! * `tests/acceptance_d6c456e7_reset_surface_guards.rs` — bool-статус сброса, отсутствие
//!   синонимов-точек входа, маркировка тестов в README, экраны CLI;
//! * `tests/reset.rs` — черновой поведенческий контракт `Calculator::reset` (фиксация
//!   ПРЕДПОЛОЖЕНИЯ до HITL#1, не принятые acceptance criteria).
//!
//! Что добавляет этот файл (проверяемая часть запрета C5 применительно к C2 и C3):
//! 1. `acceptance_c3_no_invented_error_contract_for_reset` — пока ошибки сброса не заданы (C3),
//!    контракт ошибок не расширен: ровно 7 документированных классов `CalcError`, коды 2–8,
//!    ни один класс/текст не про сброс, а сам сброс не возвращает ошибку (`bool`);
//! 2. `acceptance_c2_reset_scope_is_in_process_session_state_only` — пока область сброса
//!    не согласована (C2), сбрасываемых внешних данных в `calk` нет: состояние только в памяти
//!    процесса (`Calculator` = `last_result` + `history`), в `src/` нет обращений к файлам,
//!    окружению и сети, CLI-процессы не разделяют состояние;
//! 3. `acceptance_c5_reset_trigger_absent_from_cli_stdin_and_environment` — ни один из
//!    неподтверждённых триггеров (stdin-сессия, переменные окружения) не реализован: экран CLI
//!    не меняется;
//! 4. `acceptance_c5_declaring_code_marks_reset_as_draft_not_requirement` — код, объявляющий
//!    сброс, маркирует его черновиком KAS-D6C456E7/HITL#1, а не принятым требованием.
//!
//! Пункты C1 и C4 тестами НЕ покрыты сознательно: их содержание — решение Оператора, любая
//! проверка поведения сброса до HITL#1 была бы имитацией критерия приёмки.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use calk::{evaluate, CalcError, Calculator, USAGE_EXIT_CODE};

// ---------------------------------------------------------------------------
// Хелперы (только для этого файла)
// ---------------------------------------------------------------------------

/// Запускает бинар `calk` с аргументами: (stdout, stderr, код возврата).
fn run(args: &[&str]) -> (String, String, i32) {
    run_with(args, &[], None)
}

/// Запуск бинаря с доп. переменными окружения и (опционально) данными на stdin.
fn run_with(
    args: &[&str],
    environment: &[(&str, &str)],
    stdin: Option<&str>,
) -> (String, String, i32) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_calk"));
    command.args(args).stdout(Stdio::piped()).stderr(Stdio::piped());
    for (key, value) in environment {
        command.env(key, value);
    }
    if stdin.is_some() {
        command.stdin(Stdio::piped());
    }
    let mut child = command.spawn().expect("не удалось запустить бинар calk");
    if let Some(text) = stdin {
        // Закрытие трубы (drop) даёт процессу EOF; если stdin не читается — игнорируем ошибку.
        if let Some(mut pipe) = child.stdin.take() {
            let _ = pipe.write_all(text.as_bytes());
            let _ = pipe.flush();
        }
    }
    let output = child.wait_with_output().expect("не удалось дождаться бинар calk");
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

/// Текст между первой парой `{ … }` после `header` (тело enum/struct).
fn braced_body(source: &str, header: &str) -> String {
    let start = source
        .find(header)
        .unwrap_or_else(|| panic!("в исходнике не найден фрагмент «{header}»"));
    let open = start + source[start..].find('{').expect("открывающая скобка после заголовка");
    let from = open + 1;
    let mut depth = 1usize;
    for (offset, character) in source[from..].char_indices() {
        match character {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return source[from..from + offset].to_owned();
                }
            }
            _ => {}
        }
    }
    panic!("для «{header}» не найдена закрывающая скобка");
}

/// Идентификаторы, стоящие в начале строк (варианты enum, имена полей и т. п.).
fn line_start_identifiers(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.starts_with("//") && !line.is_empty())
        .map(|line| {
            line.chars()
                .take_while(|character| character.is_ascii_alphanumeric() || *character == '_')
                .collect::<String>()
        })
        .filter(|name| {
            name.chars()
                .next()
                .is_some_and(|character| character.is_ascii_uppercase())
        })
        .collect()
}

/// Имена полей структуры (`имя: тип,`).
fn struct_field_names(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.starts_with("//") && !line.is_empty())
        .filter_map(|line| {
            let (name, _) = line.split_once(':')?;
            let identifier = name
                .chars()
                .take_while(|character| character.is_ascii_alphanumeric() || *character == '_')
                .collect::<String>();
            (!identifier.is_empty() && identifier == name.trim()).then_some(identifier)
        })
        .collect()
}

/// Таблица `Вариант => код` из `src/error.rs` (строки вида `CalcError::Overflow => 8,`).
fn exit_code_table(source: &str) -> Vec<(String, u8)> {
    let mut table = Vec::new();
    for line in source.lines() {
        let Some(rest) = line.trim().strip_prefix("CalcError::") else {
            continue;
        };
        let Some(arrow) = rest.find("=>") else { continue };
        let name = rest[..arrow]
            .chars()
            .take_while(|character| character.is_ascii_alphanumeric() || *character == '_')
            .collect::<String>();
        let value = rest[arrow + 2..].trim().trim_end_matches(',').trim();
        if let Ok(code) = value.parse::<u8>() {
            table.push((name, code));
        }
    }
    table
}

/// Все варианты `CalcError` через публичный API (имя + рантайм-код + текст).
fn documented_variants() -> Vec<(String, u8, String)> {
    vec![
        ("EmptyExpression", CalcError::EmptyExpression),
        ("InvalidNumber", CalcError::InvalidNumber("1.5".to_owned())),
        ("Syntax", CalcError::Syntax("…".to_owned())),
        ("DivisionByZero", CalcError::DivisionByZero),
        ("RemainderByZero", CalcError::RemainderByZero),
        ("NegativeExponent", CalcError::NegativeExponent(-1)),
        ("Overflow", CalcError::Overflow),
    ]
    .into_iter()
    .map(|(name, error)| (name.to_owned(), error.exit_code(), error.to_string()))
    .collect()
}

/// Слова, которыми мог бы быть назван неподтверждённый интерфейс/ошибка сброса.
const RESET_WORDS: &[&str] = &[
    "reset", "clear", "purge", "forget", "wipe", "restore", "сброс", "очистк",
];

/// Обращение к данным вне памяти процесса (файлы, окружение, сеть, хранилища).
const EXTERNAL_STATE_TOKENS: &[&str] = &[
    "fs::",
    "file::create",
    "file::open",
    "env::var",
    "env::set_var",
    "tcpstream",
    "udpsocket",
    "sqlite",
    "redis",
    "serde_json",
];

// ---------------------------------------------------------------------------
// C3 (негативная граница): контракт ошибок НЕ расширен неподтверждёнными «ошибками сброса»
// ---------------------------------------------------------------------------

/// C3: ожидаемые ошибки сброса ТЗ не заданы, поэтому новые классы ошибок и коды возврата
/// появятся только после HITL#1. Проверяется: ровно 7 документированных вариантов
/// `CalcError`, их коды совпадают со статической таблицей `src/error.rs` и README (2–8,
/// уникальны, ненулевые), ни имя варианта, ни текст сообщения не относятся к сбросу,
/// а сам `Calculator::reset` не возвращает ошибку (сигнатура — `bool`).
#[test]
fn acceptance_c3_no_invented_error_contract_for_reset() {
    let error_source = read_manifest_file("src/error.rs");

    // 1) Состав ошибок: ровно подтверждённый набор, ничего «сбросового» не добавлено.
    let declared = line_start_identifiers(&braced_body(&error_source, "pub enum CalcError"));
    let expected: Vec<String> = documented_variants()
        .iter()
        .map(|(name, _, _)| name.clone())
        .collect();
    assert_eq!(
        declared, expected,
        "состав CalcError вышел за подтверждённый контракт (до HITL#1 расширять нельзя)"
    );

    for name in &declared {
        let lowered = name.to_lowercase();
        for word in RESET_WORDS {
            assert!(
                !lowered.contains(word),
                "вариант ошибки «{name}» назван по теме сброса — требование C3 не подтверждено"
            );
        }
    }
    for (_, _, message) in documented_variants() {
        let lowered = message.to_lowercase();
        for word in RESET_WORDS {
            assert!(
                !lowered.contains(word),
                "текст ошибки «{message}» описывает сброс — требование C3 не подтверждено"
            );
        }
    }
    // В модуле ошибок нет ни одного упоминания сброса (в том числе в комментариях-контрактах).
    let lowered_error_source = error_source.to_lowercase();
    for word in ["reset", "сброс"] {
        assert!(
            !lowered_error_source.contains(word),
            "src/error.rs упоминает сброс («{word}») до формулировки AC в C3"
        );
    }

    // 2) Таблица кодов: статическая (из исходника) и рантайм-коды совпадают.
    let table = exit_code_table(&error_source);
    assert_eq!(
        table.len(),
        declared.len(),
        "в src/error.rs не у всех вариантов объявлен код возврата: {table:?}"
    );
    let mut codes = Vec::new();
    for (name, runtime_code, _) in documented_variants() {
        let parsed = table
            .iter()
            .find(|(table_name, _)| *table_name == name)
            .unwrap_or_else(|| panic!("код для варианта «{name}» не найден в src/error.rs"));
        assert_eq!(
            parsed.1, runtime_code,
            "таблица кодов в src/error.rs разошлась с CalcError::exit_code для «{name}»"
        );
        assert!(
            (2..=8).contains(&runtime_code),
            "код {runtime_code} варианта «{name}» вне задокументированного диапазона 2–8"
        );
        assert_ne!(runtime_code, 0, "нулевой код возврата у «{name}»");
        codes.push(runtime_code);
    }
    let mut unique = codes.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(codes.len(), unique.len(), "коды возврата не уникальны: {codes:?}");

    // 3) README: таблица «Ошибки и коды возврата» не расширена строкой про сброс.
    let readme = read_manifest_file("README.md");
    let section = readme_section(&readme, "Ошибки и коды возврата").to_lowercase();
    for word in RESET_WORDS {
        assert!(
            !section.contains(word),
            "в таблице кодов README появилась строка про сброс («{word}») — AC не подтверждены"
        );
    }

    // 4) Публичный контракт: сброс не возвращает Result — новых ошибок у него нет.
    let mut calculator = Calculator::new();
    let status: bool = calculator.reset();
    assert!(!status, "свежая сессия уже пуста — ожидаемый черновик: false");
    assert_eq!(calculator.evaluate("5 % 2"), Ok(1));
    let status: bool = calculator.reset();
    assert!(status, "непустая сессия — false/true статус, без ошибки");
    // Ошибки ядра остаются единственными источниками ненулевых кодов CLI.
    assert!(matches!(
        evaluate("7 % 0"),
        Err(CalcError::RemainderByZero)
    ));
}

// ---------------------------------------------------------------------------
// C2 (негативная граница): сбрасывать нечего, кроме состояния сессии в памяти
// ---------------------------------------------------------------------------

/// C2: область действия сброса не согласована, поэтому в текущем состоянии проекта
/// **нет внешних данных**, которые сброс мог бы затронуть: состояние `Calculator` живёт
/// только в памяти процесса (поля `last_result`/`history`), `src/` не обращается к файлам,
/// переменным окружения и сети, а CLI-процессы не разделяют состояние между запусками.
/// Любое появление внешнего хранилища/кэша означало бы реализацию неподтверждённой части C2.
#[test]
fn acceptance_c2_reset_scope_is_in_process_session_state_only() {
    // 1) Единственный сбрасываемый объект — поля сессии в памяти.
    let calculator_source = read_manifest_file("src/calculator.rs");
    let body = braced_body(&calculator_source, "pub struct Calculator");
    assert_eq!(
        struct_field_names(&body),
        vec!["last_result".to_owned(), "history".to_owned()],
        "у Calculator появились новые поля — объект сброса расширен без решения HITL#1"
    );
    assert!(
        body.contains("Option<i64>") && body.contains("Vec<i64>"),
        "сбрасываемое состояние вышло за in-memory типы (черновик README): {body}"
    );

    // 2) Обращений к данным вне процесса в исходниках нет.
    let sources = source_files();
    assert!(sources.len() >= 5, "подозрительно мало исходников: {sources:?}");
    for file in &sources {
        let text = std::fs::read_to_string(file)
            .unwrap_or_else(|error| panic!("не удалось прочитать {file:?}: {error}"))
            .to_lowercase();
        for token in EXTERNAL_STATE_TOKENS {
            assert!(
                !text.contains(token),
                "{file:?} обращается к внешним данным («{token}») — до HITL#1 сброс не должен \
                 иметь внешних хранилищ/триггеров"
            );
        }
    }

    // 3) Поведение: сброс виден только внутри процесса-владельца сессии.
    let mut first = Calculator::new();
    let mut second = Calculator::new();
    assert_eq!(first.evaluate("40 + 2"), Ok(42));
    assert!(second.evaluate("2 ^ 3").is_ok());
    assert!(first.reset());
    assert!(first.is_empty(), "собственное состояние обязано очиститься");
    assert_eq!(
        second.history(),
        &[8][..],
        "сброс первой сессии затронул вторую — появилось общее (глобальное) состояние"
    );

    // 4) Между процессами CLI сбрасывать нечего: аргументы про «сброс» не меняют
    //    результат последующих запусков, файлы/состояние между процессами отсутствуют.
    let (before, _, before_code) = run(&["5 % 2"]);
    assert_eq!((before.as_str(), before_code), ("1", 0));
    for word in ["reset", "--reset", "-r", "clear"] {
        let (stdout, _, code) = run(&[word]);
        assert_eq!(stdout, "", "для {word:?} вывод запрещён");
        assert_ne!(code, 0, "для {word:?} неподтверждённый интерфейс не должен завершаться успехом");
    }
    let (after, _, after_code) = run(&["5 % 2"]);
    assert_eq!(
        (after.as_str(), after_code),
        ("1", 0),
        "запуски «сбросовых» слов изменили поведение CLI — появилось неподтверждённое состояние"
    );
    assert_eq!(before, after);
}

// ---------------------------------------------------------------------------
// C5: незапрограммированные триггеры сброса (stdin-сессия, переменные окружения)
// ---------------------------------------------------------------------------

/// C5: триггер сброса (C2 ФТ «команда, API-вызов, UI-действие, системное событие,
/// автоматическое условие») не подтверждён, поэтому ни один канал запуска не должен его
/// реализовывать: CLI не переходит в интерактивный/сессийный режим при данных на stdin
/// и не реагирует на переменные окружения — экран остаётся прежним (usage, код 1;
/// результат, код 0).
#[test]
fn acceptance_c5_reset_trigger_absent_from_cli_stdin_and_environment() {
    // 1) stdin с «командами» не открывает интерактивный режим: по-прежнему usage и код 1.
    let (stdout, stderr, code) = run_with(&[], &[], Some("reset\n5 % 2\n"));
    assert_eq!(
        code,
        i32::from(USAGE_EXIT_CODE),
        "stdin-триггер не подтверждён, но изменил код возврата; stderr: {stderr}"
    );
    assert_eq!(stdout, "", "интерактивный режим выдал результат в stdout");
    assert!(stderr.contains("usage"), "stderr: {stderr}");
    assert!(
        !stderr.to_lowercase().contains("reset") && !stderr.contains("сброс"),
        "stderr анонсирует неподтверждённый сброс: {stderr}"
    );

    // Данные на stdin при корректном аргументе не добавляют «вторую команду» и не меняют вывод.
    let (stdout, _, code) = run_with(&["5 % 2"], &[], Some("reset\n"));
    assert_eq!((stdout.as_str(), code), ("1", 0), "stdin повлиял на успешный экран");

    // 2) Переменные окружения — «автоматические условия» сброса — не реализованы.
    let (baseline_stdout, baseline_stderr, baseline_code) = run(&["5 % 2"]);
    let (baseline_usage_stdout, baseline_usage_stderr, baseline_usage_code) = run(&[]);
    for (key, value) in [
        ("CALK_RESET", "1"),
        ("CALK_RESET_ON_START", "true"),
        ("CALK_SESSION", "reset"),
        ("RESET", "1"),
        ("CALK_HISTORY", "clear"),
    ] {
        let (stdout, stderr, code) = run_with(&["5 % 2"], &[(key, value)], None);
        assert_eq!(
            (stdout.as_str(), stderr.as_str(), code),
            (
                baseline_stdout.as_str(),
                baseline_stderr.as_str(),
                baseline_code
            ),
            "переменная «{key}» изменила успешный экран CLI — триггер сброса не подтверждён"
        );

        let (stdout, stderr, code) = run_with(&[], &[(key, value)], None);
        assert_eq!(
            (stdout.as_str(), stderr.as_str(), code),
            (
                baseline_usage_stdout.as_str(),
                baseline_usage_stderr.as_str(),
                baseline_usage_code
            ),
            "переменная «{key}» изменила usage-экран CLI"
        );
    }
}

// ---------------------------------------------------------------------------
// C5: код, объявляющий сброс, маркирует его черновиком, а не принятым требованием
// ---------------------------------------------------------------------------

/// C5: «текущий статус черновика не является критерием приёмки» — проверяемая часть:
/// там, где сброс объявлен в коде, он обязан быть помечен как черновик KAS-D6C456E7,
/// ожидающий HITL#1. Иначе реализация выдаётся за подтверждённое требование, а регрессия
/// становится неотличимой от согласованного контракта.
#[test]
fn acceptance_c5_declaring_code_marks_reset_as_draft_not_requirement() {
    let declaring: Vec<PathBuf> = source_files()
        .into_iter()
        .filter(|file| {
            std::fs::read_to_string(file)
                .map(|source| source.contains("pub fn reset"))
                .unwrap_or(false)
        })
        .collect();
    assert!(
        !declaring.is_empty(),
        "в src/ не осталось объявления сброса — черновой контракт исчез из кода без решения HITL#1"
    );
    for file in &declaring {
        let source = std::fs::read_to_string(file)
            .unwrap_or_else(|error| panic!("не удалось прочитать {file:?}: {error}"));
        let lowered = source.to_lowercase();
        assert!(
            file.ends_with("calculator.rs"),
            "сброс объявлен вне src/calculator.rs: {file:?} — объём реализации не подтверждён"
        );
        for marker in ["чернов", "kas-d6c456e7", "hitl#1", "уточнить"] {
            assert!(
                lowered.contains(marker),
                "{file:?} не помечен маркером черновика «{marker}» (C5: статус черновика)"
            );
        }
        // Запрет внешнего интерфейса зафиксирован в комментарии модуля: CLI не расширен
        // и прямо назван неподтверждённым (иначе черновик читается как принятый контракт).
        assert!(
            lowered.contains("cli"),
            "{file:?} не документирует отношение к CLI — граница ответственности не видна"
        );
        assert!(
            lowered.contains("не подтвержд") || lowered.contains("не затронут"),
            "{file:?} не помечает внешний интерфейс сброса как неподтверждённый (запрет C5)"
        );
    }
}
