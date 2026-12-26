//! Ошибки калькулятора и контракт кодов возврата.
//!
//! Конвенция (зафиксирована в `README.md`): любая ошибка даёт **ненулевой** код возврата,
//! код зависит от класса ошибки — это позволяет скриптам различать причины без парсинга текста.

use std::error::Error;
use std::fmt;

/// Все ошибки, которые может вернуть `calk`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CalcError {
    /// Пустое (или состоящее только из пробелов) выражение.
    EmptyExpression,
    /// Лексема не является корректным целым числом: `1.5`, `3.0`, `a`, `12x`, число вне `i64`,
    /// неверное подчёркивание в литерале (`_1`, `1_`, `1__000`).
    InvalidNumber(String),
    /// Синтаксическая ошибка: неверный порядок лексем, незавершённое выражение, скобки.
    Syntax(String),
    /// Оператор `/` с нулевым делителем.
    DivisionByZero,
    /// Оператор `%` с нулевым делителем.
    RemainderByZero,
    /// Оператор `^` с отрицательным показателем степени.
    NegativeExponent(i64),
    /// Результат (или показатель степени) вне диапазона `i64`.
    Overflow,
    /// Неверное количество (или форма) аргументов CLI-команды — ошибка использования.
    ///
    /// Готовая подсказка хранится в поле; сообщение печатается с префиксом `usage:`, а код
    /// возврата совпадает с [`USAGE_EXIT_CODE`](crate::USAGE_EXIT_CODE) — вызов без аргумента и
    /// лишний аргумент относятся к тому же классу.
    Usage(String),
}

impl CalcError {
    /// Код возврата процесса для этой ошибки. Всегда ненулевой (см. контракт CLI в `README.md`).
    pub fn exit_code(&self) -> u8 {
        match self {
            CalcError::EmptyExpression => 2,
            CalcError::InvalidNumber(_) => 3,
            CalcError::Syntax(_) => 4,
            CalcError::DivisionByZero => 5,
            CalcError::RemainderByZero => 6,
            CalcError::NegativeExponent(_) => 7,
            CalcError::Overflow => 8,
            // Тот же код, что у CLI-ошибки вызова (контракт README: код 1).
            CalcError::Usage(_) => crate::USAGE_EXIT_CODE,
        }
    }
}

impl fmt::Display for CalcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CalcError::EmptyExpression => write!(f, "пустое выражение"),
            CalcError::InvalidNumber(text) => write!(f, "невалидное число: «{text}»"),
            CalcError::Syntax(message) => write!(f, "синтаксическая ошибка: {message}"),
            CalcError::DivisionByZero => write!(f, "деление на ноль"),
            CalcError::RemainderByZero => write!(f, "остаток от деления на ноль"),
            CalcError::NegativeExponent(exponent) => {
                write!(f, "отрицательный показатель степени: {exponent}")
            }
            CalcError::Overflow => write!(f, "результат вне диапазона i64"),
            // Текст начинается с `usage:` — контракт CLI (подсказка в stderr) это ожидает.
            CalcError::Usage(hint) => write!(f, "usage: {hint}"),
        }
    }
}

impl Error for CalcError {}

#[cfg(test)]
mod tests {
    use super::*;

    /// Все варианты ошибок должны иметь ненулевой код возврата (контракт CLI).
    #[test]
    fn every_error_has_non_zero_exit_code() {
        let errors = [
            CalcError::EmptyExpression,
            CalcError::InvalidNumber("1.5".to_owned()),
            CalcError::Syntax("проверка".to_owned()),
            CalcError::DivisionByZero,
            CalcError::RemainderByZero,
            CalcError::NegativeExponent(-1),
            CalcError::Overflow,
            CalcError::Usage("calk pow <a> <b>".to_owned()),
        ];
        for error in errors {
            assert_ne!(error.exit_code(), 0, "нулевой код возврата у {error}");
        }
    }

    /// Коды разных классов ошибок не пересекаются.
    #[test]
    fn exit_codes_are_distinct() {
        let codes = [
            CalcError::EmptyExpression,
            CalcError::InvalidNumber("a".to_owned()),
            CalcError::Syntax("x".to_owned()),
            CalcError::DivisionByZero,
            CalcError::RemainderByZero,
            CalcError::NegativeExponent(-2),
            CalcError::Overflow,
            CalcError::Usage("calk pow <a> <b>".to_owned()),
        ]
        .iter()
        .map(CalcError::exit_code)
        .collect::<Vec<_>>();
        let mut sorted = codes.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(codes.len(), sorted.len(), "коды возврата не уникальны: {codes:?}");
    }

    /// Сообщение об ошибке `% 0` отличается от сообщения `/ 0` — иначе их не различить в логах.
    #[test]
    fn remainder_and_division_messages_differ() {
        assert_eq!(CalcError::DivisionByZero.to_string(), "деление на ноль");
        assert_eq!(
            CalcError::RemainderByZero.to_string(),
            "остаток от деления на ноль"
        );
    }

    /// Класс `Usage` — ошибка использования CLI: код [`USAGE_EXIT_CODE`] и текст с `usage:`.
    #[test]
    fn usage_error_follows_cli_usage_contract() {
        let error = CalcError::Usage("calk pow <a> <b>".to_owned());
        assert_eq!(error.exit_code(), crate::USAGE_EXIT_CODE);
        assert_ne!(error.exit_code(), 0);
        assert_eq!(error.to_string(), "usage: calk pow <a> <b>");

        // текст не смешивается с сообщениями других классов
        assert_ne!(error.to_string(), CalcError::Overflow.to_string());
        assert_ne!(error.to_string(), CalcError::Syntax(String::new()).to_string());
    }
}
