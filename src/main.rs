//! Presentation-слой `calk` — тонкая CLI-обёртка поверх API библиотеки.
//!
//! Экраны по дизайн-плану ТЗ («Экран: CLI / отсутствие UI») — отдельного GUI нет,
//! элементы терминального экрана отображаются один в один:
//!
//! | Элемент дизайн-плана            | Реализация в этом модуле                                  |
//! | ------------------------------- | --------------------------------------------------------- |
//! | Терминал ввода выражения        | ровно один аргумент процесса: `calk "<выражение>"`        |
//! | Терминал ввода команды `pow`    | `calk pow <a> <b>` (или одной строкой: `calk "pow 2 10"`)  |
//! | Стандартный вывод результата    | целое число в `stdout`, код возврата `0`                  |
//! | Стандартный вывод ошибок        | сообщение с префиксом `calk: ` в `stderr`                 |
//! | Индикатор ненулевого кода       | [`CalcError::exit_code`] (аргументы — [`USAGE_EXIT_CODE`]) |
//! | Неразборимые байты argv         | `args_os` → U+FFFD → штатная ошибка класса, без паники    |
//!
//! Бизнес-логика здесь отсутствует: выбор команды, лексика, разбор, вычисление и классы ошибок —
//! только через публичный API [`calk::dispatch`] (реестр — [`calk::Command`]). Способ вызова,
//! тексты и коды возврата не меняются (контракт зафиксирован тестами `tests/operators.rs` и
//! `mod tests` ниже).

use std::process::ExitCode;

use calk::{dispatch, CalcError, USAGE_EXIT_CODE};

fn main() -> ExitCode {
    // `args_os` + `to_string_lossy` — страховка presentation-слоя: ядро `dispatch` принимает
    // строки, а `std::env::args()` паникует на не-UTF-8 аргументы argv (допустимы в Linux).
    // Битые байты становятся U+FFFD и штатно завершаются ошибкой разбора/использования
    // (ненулевой код класса) вместо паники с кодом 101 (контракт README «Ошибки и коды»).
    run(
        std::env::args_os()
            .skip(1)
            .map(|argument| argument.to_string_lossy().into_owned()),
    )
}

/// Сценарии CLI-экрана: аргументы → команда → результат в stdout или ошибка в stderr.
fn run(arguments: impl Iterator<Item = String>) -> ExitCode {
    match dispatch(arguments) {
        Ok(value) => {
            println!("{value}");
            ExitCode::SUCCESS
        }
        Err(error) => error_exit(&error),
    }
}

/// Ошибочное состояние экрана: текст в `stderr` + код возврата класса ошибки.
fn error_exit(error: &CalcError) -> ExitCode {
    eprintln!("calk: {error}");
    // Подсказка использования печатается с тем же кодом, что и раньше ([`USAGE_EXIT_CODE`]):
    // её формирует слой команд (`src/command.rs`), экран только отображает текст в `stderr`.
    let code = match error {
        CalcError::Usage(_) => USAGE_EXIT_CODE,
        other => other.exit_code(),
    };
    // `.max(1)` — страховка, что ошибка никогда не вернёт «успешный» код возврата.
    ExitCode::from(code.max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Аргументы-строки для вызова [`run`] так же, как их передаёт процессу ОС.
    fn args<'a>(items: &'a [&'a str]) -> impl Iterator<Item = String> + 'a {
        items.iter().map(|value| (*value).to_owned())
    }

    /// Успешные выражения дают код 0; это же проверяется на реальном бинаре в tests/.
    #[test]
    fn valid_expressions_exit_zero() {
        for input in ["5 % 2", "2 ^ 3", "0 % 7", "1 + 2 * 3 ^ 2 % 5"] {
            assert_eq!(run(args(&[input])), ExitCode::SUCCESS, "для {input:?}");
        }
    }

    /// Вызов без аргумента и с лишним аргументом — код использования (ненулевой).
    #[test]
    fn usage_errors_exit_with_usage_code() {
        let usage = ExitCode::from(USAGE_EXIT_CODE);
        assert_ne!(usage, ExitCode::SUCCESS);
        assert_eq!(run(args(&[])), usage);
        assert_eq!(run(args(&["1 + 1", "лишняя"])), usage);
    }

    /// Код возврата экрана равен [`CalcError::exit_code`] класса ошибки — индикатор из
    /// дизайн-плана различает причины без парсинга текста.
    #[test]
    fn error_classes_map_to_their_distinct_codes() {
        let cases: &[(&str, CalcError)] = &[
            ("", CalcError::EmptyExpression),
            ("1.5 ^ 2", CalcError::InvalidNumber("1.5".to_owned())),
            ("1 %", CalcError::Syntax(String::new())),
            ("6 / 0", CalcError::DivisionByZero),
            ("7 % 0", CalcError::RemainderByZero),
            ("5 ^ -1", CalcError::NegativeExponent(-1)),
            ("2 ^ 1000", CalcError::Overflow),
        ];
        for (input, error) in cases {
            assert_eq!(
                run(args(&[input])),
                ExitCode::from(error.exit_code()),
                "для {input:?}"
            );
        }
    }

    /// Команда `pow` доступна в экране: корректные вызовы дают код `0` (число — в `stdout`).
    /// Набор повторяет задокулированные состояния README, включая операнд `i64::MIN`,
    /// ведущий `+` и конвенцию `pow 0 0 == 1`.
    #[test]
    fn pow_command_exits_zero() {
        for arguments in [
            &["pow", "2", "10"][..],
            &["pow", "-2", "3"][..],
            &["pow", "0", "0"][..],
            &["pow", "1_000", "2"][..],
            &["pow", "-9223372036854775808", "1"][..],
            &["pow", "+3", "2"][..],
            &["pow 2 10"][..],
        ] {
            assert_eq!(run(args(arguments)), ExitCode::SUCCESS, "для {arguments:?}");
        }
    }

    /// Экран различает задокументированное отличие режимов: операнд команды `i64::MIN` — успех,
    /// та же запись в режиме выражения — ошибка разбора (код класса `InvalidNumber`).
    #[test]
    fn pow_operand_range_contrasts_with_expression_mode() {
        assert_eq!(
            run(args(&["pow", "-9223372036854775808", "1"])),
            ExitCode::SUCCESS
        );
        assert_eq!(
            run(args(&["-9223372036854775808 ^ 1"])),
            ExitCode::from(CalcError::InvalidNumber("9223372036854775808".to_owned()).exit_code())
        );
    }

    /// Экран для `pow` различает классы ошибок кодом: переполнение, показатель, разбор, арность.
    #[test]
    fn pow_command_error_codes_match_error_classes() {
        let cases: &[(&[&str], CalcError)] = &[
            (&["pow", "2", "63"], CalcError::Overflow),
            (&["pow", "10", "19"], CalcError::Overflow),
            (&["pow", "5", "-1"], CalcError::NegativeExponent(-1)),
            (&["pow", "x", "2"], CalcError::InvalidNumber("x".to_owned())),
            (&["pow", "2", "1.5"], CalcError::InvalidNumber("1.5".to_owned())),
        ];
        for (arguments, error) in cases {
            assert_eq!(
                run(args(arguments)),
                ExitCode::from(error.exit_code()),
                "для {arguments:?}"
            );
        }
    }

    /// `pow` с неверным числом операндов — ошибка использования (тот же код, что у вызова без
    /// аргумента), а не паника и не «успешный» ноль.
    #[test]
    fn pow_command_arity_errors_use_usage_exit_code() {
        let usage = ExitCode::from(USAGE_EXIT_CODE);
        for arguments in [&["pow"][..], &["pow", "2"][..], &["pow", "2", "3", "4"][..]] {
            assert_eq!(run(args(arguments)), usage, "для {arguments:?}");
        }
    }

    /// Регистрация команды не меняет старый контракт выражений: код и `stdout` прежние.
    #[test]
    fn expression_contract_is_unchanged_by_pow() {
        assert_eq!(run(args(&["2 ** 10"])), ExitCode::SUCCESS);
        assert_eq!(run(args(&["7 % 0"])), ExitCode::from(6));
        assert_eq!(run(args(&["pow 2 10 extra"])), ExitCode::from(USAGE_EXIT_CODE));
    }

    /// Устойчивость экрана к «битому» argv: неразборимые байты доходят до `run` как U+FFFD
    /// (страховка в `main`) и завершаются штатным кодом класса разбора, а не паникой (101).
    #[test]
    fn undecodable_arguments_map_to_parse_error_code() {
        let invalid = ExitCode::from(CalcError::InvalidNumber(String::new()).exit_code());
        assert_eq!(run(args(&["pow", "\u{FFFD}", "2"])), invalid, "режим команды");
        assert_eq!(run(args(&["\u{FFFD}"])), invalid, "режим выражения");
    }
}
