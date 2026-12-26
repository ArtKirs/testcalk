//! Приёмочные интеграционные тесты KAS-CCEC0412: CLI-команда `pow a b`.
//!
//! Трассировка: имя каждого теста начинается с `acceptance_cN_`, где `N` — номер пункта
//! секции «Критерии приёмки» ТЗ (нумерация — по порядку в ТЗ):
//!
//! | #  | Критерий приёмки                                                        | Тест(ы)                                             |
//! | -- | ------------------------------------------------------------------------ | --------------------------------------------------- |
//! | C1 | Команда `pow` доступна в CLI `testcalk`                                  | `acceptance_c1_pow_command_is_registered_and_reachable` |
//! | C2 | Корректные неотрицательные `b` → ожидаемый `i64`-результат               | `acceptance_c2_nonnegative_exponents_return_expected_i64` |
//! | C3 | `pow 2 10` приводит к значению `1024` (формат вывода не фиксирован)      | `acceptance_c3_pow_2_10_yields_1024`                |
//! | C4 | Результат вне `i64` → ошибка переполнения                                | `acceptance_c4_out_of_range_result_is_overflow_error` |
//! | C5 | `pow 2 63` завершается ошибкой переполнения                              | `acceptance_c5_pow_2_63_reports_overflow`           |
//! | C6 | Нет паники при переполнении                                              | `acceptance_c6_overflow_never_panics`               |
//! | C7 | Невалидные строковые аргументы → ошибка разбора                          | `acceptance_c7_invalid_string_arguments_are_parse_errors` |
//! | C8 | Неверное количество аргументов → ошибка использования                  | `acceptance_c8_wrong_arity_is_usage_error`          |
//! | C9 | Unit-тесты на успех, переполнение и некорректные аргументы добавлены     | `acceptance_c9_unit_tests_cover_required_scenarios` |
//! | C10| `b < 0` и `0^0` подтверждаются unit-тестами после уточнения у Оператора  | `acceptance_c10_*` (частично HITL — см. отчёт)      |
//! | C11| Существующие unit-тесты не регрессировали (предположение ТЗ)            | `acceptance_c11_legacy_unit_tests_are_preserved`    |
//!
//! Проверяется публичный API crate (`calk::dispatch`, `calk::pow`, `calk::Command`, реестр
//! `calk::COMMANDS`/`POW_*`, `calk::CalcError`) и контракт реального бинаря `calk`
//! (stdout/stderr/код возврата). Ожидаемая арифметика берётся из `i64::checked_pow`
//! (независимый оракул), а не из реализации.
//!
//! Существующие файлы `tests/` не изменены; этот файл дополняет их именной трассировкой
//! по критериям текущего ТЗ.

use std::path::{Path, PathBuf};
use std::process::Command;

use calk::{
    dispatch, pow, CalcError, Command as CalkCommand, COMMANDS, POW_ARITY, POW_COMMAND,
    USAGE_EXIT_CODE,
};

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

/// Полностью необрабатываемый запуск: нужен для проверки отсутствия сигналов/паник.
fn run_raw(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_calk"))
        .args(args)
        .output()
        .expect("не удалось запустить бинар calk")
}

/// Первое целое в выводе (ТЗ не фиксирует формат: ищем значение, а не точную строку).
fn first_integer(text: &str) -> Option<i64> {
    text.split_whitespace().find_map(|word| word.parse::<i64>().ok())
}

/// Все `.rs` файлы `src/` — для проверки наличия unit-тестов (C9, C10, C11).
fn source_files() -> Vec<PathBuf> {
    fn walk(directory: &Path, out: &mut Vec<PathBuf>) {
        let entries = std::fs::read_dir(directory)
            .unwrap_or_else(|error| panic!("не удалось прочитать {directory:?}: {error}"));
        for entry in entries {
            let path = entry.expect("запись каталога src/").path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().and_then(|value| value.to_str()) == Some("rs") {
                out.push(path);
            }
        }
    }

    let mut files = Vec::new();
    walk(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    assert!(!files.is_empty(), "в src/ нет исходников");
    files
}

/// Тела всех `#[test]`-функций из `src/` (текст от атрибута до следующего атрибута/конца файла).
/// Метрика приёмки: «unit-тесты добавлены/не удалены»; зелёность обеспечивает запуск `cargo test`.
fn unit_test_bodies() -> Vec<String> {
    let mut bodies = Vec::new();
    for file in source_files() {
        let source = std::fs::read_to_string(&file)
            .unwrap_or_else(|error| panic!("не удалось прочитать {file:?}: {error}"));
        let mut haystack = source.as_str();
        while let Some(position) = haystack.find("#[test]") {
            let after = &haystack[position + "#[test]".len()..];
            let end = after.find("#[test]").unwrap_or(after.len());
            bodies.push(after[..end].to_owned());
            haystack = after;
        }
    }
    assert!(!bodies.is_empty(), "в src/ нет unit-тестов вообще");
    bodies
}

/// Сколько unit-тестов про `pow` упоминают хотя бы один маркер сценария.
fn pow_unit_tests_mentoring(markers: &[&str]) -> usize {
    unit_test_bodies()
        .iter()
        .filter(|body| body.contains("pow"))
        .filter(|body| markers.iter().any(|marker| body.contains(marker)))
        .count()
}

/// Сколько unit-тестов упоминают хотя бы один маркер (без привязки к `pow`).
fn unit_tests_mentoring(markers: &[&str]) -> usize {
    unit_test_bodies()
        .iter()
        .filter(|body| markers.iter().any(|marker| body.contains(marker)))
        .count()
}

// ---------------------------------------------------------------------------
// C1: команда `pow` доступна в CLI `testcalk`
// ---------------------------------------------------------------------------

/// Реестр знает команду, обе формы вызова доходят до арифметики, бинар отвечает кодом `0`.
#[test]
fn acceptance_c1_pow_command_is_registered_and_reachable() {
    // Реестр публичного API.
    assert_eq!(POW_COMMAND, "pow", "имя команды из ТЗ");
    assert!(
        COMMANDS.contains(&POW_COMMAND),
        "команда не зарегистрирована: {COMMANDS:?}"
    );
    assert_eq!(POW_ARITY, 2, "арность команды `pow a b`");

    // Разбор в команду и интроспекция.
    assert_eq!(
        CalkCommand::from_args(["pow", "2", "10"]),
        Ok(CalkCommand::Pow {
            base: 2,
            exponent: 10
        })
    );
    let command = CalkCommand::Pow {
        base: 2,
        exponent: 10,
    };
    assert_eq!(command.name(), POW_COMMAND);
    assert_eq!(command.arity(), POW_ARITY);
    assert_eq!(command.execute(), Ok(1024));
    assert!(CalkCommand::is_pow(["pow", "2", "10"]));
    assert!(CalkCommand::is_pow(["pow 2 10"]), "строковая форма вызова");

    // Публичный сервис «аргументы → результат».
    assert_eq!(dispatch(["pow", "2", "10"]), Ok(1024));

    // Реальный CLI: команда не трактуется как «неизвестная»/выражение — успех с кодом 0.
    let (stdout, stderr, code) = run(&["pow", "2", "10"]);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout, "1024");
    assert_eq!(stderr, "");
}

// ---------------------------------------------------------------------------
// C2: корректные неотрицательные `b` → ожидаемый `i64`-результат
//     (семантика неотрицательных показателей подтверждена кодом/README — см. п. 10
//      «Открытых вопросов»; ожидаемое значение считается независимым оракулом
//      `i64::checked_pow`, а не берётся из реализации)
// ---------------------------------------------------------------------------

#[test]
fn acceptance_c2_nonnegative_exponents_return_expected_i64() {
    let bases = [0i64, 1, 2, 3, 7, 10, -2, -3, 60, i64::MAX, i64::MIN];
    for exponent in 0u32..=12 {
        for base in bases {
            let expected = base.checked_pow(exponent);
            let arguments: Vec<String> =
                vec![POW_COMMAND.into(), base.to_string(), exponent.to_string()];

            // Публичный API команды.
            let via_command = dispatch(arguments.clone());
            // Ядро степени (`calk::pow`) обязано совпадать с командой.
            assert_eq!(
                via_command,
                pow(base, i64::from(exponent)),
                "для pow {base} {exponent}"
            );
            match expected {
                Some(value) => assert_eq!(via_command, Ok(value), "для pow {base} {exponent}"),
                None => assert_eq!(
                    via_command,
                    Err(CalcError::Overflow),
                    "для pow {base} {exponent}: ожидалось переполнение"
                ),
            }
        }
    }

    // Выборочно — через реальный CLI: экран печатает тот же `i64`.
    for (arguments, expected) in [
        (vec!["pow", "3", "4"], 81i64),
        (vec!["pow", "-2", "10"], 1024),
        (vec!["pow", "10", "0"], 1),
        (vec!["pow", "0", "7"], 0),
        (vec!["pow", "12345", "1"], 12345),
    ] {
        let (stdout, stderr, code) = run(&arguments);
        assert_eq!(code, 0, "для {arguments:?}, stderr: {stderr}");
        assert_eq!(stdout, expected.to_string(), "для {arguments:?}");
    }
}

// ---------------------------------------------------------------------------
// C3: `pow 2 10` → значение `1024` (формат вывода ТЗ не фиксирует)
// ---------------------------------------------------------------------------

#[test]
fn acceptance_c3_pow_2_10_yields_1024() {
    // API: точное значение.
    assert_eq!(dispatch(["pow", "2", "10"]), Ok(1024), "пример из ТЗ");
    assert_eq!(pow(2, 10), Ok(1024));

    // CLI: код 0 и значение `1024` в выводе — без привязки к формату строки.
    let (stdout, _stderr, code) = run(&["pow", "2", "10"]);
    assert_eq!(code, 0, "stderr: {_stderr}");
    assert_eq!(
        first_integer(&stdout),
        Some(1024),
        "stdout должен содержать значение 1024: {stdout:?}"
    );

    // Строковая форма вызова даёт тот же результат.
    assert_eq!(dispatch(["pow 2 10"]), Ok(1024));
    assert_eq!(first_integer(&run(&["pow 2 10"]).0), Some(1024));
}

// ---------------------------------------------------------------------------
// C4: результат не помещается в `i64` → ошибка переполнения
// ---------------------------------------------------------------------------

#[test]
fn acceptance_c4_out_of_range_result_is_overflow_error() {
    for arguments in [
        vec!["pow", "2", "63"],
        vec!["pow", "10", "19"],
        vec!["pow", "-2", "64"],
        vec!["pow", "9223372036854775807", "2"],
        vec!["pow", "2", "1000"],
    ] {
        // API: штатный класс ошибки, ненулевой код.
        let error = dispatch(arguments.clone()).expect_err("ожидалось переполнение");
        assert_eq!(error, CalcError::Overflow, "для {arguments:?}");
        assert_ne!(error.exit_code(), 0, "для {arguments:?}");

        // CLI: тот же код класса, пустой stdout (значение-обёртка не печатается).
        let (stdout, stderr, code) = run(&arguments);
        assert_eq!(
            code,
            i32::from(CalcError::Overflow.exit_code()),
            "для {arguments:?}, stderr: {stderr}"
        );
        assert_eq!(stdout, "", "для {arguments:?}");
    }
}

// ---------------------------------------------------------------------------
// C5: конкретный пример ТЗ — `pow 2 63` завершается ошибкой переполнения
//     (`b = 63` принимается как показатель: ошибка класса «переполнение», а не разбор)
// ---------------------------------------------------------------------------

#[test]
fn acceptance_c5_pow_2_63_reports_overflow() {
    let error = dispatch(["pow", "2", "63"]).expect_err("пример из ТЗ: pow 2 63 → ошибка");
    assert_eq!(error, CalcError::Overflow);
    assert!(
        !matches!(error, CalcError::InvalidNumber(_)),
        "показатель 63 валиден — это не ошибка разбора"
    );
    assert!(
        !matches!(error, CalcError::Usage(_)),
        "арность соблюдена — это не ошибка использования"
    );

    let (stdout, stderr, code) = run(&["pow", "2", "63"]);
    assert_eq!(code, i32::from(CalcError::Overflow.exit_code()));
    assert_eq!(stdout, "");
    assert!(
        stderr.contains(&CalcError::Overflow.to_string()),
        "в stderr — сообщение класса Overflow: {stderr}"
    );
}

// ---------------------------------------------------------------------------
// C6: команда не паникует при переполнении
// ---------------------------------------------------------------------------

#[test]
fn acceptance_c6_overflow_never_panics() {
    for arguments in [
        vec!["pow", "2", "63"],
        vec!["pow", "10", "19"],
        vec!["pow", "-2", "64"],
        vec!["pow", "9223372036854775807", "2"],
        vec!["pow", "2", "9223372036854775807"],
    ] {
        let output = run_raw(&arguments);
        // Паника — код 101; сигнал (убийство процесса) — `None`. Штатный механизм ошибок
        // обязан вернуть код класса ошибки и завершиться нормально.
        assert!(
            output.status.code().is_some(),
            "для {arguments:?}: процесс убит сигналом (паника/UB?)"
        );
        assert_ne!(
            output.status.code(),
            Some(101),
            "для {arguments:?}: паника вместо ошибки переполнения"
        );
        let stderr = String::from_utf8_lossy(&output.stderr).to_lowercase();
        assert!(
            !stderr.contains("panicked"),
            "для {arguments:?}: stderr содержит панику: {stderr}"
        );
        assert_eq!(
            output.status.code(),
            Some(i32::from(CalcError::Overflow.exit_code())),
            "для {arguments:?}: ожидался код класса Overflow"
        );
    }

    // В-process паники тоже нет: `.unwrap_err` допустим только если результат — ошибка.
    assert_eq!(pow(2, 63), Err(CalcError::Overflow));
}

// ---------------------------------------------------------------------------
// C7: невалидные строковые аргументы → ошибка разбора (`InvalidNumber`, код 3)
// ---------------------------------------------------------------------------

#[test]
fn acceptance_c7_invalid_string_arguments_are_parse_errors() {
    for (arguments, broken) in [
        (vec!["pow", "x", "2"], "x"),
        (vec!["pow", "2", "y"], "y"),
        (vec!["pow", "1.5", "2"], "1.5"),
        (vec!["pow", "2", "0.5"], "0.5"),
        (vec!["pow", "9223372036854775808", "1"], "9223372036854775808"),
        (vec!["pow", "2", "99999999999999999999"], "99999999999999999999"),
        (vec!["pow", "_1", "2"], "_1"),
        (vec!["pow", "1_", "2"], "1_"),
        (vec!["pow", "1__000", "2"], "1__000"),
        (vec!["pow", "", "2"], ""),
    ] {
        // API: класс `InvalidNumber`, код 3, в сообщении — битый операнд.
        let error = dispatch(arguments.clone()).expect_err("ожидалась ошибка разбора");
        assert_eq!(
            error,
            CalcError::InvalidNumber(broken.to_owned()),
            "для {arguments:?}"
        );
        assert_eq!(error.exit_code(), 3, "для {arguments:?}");
        assert_ne!(error.exit_code(), 0, "для {arguments:?}");

        // CLI: код класса разбора, пустой stdout, в stderr упомянут битый операнд.
        let (stdout, stderr, code) = run(&arguments);
        assert_eq!(
            code,
            i32::from(CalcError::InvalidNumber(String::new()).exit_code()),
            "для {arguments:?}, stderr: {stderr}"
        );
        assert_eq!(stdout, "", "для {arguments:?}");
        assert!(stderr.contains(broken), "для {arguments:?}: {stderr}");
    }

    // Ошибка разбора отличается от переполнения и использования кодами.
    assert_ne!(
        CalcError::InvalidNumber("x".to_owned()).exit_code(),
        CalcError::Overflow.exit_code()
    );
    assert_ne!(
        CalcError::InvalidNumber("x".to_owned()).exit_code(),
        USAGE_EXIT_CODE
    );
}

// ---------------------------------------------------------------------------
// C8: неверное количество аргументов → ошибка использования (`Usage`, код 1)
// ---------------------------------------------------------------------------

#[test]
fn acceptance_c8_wrong_arity_is_usage_error() {
    for arguments in [
        vec!["pow"],
        vec!["pow", "2"],
        vec!["pow", "2", "10", "16"],
        vec!["pow 2"],
        vec!["pow 2 10 16"],
    ] {
        // API: класс `Usage`, код `USAGE_EXIT_CODE`, ненулевой.
        let error = dispatch(arguments.clone()).expect_err("ожидалась ошибка использования");
        assert!(
            matches!(error, CalcError::Usage(_)),
            "для {arguments:?} получено {error:?}"
        );
        assert_eq!(error.exit_code(), USAGE_EXIT_CODE, "для {arguments:?}");
        assert_ne!(error.exit_code(), 0, "для {arguments:?}");

        // CLI: usage-подсказка с именем команды в stderr, пустой stdout.
        let (stdout, stderr, code) = run(&arguments);
        assert_eq!(code, i32::from(USAGE_EXIT_CODE), "для {arguments:?}: {stderr}");
        assert_eq!(stdout, "", "для {arguments:?}");
        assert!(
            stderr.starts_with("calk: usage: calk pow"),
            "для {arguments:?} подсказка должна называть команду: {stderr}"
        );
    }

    // Ошибки «не команда» не смешиваются: арность отличается и от разбора, и от переполнения.
    assert_ne!(USAGE_EXIT_CODE, 3);
    assert_ne!(USAGE_EXIT_CODE, CalcError::Overflow.exit_code());
}

// ---------------------------------------------------------------------------
// C9: добавлены unit-тесты (успех / переполнение / некорректные аргументы)
// ---------------------------------------------------------------------------

/// Метрика приёмки: в `src/` есть `#[test]`-функции про `pow` на каждый обязательный
/// сценарий; зелёность самих unit-тестов обеспечивает прогон `cargo test`.
#[test]
fn acceptance_c9_unit_tests_cover_required_scenarios() {
    assert!(
        pow_unit_tests_mentoring(&["1024"]) >= 1,
        "нет unit-теста на успешное вычисление pow (ожидание 1024)"
    );
    assert!(
        pow_unit_tests_mentoring(&["Overflow"]) >= 1,
        "нет unit-теста на переполнение pow"
    );
    assert!(
        pow_unit_tests_mentoring(&["InvalidNumber"]) >= 1,
        "нет unit-теста на некорректные аргументы pow"
    );
}

// ---------------------------------------------------------------------------
// C10: `b < 0` и `0^0` — unit-тесты есть; семантика закреплена сквозной
//      согласованностью слоёв. Финальное подтверждение значений — HITL
//      («Открытые вопросы» README, п. 10), поэтому здесь проверяется
//      согласованность, а не фиксация значения сверх уже закреплённого кодом.
// ---------------------------------------------------------------------------

#[test]
fn acceptance_c10_negative_exponent_and_zero_to_zero_have_unit_tests() {
    assert!(
        pow_unit_tests_mentoring(&["NegativeExponent"]) >= 1,
        "нет unit-теста на отрицательный показатель `pow`"
    );
    assert!(
        pow_unit_tests_mentoring(&["pow(0, 0)", "\"0\", \"0\"", "0 ^ 0"]) >= 1,
        "нет unit-теста на `0^0` в контексте `pow`"
    );
}

/// Текущее подтверждённое кодом поведение (`README.md`, п. 10 открытых вопросов):
/// слои (функция `pow`, команда `dispatch`, CLI-экран, оператор `^`) не расходятся.
/// Абсолютная семантика `b < 0` / `0^0` остаётся на подтверждении Оператора (HITL).
#[test]
fn acceptance_c10_edge_semantics_are_consistent_across_layers() {
    for (base, exponent) in [(5i64, -1i64), (0, -3), (2, i64::MIN), (0, 0), (1, 0), (-7, 0)] {
        let arguments = vec![POW_COMMAND.to_owned(), base.to_string(), exponent.to_string()];
        let via_function = pow(base, exponent);
        let via_dispatch = dispatch(arguments.clone());
        assert_eq!(
            via_dispatch, via_function,
            "команда расходится с ядром для pow({base}, {exponent})"
        );

        // Тот же класс/код на экране CLI.
        let (stdout, stderr, code) = run(&[
            POW_COMMAND,
            &base.to_string(),
            &exponent.to_string(),
        ]);
        match &via_function {
            Ok(value) => {
                assert_eq!(code, 0, "для pow {base} {exponent}, stderr: {stderr}");
                assert_eq!(stdout, value.to_string(), "для pow {base} {exponent}");
            }
            Err(error) => {
                assert_ne!(error.exit_code(), 0, "для pow {base} {exponent}");
                assert_eq!(
                    code,
                    i32::from(error.exit_code()),
                    "для pow {base} {exponent}, stderr: {stderr}"
                );
                assert_eq!(stdout, "", "для pow {base} {exponent}");
            }
        }
    }
}

// ---------------------------------------------------------------------------
// C11 (предположение ТЗ): существующие unit-тесты не регрессировали
// ---------------------------------------------------------------------------

/// Legacy-unit-тесты остались в `src/` (пустая схема, `%`, `/`, литералы `_`, `**`).
/// Их зелёность после добавления команды подтверждается прогоном `cargo test`
/// (этот же прогон запускает все `#[cfg(test)]`-модули `src/`).
#[test]
fn acceptance_c11_legacy_unit_tests_are_preserved() {
    for (markers, description) in [
        (&["EmptyExpression"][..], "пустая схема"),
        (&["RemainderByZero"], "остаток от деления на ноль"),
        (&["DivisionByZero"], "деление на ноль"),
        (&["1_000"], "литералы с подчёркиванием"),
        (&["**"], "синоним `**`"),
        (&["precedence"], "приоритеты операторов"),
    ] {
        assert!(
            unit_tests_mentoring(markers) >= 1,
            "в src/ не осталось unit-тестов про {description} (маркеры: {markers:?})"
        );
    }

    // Поведенческая страховка той же предпосылки: старые режимы CLI живы после регистрации `pow`.
    assert_eq!(dispatch(["2 ^ 10"]), Ok(1024), "режим выражения не затронут");
    assert_eq!(dispatch(["5 % 2"]), Ok(1), "режим выражения не затронут");
    let (stdout, stderr, code) = run(&["2**10"]);
    assert_eq!((stdout.as_str(), stderr.as_str(), code), ("1024", "", 0));
}
