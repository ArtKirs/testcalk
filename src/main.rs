//! Presentation-слой `calk` — тонкая CLI-обёртка поверх API библиотеки.
//!
//! Экраны по дизайн-плану ТЗ («Экран: CLI / отсутствие UI») — отдельного GUI нет,
//! элементы терминального экрана отображаются один в один:
//!
//! | Элемент дизайн-плана            | Реализация в этом модуле                                  |
//! | ------------------------------- | --------------------------------------------------------- |
//! | Терминал ввода выражения        | ровно один аргумент процесса: `calk "<выражение>"`        |
//! | Стандартный вывод результата    | целое число в `stdout`, код возврата `0`                  |
//! | Стандартный вывод ошибок        | сообщение с префиксом `calk: ` в `stderr`                 |
//! | Индикатор ненулевого кода       | [`CalcError::exit_code`] либо [`USAGE_EXIT_CODE`]         |
//!
//! Бизнес-логика здесь отсутствует: лексика, разбор, вычисление и классы ошибок — только
//! через публичный API [`calk::evaluate`]. Способ вызова, тексты и коды возврата не меняются
//! (контракт зафиксирован тестами `tests/operators.rs` и `mod tests` ниже).

use std::process::ExitCode;

use calk::{evaluate, CalcError, USAGE_EXIT_CODE};

fn main() -> ExitCode {
    run(std::env::args().skip(1))
}

/// Единственный сценарий CLI-экрана: аргументы → результат в stdout или ошибка в stderr.
fn run(mut arguments: impl Iterator<Item = String>) -> ExitCode {
    let Some(input) = arguments.next() else {
        return usage_error(None);
    };

    // Лишний аргумент — ошибка вызова; выражение принимается строго одно.
    if let Some(extra) = arguments.next() {
        return usage_error(Some(extra));
    }

    match evaluate(&input) {
        Ok(value) => {
            println!("{value}");
            ExitCode::SUCCESS
        }
        Err(error) => error_exit(&error),
    }
}

/// Сообщение использования в `stderr`; всегда с ненулевым [`USAGE_EXIT_CODE`].
fn usage_error(extra: Option<String>) -> ExitCode {
    match extra {
        Some(extra) => eprintln!("calk: usage: calk \"<выражение>\" (лишний аргумент: {extra})"),
        None => eprintln!("calk: usage: calk \"<выражение>\""),
    }
    ExitCode::from(USAGE_EXIT_CODE)
}

/// Ошибочное состояние экрана: текст в `stderr` + код возврата класса ошибки.
fn error_exit(error: &CalcError) -> ExitCode {
    eprintln!("calk: {error}");
    // `.max(1)` — страховка, что ошибка никогда не вернёт «успешный» код возврата.
    ExitCode::from(error.exit_code().max(1))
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
}
