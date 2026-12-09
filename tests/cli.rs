//! Интеграционный тест реального бинаря `calk`: проверены фактические коды
//! возврата и потоки stdout/stderr (AC-1…AC-9, INT-4, INT-5, IMPL-4).

use std::process::{Command, Output};

use calk::cli::{
    EXIT_DIVISION_BY_ZERO, EXIT_INVALID_ARG_COUNT, EXIT_INVALID_NUMBER, EXIT_NON_FINITE_RESULT,
    EXIT_OK, EXIT_UNSUPPORTED_OPERATOR,
};

fn calk(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_calk"))
        .args(args)
        .output()
        .expect("бинарь calk должен собираться и запускаться")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).expect("вывод должен быть UTF-8")
}

fn assert_success(args: &[&str], expected_stdout: &str) {
    let output = calk(args);
    assert!(
        output.status.success(),
        "calk {args:?}: код {:?}, stderr {:?}",
        output.status.code(),
        text(&output.stderr)
    );
    assert_eq!(output.status.code(), Some(EXIT_OK));
    assert_eq!(text(&output.stdout), format!("{expected_stdout}\n"));
    assert!(
        output.stderr.is_empty(),
        "stderr должен быть пуст: {:?}",
        output.stderr
    );
}

fn assert_failure(args: &[&str], expected_code: i32, needle: &str) {
    let output = calk(args);
    let code = output
        .status
        .code()
        .expect("процесс должен завершиться сам");
    assert_ne!(code, EXIT_OK, "ожидался ненулевой код для calk {args:?}");
    assert_eq!(code, expected_code, "stderr: {:?}", text(&output.stderr));
    assert!(output.stdout.is_empty(), "при ошибке stdout пуст");
    let stderr = text(&output.stderr);
    assert!(
        stderr.contains(needle),
        "stderr должен содержать '{needle}': {stderr}"
    );
    assert!(
        stderr.contains("usage:"),
        "stderr должен содержать usage: {stderr}"
    );
}

#[test]
fn accepts_three_positional_arguments() {
    // FR-1, INT-1
    assert_success(&["7", "+", "3"], "10");
}

#[test]
fn acceptance_examples() {
    assert_success(&["7", "-", "3"], "4");
    assert_success(&["7", "*", "3"], "21");
    assert_success(&["10", "/", "2"], "5");
}

#[test]
fn boundary_zero_and_negative_cases() {
    // EDGE-1, EDGE-3
    assert_success(&["0", "+", "0"], "0");
    assert_success(&["0", "-", "0"], "0");
    assert_success(&["0", "*", "5"], "0");
    assert_success(&["5", "*", "0"], "0");
    assert_success(&["-1", "-", "-2"], "1");
    assert_success(&["1.5", "+", "2.5"], "4");
    assert_success(&["0.1", "+", "0.2"], "0.30000000000000004");
    assert_success(&[" 7 ", "+", " 3 "], "10");
    assert_success(&["-0", "+", "0"], "0");
}

#[test]
fn division_by_zero_exits_non_zero() {
    // AC-6
    assert_failure(&["10", "/", "0"], EXIT_DIVISION_BY_ZERO, "division by zero");
    assert_failure(&["0", "/", "0"], EXIT_DIVISION_BY_ZERO, "division by zero");
    assert_failure(&["5", "/", "-0"], EXIT_DIVISION_BY_ZERO, "division by zero");
}

#[test]
fn unsupported_operator_exits_non_zero() {
    // AC-7
    assert_failure(
        &["10", "^", "2"],
        EXIT_UNSUPPORTED_OPERATOR,
        "unsupported operator",
    );
    // EDGE-10
    assert_failure(
        &["7", "3", "+"],
        EXIT_UNSUPPORTED_OPERATOR,
        "unsupported operator",
    );
}

#[test]
fn wrong_argument_count_exits_non_zero() {
    // AC-8, EDGE-11
    assert_failure(&[], EXIT_INVALID_ARG_COUNT, "expected exactly 3 arguments");
    assert_failure(
        &["7"],
        EXIT_INVALID_ARG_COUNT,
        "expected exactly 3 arguments",
    );
    assert_failure(
        &["7", "+"],
        EXIT_INVALID_ARG_COUNT,
        "expected exactly 3 arguments",
    );
    assert_failure(&["7", "+", "3", "extra"], EXIT_INVALID_ARG_COUNT, "got 4");
}

#[test]
fn invalid_number_exits_non_zero() {
    // AC-9, EDGE-7, EDGE-12
    assert_failure(&["abc", "+", "3"], EXIT_INVALID_NUMBER, "invalid number");
    assert_failure(&["", "+", "3"], EXIT_INVALID_NUMBER, "invalid number");
    assert_failure(&["7", "+", "NaN"], EXIT_INVALID_NUMBER, "invalid number");
    assert_failure(&["7", "+", "7,3"], EXIT_INVALID_NUMBER, "invalid number");
}

#[test]
fn non_finite_result_exits_non_zero() {
    // EDGE-6
    assert_failure(
        &["1e308", "*", "10"],
        EXIT_NON_FINITE_RESULT,
        "not a finite number",
    );
}

#[test]
fn repeated_invocations_are_deterministic() {
    // NFR-1
    let first = calk(&["0.1", "+", "0.2"]);
    let second = calk(&["0.1", "+", "0.2"]);
    assert_eq!(first.status.code(), second.status.code());
    assert_eq!(first.stdout, second.stdout);
    assert_eq!(first.stderr, second.stderr);
}

#[test]
fn reports_error_for_unparseable_operand_before_compute() {
    // Порядок валидации фиксирован: первое число проверяется раньше оператора.
    assert_failure(&["zz", "^", "3"], EXIT_INVALID_NUMBER, "invalid number");
}

#[test]
fn does_not_read_stdin() {
    // NFR-2: никакого пользовательского ввода — процесс завершается сам.
    let child = Command::new(env!("CARGO_BIN_EXE_calk"))
        .args(["41", "+", "1"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("запуск бинаря");
    // stdin намеренно остаётся открытым и пустым: если бы CLI его читал,
    // ожидание ниже завершилось бы ошибкой/таймаутом на kill.
    let output = child.wait_with_output().expect("ожидание завершения");
    assert!(output.status.success());
    assert_eq!(text(&output.stdout), "42\n");
}

#[test]
fn help_like_flags_are_not_special_cased() {
    // FR-1: принимаются ровно три позиционных аргумента, флагов нет.
    assert_failure(&["--help"], EXIT_INVALID_ARG_COUNT, "usage:");
    assert_failure(&["-h", "+", "3"], EXIT_INVALID_NUMBER, "invalid number");
}

#[test]
fn works_with_many_arguments_and_localized_comma() {
    // EDGE-11 + EDGE-12 одновременно: сначала отсекается количество аргументов.
    assert_failure(
        &["7,5", "+", "3,5", "extra"],
        EXIT_INVALID_ARG_COUNT,
        "expected exactly 3 arguments",
    );
}
