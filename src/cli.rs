//! CLI-слой (FR-9, IMPL-4): аргументы процесса → значения ядра → вывод → код возврата.
//!
//! Логика намеренно отделена от `main` и параметризована потоками вывода, чтобы
//! тестироваться без реального терминала (IMPL-5): [`evaluate`] — чистая,
//! [`run`] — только запись в переданные `stdout`/`stderr`.

use std::fmt;
use std::io::Write;

use crate::calc::{calc, CalcError, Operator};
use crate::format::format_number;
use crate::parse::{parse_number, parse_operator};

/// Строка использования (FR-6, INT-5).
pub const USAGE: &str = "usage: calk <number> <operator> <number>   example: calk 7 + 3";

/// Успех (INT-4).
pub const EXIT_OK: i32 = 0;
/// Ошибка записи в поток вывода (stdout/stderr закрыт, broken pipe).
pub const EXIT_IO_ERROR: i32 = 1;
/// Неверное количество аргументов (FR-6, AC-8, EDGE-11).
pub const EXIT_INVALID_ARG_COUNT: i32 = 2;
/// Невалидное число (FR-3, AC-9, EDGE-7, EDGE-12).
pub const EXIT_INVALID_NUMBER: i32 = 3;
/// Неподдерживаемый оператор (FR-2, AC-7, EDGE-10).
pub const EXIT_UNSUPPORTED_OPERATOR: i32 = 4;
/// Деление на ноль (FR-5, AC-6, EDGE-2, EDGE-4).
pub const EXIT_DIVISION_BY_ZERO: i32 = 5;
/// Результат не является конечным числом (EDGE-6).
pub const EXIT_NON_FINITE_RESULT: i32 = 6;

/// Ошибки CLI-слоя (INT-7). `InvalidArgumentCount` живёт только здесь, не в ядре.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliError {
    /// Ожидается ровно три позиционных аргумента (FR-1, FR-6).
    InvalidArgumentCount(usize),
    /// Ошибка ядра вычислений/валидации.
    Core(CalcError),
}

impl CliError {
    /// Маппинг ошибки на код возврата (IMPL-4: все ошибки — ненулевой код).
    pub const fn exit_code(&self) -> i32 {
        match self {
            CliError::InvalidArgumentCount(_) => EXIT_INVALID_ARG_COUNT,
            CliError::Core(CalcError::InvalidNumber(_)) => EXIT_INVALID_NUMBER,
            CliError::Core(CalcError::UnsupportedOperator(_)) => EXIT_UNSUPPORTED_OPERATOR,
            CliError::Core(CalcError::DivisionByZero) => EXIT_DIVISION_BY_ZERO,
            CliError::Core(CalcError::NonFiniteResult) => EXIT_NON_FINITE_RESULT,
        }
    }
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CliError::InvalidArgumentCount(got) => {
                write!(f, "expected exactly 3 arguments, got {got}")
            }
            CliError::Core(err) => write!(f, "{err}"),
        }
    }
}

impl From<CalcError> for CliError {
    fn from(err: CalcError) -> Self {
        CliError::Core(err)
    }
}

impl std::error::Error for CliError {}

/// Разбирает аргументы командной строки и вычисляет результат — без I/O (FR-9).
///
/// Порядок валидации детерминирован: количество → первое число → оператор →
/// второе число → вычисление.
pub fn evaluate<S: AsRef<str>>(args: &[S]) -> Result<f64, CliError> {
    if args.len() != 3 {
        return Err(CliError::InvalidArgumentCount(args.len()));
    }

    let left = parse_number(args[0].as_ref())?;
    let operator: Operator = parse_operator(args[1].as_ref())?;
    let right = parse_number(args[2].as_ref())?;

    Ok(calc(left, operator, right)?)
}

/// Прогон CLI: одна строка результата в `stdout`, ошибка + usage в `stderr`
/// (FR-4, FR-5, IMPL-4). Возвращает код завершения процесса.
pub fn run<I, S, WO, WE>(args: I, stdout: &mut WO, stderr: &mut WE) -> i32
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
    WO: Write + ?Sized,
    WE: Write + ?Sized,
{
    let argv: Vec<String> = args
        .into_iter()
        .map(|arg| arg.as_ref().to_owned())
        .collect();

    match evaluate(&argv) {
        Ok(value) => {
            let line = format_number(value);
            match writeln!(stdout, "{line}") {
                Ok(()) => EXIT_OK,
                // NFR-4: не печатаем стек, только факт ошибки записи.
                Err(_) => {
                    let _ = writeln!(stderr, "error: failed to write result to stdout");
                    EXIT_IO_ERROR
                }
            }
        }
        Err(err) => {
            let code = err.exit_code();
            // Игнорируем ошибки самого stderr — код возврата уже ненулевой.
            let _ = writeln!(stderr, "error: {err}");
            let _ = writeln!(stderr, "{USAGE}");
            code
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_capture(args: &[&str]) -> (i32, String, String) {
        let mut stdout: Vec<u8> = Vec::new();
        let mut stderr: Vec<u8> = Vec::new();
        let code = run(args, &mut stdout, &mut stderr);
        (
            code,
            String::from_utf8(stdout).expect("stdout должен быть UTF-8"),
            String::from_utf8(stderr).expect("stderr должен быть UTF-8"),
        )
    }

    fn assert_success(args: &[&str], expected: &str) {
        let (code, out, err) = run_capture(args);
        assert_eq!(code, EXIT_OK, "stderr: {err}");
        assert_eq!(
            out,
            format!("{expected}\n"),
            "одна строка результата в stdout"
        );
        assert!(err.is_empty(), "при успехе stderr пуст: {err}");
    }

    fn assert_failure(args: &[&str], expected_code: i32, needle: &str) {
        let (code, out, err) = run_capture(args);
        assert_ne!(code, EXIT_OK, "ошибка обязана давать ненулевой код");
        assert_eq!(code, expected_code);
        assert!(out.is_empty(), "при ошибке stdout пуст: {out}");
        assert!(
            err.contains(needle),
            "сообщение должно содержать '{needle}': {err}"
        );
        assert!(
            err.contains("usage:"),
            "ошибка должна сопровождаться usage: {err}"
        );
        assert!(
            !err.contains("panicked") && !err.contains("backtrace"),
            "без stack trace (NFR-4): {err}"
        );
    }

    #[test]
    fn success_scenarios_print_single_line() {
        // AC-2…AC-5
        assert_success(&["7", "+", "3"], "10");
        assert_success(&["7", "-", "3"], "4");
        assert_success(&["7", "*", "3"], "21");
        assert_success(&["10", "/", "2"], "5");
    }

    #[test]
    fn zero_edge_cases() {
        // EDGE-1
        assert_success(&["0", "+", "0"], "0");
        assert_success(&["0", "-", "0"], "0");
        assert_success(&["0", "*", "5"], "0");
        assert_success(&["5", "*", "0"], "0");
    }

    #[test]
    fn negative_operands_parse_correctly() {
        // EDGE-3
        assert_success(&["-1", "-", "-2"], "1");
        assert_success(&["-1", "*", "-2"], "2");
        assert_success(&["1", "-", "-2"], "3");
    }

    #[test]
    fn fractional_results() {
        // EDGE-5
        assert_success(&["1.5", "+", "2.5"], "4");
        assert_success(&["0.1", "+", "0.2"], "0.30000000000000004");
        assert_success(&["1", "/", "4"], "0.25");
    }

    #[test]
    fn negative_zero_result_is_printed_as_zero() {
        // EDGE-9
        assert_success(&["0", "*", "-5"], "0");
        assert_success(&["-1", "*", "0"], "0");
    }

    #[test]
    fn division_by_zero_fails() {
        // AC-6, FR-5
        assert_failure(&["10", "/", "0"], EXIT_DIVISION_BY_ZERO, "division by zero");
    }

    #[test]
    fn zero_divided_by_zero_fails() {
        // EDGE-2
        assert_failure(&["0", "/", "0"], EXIT_DIVISION_BY_ZERO, "division by zero");
    }

    #[test]
    fn division_by_negative_zero_fails() {
        // EDGE-4
        assert_failure(&["5", "/", "-0"], EXIT_DIVISION_BY_ZERO, "division by zero");
    }

    #[test]
    fn unsupported_operator_fails() {
        // AC-7, FR-2
        assert_failure(
            &["10", "^", "2"],
            EXIT_UNSUPPORTED_OPERATOR,
            "unsupported operator '^'",
        );
        assert_failure(&["10", "%", "2"], EXIT_UNSUPPORTED_OPERATOR, "unsupported");
    }

    #[test]
    fn invalid_number_fails() {
        // AC-9, FR-3
        assert_failure(&["abc", "+", "3"], EXIT_INVALID_NUMBER, "invalid number");
        assert_failure(&["7", "+", "x"], EXIT_INVALID_NUMBER, "invalid number");
        assert_failure(&["7", "+", "7,3"], EXIT_INVALID_NUMBER, "invalid number");
        // EDGE-7
        assert_failure(&["NaN", "+", "1"], EXIT_INVALID_NUMBER, "invalid number");
        assert_failure(
            &["1", "*", "Infinity"],
            EXIT_INVALID_NUMBER,
            "invalid number",
        );
        assert_failure(&["", "+", "1"], EXIT_INVALID_NUMBER, "invalid number");
        assert_failure(&["   ", "+", "1"], EXIT_INVALID_NUMBER, "invalid number");
    }

    #[test]
    fn wrong_argument_count_fails_with_usage() {
        // AC-8, FR-6
        assert_failure(&[], EXIT_INVALID_ARG_COUNT, "expected exactly 3 arguments");
        assert_failure(
            &["7"],
            EXIT_INVALID_ARG_COUNT,
            "expected exactly 3 arguments",
        );
        assert_failure(&["7", "+"], EXIT_INVALID_ARG_COUNT, "expected exactly 3");
        // EDGE-11
        assert_failure(
            &["7", "+", "3", "extra"],
            EXIT_INVALID_ARG_COUNT,
            "expected exactly 3 arguments, got 4",
        );
    }

    #[test]
    fn misplaced_operator_is_error() {
        // EDGE-10
        assert_failure(&["7", "3", "+"], EXIT_UNSUPPORTED_OPERATOR, "unsupported");
    }

    #[test]
    fn surrounding_whitespace_is_trimmed() {
        // EDGE-8
        assert_success(&[" 7 ", "+", " 3 "], "10");
        assert_success(&["\t7\n", " / ", "2"], "3.5");
    }

    #[test]
    fn overflow_is_error() {
        // EDGE-6
        assert_failure(
            &["1e308", "*", "10"],
            EXIT_NON_FINITE_RESULT,
            "result is not a finite number",
        );
    }

    #[test]
    fn evaluate_is_pure_and_typed() {
        // Ядро вызывается без каких-либо потоков (FR-7)
        assert_eq!(evaluate(&["7", "+", "3"]).unwrap(), 10.0);
        assert_eq!(
            evaluate(&["7"]).unwrap_err(),
            CliError::InvalidArgumentCount(1)
        );
        assert_eq!(
            evaluate(&["10", "/", "0"]).unwrap_err().exit_code(),
            EXIT_DIVISION_BY_ZERO
        );
    }

    #[test]
    fn error_exit_codes_are_non_zero_and_distinct() {
        // INT-5
        let codes = [
            evaluate::<&str>(&[]).unwrap_err().exit_code(),
            evaluate(&["abc", "+", "1"]).unwrap_err().exit_code(),
            evaluate(&["1", "^", "2"]).unwrap_err().exit_code(),
            evaluate(&["1", "/", "0"]).unwrap_err().exit_code(),
            evaluate(&["1e308", "*", "10"]).unwrap_err().exit_code(),
        ];
        for code in codes {
            assert!(code > EXIT_OK, "код {code} должен быть ненулевым");
        }
        let mut sorted = codes.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), codes.len(), "коды должны быть различимы");
    }

    #[test]
    fn output_is_deterministic() {
        // NFR-1
        for _ in 0..50 {
            assert_success(&["7", "+", "3"], "10");
            assert_eq!(run_capture(&["abc", "+", "3"]).0, EXIT_INVALID_NUMBER);
        }
    }

    #[test]
    fn accepts_string_args_from_environment() {
        // Форма аргументов как из std::env::args()
        let argv: Vec<String> = vec!["7".to_owned(), "+".to_owned(), "3".to_owned()];
        assert_eq!(evaluate(&argv).unwrap(), 10.0);
    }
}
