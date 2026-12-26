//! Приёмочные интеграционные тесты KAS-CCEC0412: CLI-команда `pow a b`.
//!
//! Проверяют экран CLI (presentation-слой `src/main.rs` + реестр `src/command.rs`)
//! на реальном бинаре `calk` — то, что unit-тесты `src/` в процессе ОС не проверяют:
//!
//! | Состояние экрана (дизайн-план ТЗ)  | Контракт                                        |
//! | ---------------------------------- | ----------------------------------------------- |
//! | Успех                              | целое `i64` в `stdout`, код `0`, `stderr` пуст  |
//! | Переполнение (`pow 2 63`)          | `calk: …` в `stderr`, код `8` (`Overflow`)      |
//! | Ошибка разбора (`pow x 2`)         | `stderr` с классом, код `3` (`InvalidNumber`)   |
//! | Ошибка показателя (`pow 5 -1`)     | `stderr` с классом, код `7` (`NegativeExponent`)|
//! | Неверная арность (`pow 2`)         | `usage:`-подсказка в `stderr`, код `1`          |
//!
//! Арифметика и классы ошибок не дублируются: ожидаемые значения берутся из публичного
//! API (`calk::dispatch`, [`calk::CalcError::exit_code`]) — тест сверяет экран с контрактом
//! бэкенда, а не пересчитывает степень.

use std::process::Command;

use calk::{dispatch, CalcError, USAGE_EXIT_CODE};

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

/// Критерий ТЗ: команда `pow` доступна в CLI — корректные вызовы печатают `i64`
/// в `stdout`, `stderr` пуст, код возврата `0` (пример из ТЗ: `pow 2 10` → `1024`).
#[test]
fn cli_pow_success_prints_integer_and_exits_zero() {
    for (arguments, expected) in [
        (vec!["pow", "2", "10"], "1024"),
        (vec!["pow", "10", "18"], "1000000000000000000"),
        (vec!["pow", "-2", "3"], "-8"),
        (vec!["pow", "-2", "63"], "-9223372036854775808"),
        (vec!["pow", "1_000", "2"], "1000000"),
        (vec!["pow 2 10"], "1024"),
    ] {
        let (stdout, stderr, code) = run(&arguments);
        assert_eq!(code, 0, "для {arguments:?}, stderr: {stderr}");
        assert_eq!(stdout, expected, "для {arguments:?}");
        assert_eq!(stderr, "", "для {arguments:?}");
    }
}

/// Нулевой результат — успех, а не ошибка: экран не маскирует `0` ненулевым кодом.
#[test]
fn cli_pow_zero_result_is_success() {
    let (stdout, stderr, code) = run(&["pow", "0", "5"]);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout, "0");
    assert_eq!(stderr, "");
}

/// Документированные состояния экрана (README, «Команда `pow a b`»): конвенции
/// `0^0 == 1`, `a^0 == 1`, `a^1 == a` и необязательный ведущий `+` операнда печатают `1`/`a`
/// как успех (код `0`, пустой `stderr`) — на реальном бинаре, а не только на уровне `dispatch`.
#[test]
fn cli_pow_conventions_print_success() {
    for (arguments, expected) in [
        (vec!["pow", "0", "0"], "1"),
        (vec!["pow", "7", "0"], "1"),
        (vec!["pow", "5", "1"], "5"),
        (vec!["pow", "+3", "2"], "9"),
    ] {
        let (stdout, stderr, code) = run(&arguments);
        assert_eq!(code, 0, "для {arguments:?}, stderr: {stderr}");
        assert_eq!(stdout, expected, "для {arguments:?}");
        assert_eq!(stderr, "", "для {arguments:?}");
    }
}

/// Граничный случай ТЗ KAS-CCEC0412 на реальном бинаре: огромный показатель при основаниях
/// `0`, `1`, `-1` — точное значение и код `0` (ложного переполнения нет), а `|base| >= 2`
/// с таким показателем остаётся `Overflow` (код `8`). Экран не зависает и не паникует.
#[test]
fn cli_pow_huge_exponent_has_no_false_overflow() {
    for (arguments, expected) in [
        (vec!["pow", "0", "4294967296"], "0"),
        (vec!["pow", "1", "9223372036854775807"], "1"),
        (vec!["pow", "-1", "9223372036854775807"], "-1"),
        (vec!["pow", "-1", "9223372036854775806"], "1"),
    ] {
        let (stdout, stderr, code) = run(&arguments);
        assert_eq!(code, 0, "для {arguments:?}, stderr: {stderr}");
        assert_eq!(stdout, expected, "для {arguments:?}");
        assert_eq!(stderr, "", "для {arguments:?}");
    }

    for arguments in [
        vec!["pow", "2", "4294967296"],
        vec!["pow", "2", "9223372036854775807"],
        vec!["pow", "-2", "9223372036854775807"],
    ] {
        let (stdout, stderr, code) = run(&arguments);
        assert_eq!(
            code,
            i32::from(CalcError::Overflow.exit_code()),
            "для {arguments:?}, stderr: {stderr}"
        );
        assert_ne!(code, 101, "для {arguments:?}: паника вместо ошибки");
        assert_eq!(stdout, "", "для {arguments:?}");
    }
}

/// Задокументированное отличие экрана (README): операнд команды принимает значение `i64::MIN`
/// (`pow -9223372036854775808 1` → то же число в `stdout`, код `0`), тогда как в режиме
/// выражения та же запись — `InvalidNumber` (код `3`): экран различает эти состояния.
#[test]
fn cli_pow_i64_min_operand_is_command_only() {
    let (stdout, stderr, code) = run(&["pow", "-9223372036854775808", "1"]);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert_eq!(stdout, "-9223372036854775808");
    assert_eq!(stderr, "");

    let (stdout, stderr, code) = run(&["-9223372036854775808 ^ 1"]);
    assert_eq!(stdout, "");
    assert_eq!(
        code,
        i32::from(CalcError::InvalidNumber(String::new()).exit_code()),
        "stderr: {stderr}"
    );
    assert!(stderr.contains("невалидное число"), "stderr: {stderr}");
}

/// Экран отделяет команду от выражения: `pow` с подчёркиванием в операндах работает
/// так же, как литералы в выражениях, и значение совпадает с API-контрактом.
#[test]
fn cli_pow_output_matches_public_api() {
    for arguments in [
        vec!["pow", "2", "10"],
        vec!["pow", "-2", "63"],
        vec!["pow", "0", "0"],
        vec!["pow", "7", "1"],
        vec!["pow", "123_456", "1"],
    ] {
        let expected = dispatch(arguments.clone()).expect("вызов должен быть валидным");
        let (stdout, stderr, code) = run(&arguments);
        assert_eq!(code, 0, "для {arguments:?}, stderr: {stderr}");
        assert_eq!(stdout, expected.to_string(), "для {arguments:?}");
    }
}

/// Критерий ТЗ: переполнение — штатная ошибка `Overflow` (код `8`) без паники
/// (пример из ТЗ: `pow 2 63`), `stdout` остаётся пустым.
#[test]
fn cli_pow_overflow_reports_overflow_class_without_panic() {
    for arguments in [
        vec!["pow", "2", "63"],
        vec!["pow", "10", "19"],
        vec!["pow", "-2", "64"],
        vec!["pow", "9223372036854775807", "2"],
    ] {
        let (stdout, stderr, code) = run(&arguments);
        assert_eq!(code, i32::from(CalcError::Overflow.exit_code()), "для {arguments:?}");
        assert_ne!(code, 0, "для {arguments:?}");
        // паника дала бы 101 — штатный механизм ошибок обязан вернуть класс ошибки.
        assert_ne!(code, 101, "для {arguments:?} — паника вместо ошибки");
        assert_eq!(stdout, "", "для {arguments:?}");
        assert!(
            stderr.contains(&CalcError::Overflow.to_string()),
            "для {arguments:?}, stderr: {stderr}"
        );
    }
}

/// Критерий ТЗ: невалидные строковые/вне `i64` аргументы — ошибка разбора
/// (`InvalidNumber`, код `3`) с указанием битого операнда.
#[test]
fn cli_pow_invalid_operand_reports_parse_error() {
    for (arguments, broken) in [
        (vec!["pow", "x", "2"], "x"),
        (vec!["pow", "2", "1.5"], "1.5"),
        (vec!["pow", "9223372036854775808", "1"], "9223372036854775808"),
        (vec!["pow", "2", "99999999999999999999"], "99999999999999999999"),
        (vec!["pow", "_1", "2"], "_1"),
    ] {
        let (stdout, stderr, code) = run(&arguments);
        assert_eq!(
            code,
            i32::from(CalcError::InvalidNumber(String::new()).exit_code()),
            "для {arguments:?}, stderr: {stderr}"
        );
        assert_eq!(stdout, "", "для {arguments:?}");
        assert!(stderr.contains("невалидное число"), "stderr: {stderr}");
        assert!(stderr.contains(broken), "в stderr должен быть битый операнд: {stderr}");
    }
}

/// Критерий ТЗ: отрицательный показатель отличается от переполнения и разбора —
/// `NegativeExponent` (код `7`), зеркально оператору `^`.
#[test]
fn cli_pow_negative_exponent_reports_exponent_class() {
    let (stdout, stderr, code) = run(&["pow", "5", "-1"]);
    assert_eq!(code, i32::from(CalcError::NegativeExponent(-1).exit_code()));
    assert_ne!(code, i32::from(CalcError::Overflow.exit_code()), "классы не смешаны");
    assert_eq!(stdout, "");
    assert!(stderr.contains("отрицательный показатель"), "stderr: {stderr}");
}

/// Критерий ТЗ: отсутствие или лишние операнды — ошибка использования (код `1`),
/// текст — подсказка `usage:` с именем команды, обе формы вызова.
#[test]
fn cli_pow_wrong_arity_reports_usage_with_hint() {
    for arguments in [
        vec!["pow"],
        vec!["pow", "2"],
        vec!["pow", "2", "3", "4"],
        vec!["pow 2"],
        vec!["pow 2 3 4"],
    ] {
        let (stdout, stderr, code) = run(&arguments);
        assert_eq!(code, i32::from(USAGE_EXIT_CODE), "для {arguments:?}, stderr: {stderr}");
        assert_eq!(stdout, "", "для {arguments:?}");
        assert!(
            stderr.starts_with("calk: usage: calk pow"),
            "для {arguments:?} подсказка должна называть команду: {stderr}"
        );
    }
}

/// Регрессия (предположение ТЗ): регистрация команды не меняет старый контракт
/// выражений на экране — результаты, тексты и коды прежние.
#[test]
fn cli_pow_registration_keeps_expression_contract() {
    for (expression, expected) in [("5 % 2", "1"), ("2 ^ 3", "8"), ("2**10", "1024")] {
        let (stdout, stderr, code) = run(&[expression]);
        assert_eq!((stdout.as_str(), stderr.as_str(), code), (expected, "", 0), "для {expression:?}");
    }

    let (stdout, stderr, code) = run(&["7 % 0"]);
    assert_eq!(stdout, "");
    assert_eq!(code, i32::from(CalcError::RemainderByZero.exit_code()));
    assert!(stderr.contains("остаток"), "stderr: {stderr}");

    // вызов без аргумента и с лишним — прежняя usage-подсказка базового режима
    let (_, stderr, code) = run(&[]);
    assert_eq!(code, i32::from(USAGE_EXIT_CODE), "stderr: {stderr}");
    assert!(stderr.starts_with("calk: usage: calk"), "stderr: {stderr}");
    assert_eq!(run(&["1 + 1", "лишний"]).2, i32::from(USAGE_EXIT_CODE));

    // аргумент, похожий на команду, но ею не являющийся, остаётся выражением (старый класс)
    let (stdout, stderr, code) = run(&["pow2 3"]);
    assert_eq!(stdout, "");
    assert_eq!(code, i32::from(CalcError::InvalidNumber(String::new()).exit_code()), "stderr: {stderr}");
}

/// Экран переживает не-UTF-8 аргументы argv (в Linux они допустимы): presentation-слой
/// конвертирует их lossy-способом, и бинар отвечает штатным кодом класса разбора —
/// не паникой (`main` через `std::env::args()` падал с кодом 101 до страховки в `main.rs`).
#[cfg(unix)]
#[test]
fn cli_pow_non_utf8_arguments_report_error_without_panic() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let invalid_operand = OsStr::from_bytes(&[0xFF, 0xFE]);
    for arguments in [
        vec![invalid_operand],
        vec![OsStr::new("pow"), invalid_operand, OsStr::new("2")],
        vec![OsStr::new("pow"), OsStr::new("2"), invalid_operand],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_calk"))
            .args(&arguments)
            .output()
            .expect("не удалось запустить бинар calk");
        let stderr = String::from_utf8_lossy(&output.stderr);
        // паника — код 101; сигнал (убийство процесса) — None; нужен штатный код класса.
        assert_eq!(
            output.status.code(),
            Some(i32::from(CalcError::InvalidNumber(String::new()).exit_code())),
            "для {arguments:?}: ожидался код разбора (3), stderr: {stderr}"
        );
        assert!(
            !stderr.to_lowercase().contains("panicked"),
            "для {arguments:?}: stderr содержит панику: {stderr}"
        );
        assert_eq!(String::from_utf8_lossy(&output.stdout), "", "для {arguments:?}");
    }
}
