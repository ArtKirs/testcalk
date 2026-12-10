//! Интеграционные тесты операторов `%` и `^` — по критериям приёмки ТЗ.
//! Проверяют публичный API (`calk::evaluate`) и контракт CLI (stdout/stderr/код возврата).

use std::process::Command;

use calk::{evaluate, CalcError};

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

/// Критерий: `calk` корректно вычисляет валидные выражения с `%`.
#[test]
fn remainder_valid_expressions() {
    assert_eq!(evaluate("5 % 2"), Ok(1));
    assert_eq!(evaluate("0 % 7"), Ok(0));
    assert_eq!(evaluate("0 % 1"), Ok(0));
    assert_eq!(evaluate("0 % -1"), Ok(0));
    assert_eq!(evaluate("-0 % 1"), Ok(0));
    assert_eq!(evaluate("7 % -2"), Ok(1));
    assert_eq!(evaluate("-7 % 2"), Ok(-1));
}

/// Критерий: `calk` корректно вычисляет валидные выражения с `^`.
#[test]
fn power_valid_expressions() {
    assert_eq!(evaluate("2 ^ 3"), Ok(8));
    assert_eq!(evaluate("0 ^ 5"), Ok(0));
    assert_eq!(evaluate("5 ^ 0"), Ok(1));
    assert_eq!(evaluate("0 ^ 0"), Ok(1));
    assert_eq!(evaluate("(-2) ^ 2"), Ok(4));
    assert_eq!(evaluate("(-2) ^ 3"), Ok(-8));
}

/// Критерий: остаток от деления на ноль — ошибка с ненулевым кодом возврата.
#[test]
fn remainder_by_zero_fails() {
    for input in ["7 % 0", "5 % 0", "0 % 0"] {
        let error = evaluate(input).expect_err("ожидалась ошибка");
        assert_eq!(error, CalcError::RemainderByZero, "для {input}");
        assert_ne!(error.exit_code(), 0, "для {input}");
    }
}

/// Критерий: отрицательный показатель `^` — ошибка с ненулевым кодом возврата.
#[test]
fn negative_exponent_fails() {
    for input in ["5 ^ -1", "0 ^ -1", "2 ^ -3", "(-2) ^ -1"] {
        let error = evaluate(input).expect_err("ожидалась ошибка");
        assert!(
            matches!(error, CalcError::NegativeExponent(_)),
            "для {input} получено {error:?}"
        );
        assert_ne!(error.exit_code(), 0, "для {input}");
    }
}

/// Критерий: пустая схема и невалидные числа дают ошибку того же класса, что и раньше.
#[test]
fn legacy_errors_are_preserved() {
    assert_eq!(evaluate(""), Err(CalcError::EmptyExpression));
    assert_eq!(evaluate("   "), Err(CalcError::EmptyExpression));
    assert!(matches!(
        evaluate("1.5 ^ 2"),
        Err(CalcError::InvalidNumber(_))
    ));
    assert!(matches!(
        evaluate("3.0 % 2"),
        Err(CalcError::InvalidNumber(_))
    ));
    assert!(matches!(evaluate("a ^ b"), Err(CalcError::InvalidNumber(_))));
}

/// Критерий: синтаксически незавершённые выражения с `%` и `^` — ошибки.
#[test]
fn incomplete_expressions_fail() {
    for input in ["%", "^", "0 %", "1 ^", "^ 2", "% 2", "1 %", "1 ^"] {
        let error = evaluate(input).expect_err("ожидалась ошибка");
        assert_ne!(error.exit_code(), 0, "для {input}");
    }
}

/// Критерий: поведение и синтаксис существующих выражений не изменился.
#[test]
fn existing_expressions_unchanged() {
    assert_eq!(evaluate("1 + 2"), Ok(3));
    assert_eq!(evaluate("10 - 4"), Ok(6));
    assert_eq!(evaluate("3 * 4"), Ok(12));
    assert_eq!(evaluate("9 / 4"), Ok(2));
    assert_eq!(evaluate("2 + 3 * 4"), Ok(14));
    assert_eq!(evaluate("(2 + 3) * 4"), Ok(20));
}

/// Приоритет и ассоциативность из ТЗ.
#[test]
fn precedence_contract() {
    assert_eq!(evaluate("2 + 3 % 2"), Ok(3));
    assert_eq!(evaluate("2 * 3 % 4"), Ok(2));
    assert_eq!(evaluate("2 ^ 2 % 3"), Ok(1));
    assert_eq!(evaluate("2 % 3 ^ 2"), Ok(2));
    assert_eq!(evaluate("2 ^ 3 ^ 2"), Ok(512));
}

/// Переполнение `i64` — ошибка, а не паника.
#[test]
fn overflow_is_error() {
    assert_eq!(evaluate("2 ^ 1000"), Err(CalcError::Overflow));
    assert_ne!(CalcError::Overflow.exit_code(), 0);
}

/// Контракт CLI: результат в stdout, код возврата 0.
#[test]
fn cli_prints_integer_result_on_success() {
    let (stdout, stderr, code) = run(&["5 % 2"]);
    assert_eq!(code, 0);
    assert_eq!(stdout, "1");
    assert_eq!(stderr, "");

    let (stdout, _, code) = run(&["2 ^ 3"]);
    assert_eq!(code, 0);
    assert_eq!(stdout, "8");
}

/// Контракт CLI: ошибки идут в stderr с ненулевым кодом возврата.
#[test]
fn cli_reports_errors_with_non_zero_exit_code() {
    let (stdout, stderr, code) = run(&["7 % 0"]);
    assert_ne!(code, 0);
    assert_eq!(stdout, "");
    assert!(stderr.contains("остаток"), "stderr: {stderr}");

    let (stdout, stderr, code) = run(&["5 ^ -1"]);
    assert_ne!(code, 0);
    assert_eq!(stdout, "");
    assert!(stderr.contains("показатель"), "stderr: {stderr}");

    let (_, stderr, code) = run(&[""]);
    assert_ne!(code, 0);
    assert!(stderr.contains("пустое"), "stderr: {stderr}");

    // коды разных классов ошибок различаются
    assert_eq!(code, CalcError::EmptyExpression.exit_code() as i32);
    assert_eq!(run(&["1.5 ^ 2"]).2, CalcError::InvalidNumber(String::new()).exit_code() as i32);
}

/// Контракт CLI: вызов без аргумента — ошибка использования с ненулевым кодом.
#[test]
fn cli_without_arguments_fails() {
    let (stdout, stderr, code) = run(&[]);
    assert_ne!(code, 0);
    assert_eq!(stdout, "");
    assert!(stderr.contains("usage"), "stderr: {stderr}");
}

/// Контракт CLI: лишний аргумент — та же ошибка использования (`calk` принимает ровно один).
#[test]
fn cli_with_extra_argument_fails() {
    let (stdout, stderr, code) = run(&["5 % 2", "лишний"]);
    assert_eq!(code, calk::USAGE_EXIT_CODE as i32);
    assert_ne!(code, 0);
    assert_eq!(stdout, "");
    assert!(stderr.contains("usage"), "stderr: {stderr}");
    assert!(stderr.contains("лишний"), "stderr: {stderr}");
}

/// Контракт CLI: нулевой результат — не ошибка; «ноль» в экране не маскируется кодом возврата.
#[test]
fn cli_zero_result_is_success() {
    let (stdout, stderr, code) = run(&["0 % 7"]);
    assert_eq!(code, 0);
    assert_eq!(stdout, "0");
    assert_eq!(stderr, "");

    let (stdout, _, code) = run(&["0 ^ 5"]);
    assert_eq!(code, 0);
    assert_eq!(stdout, "0");
}

/// Индикатор из дизайн-плана: код возврата процесса совпадает с [`calk::CalcError::exit_code`]
/// класса ошибки — скрипты различают причины (`% 0`, `^ -n`, синтаксис, переполнение, …)
/// без парсинга текста, и ни одна ошибка не возвращает ноль.
#[test]
fn cli_exit_code_matches_error_class() {
    for input in [
        "",
        "1.5 ^ 2",
        "1 %",
        "1 ^",
        "% 2",
        "^ 2",
        "6 / 0",
        "7 % 0",
        "5 ^ -1",
        "2 ^ 1000",
    ] {
        let (_, stderr, code) = run(&[input]);
        let expected = evaluate(input)
            .expect_err("ожидалась ошибка")
            .exit_code() as i32;
        assert_ne!(code, 0, "для {input:?}");
        assert_eq!(code, expected, "для {input:?} (stderr: {stderr})");
    }
}
