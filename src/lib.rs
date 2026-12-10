//! `calk` — минималистичный калькулятор целых чисел.
//!
//! Доменный/прикладной слой (контракт для CLI-обёртки):
//!
//! * [`tokenize`] — лексер: целые числа с необязательным `_` между цифрами (`1_000`),
//!   операторы `+ - * / % ^ **` (`**` — синоним `^`), скобки;
//! * [`parse`] — разбор в AST ([`Expr`], [`BinOp`], [`UnaryOp`]);
//! * [`eval`] / [`apply`] — вычисление дерева и отдельного оператора;
//! * [`evaluate`] — готовый сервис «строка → результат»;
//! * [`CalcError`] — ошибки с контрактом кодов возврата ([`CalcError::exit_code`]).
//!
//! Синтаксис, приоритеты и таблица операторов зафиксированы в `README.md`.

pub mod ast;
pub mod error;
pub mod eval;
pub mod parser;
pub mod token;

pub use ast::{BinOp, Expr, UnaryOp};
pub use error::CalcError;
pub use eval::{apply, eval};
pub use parser::parse;
pub use token::{tokenize, Token};

/// Код возврата CLI при неправильном вызове (нет аргумента / лишний аргумент).
pub const USAGE_EXIT_CODE: u8 = 1;

/// Заглушка раннего скелета — оставлена для обратной совместимости публичного API.
pub fn placeholder() -> &'static str {
    "calk skeleton"
}

/// Разбирает и вычисляет выражение.
///
/// Ошибки возвращаются как [`CalcError`]; каждая из них имеет ненулевой [`CalcError::exit_code`].
///
/// ```
/// assert_eq!(calk::evaluate("5 % 2"), Ok(1));
/// assert_eq!(calk::evaluate("2 ^ 3"), Ok(8));
/// assert_eq!(calk::evaluate("1_000"), Ok(1000));
/// assert_eq!(calk::evaluate("2**10"), Ok(1024));
/// assert_ne!(calk::evaluate("7 % 0").unwrap_err().exit_code(), 0);
/// ```
pub fn evaluate(input: &str) -> Result<i64, CalcError> {
    eval(&parse(input)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_contract_is_preserved() {
        assert_eq!(placeholder(), "calk skeleton");
    }

    /// Контракт ТЗ: валидные выражения с новыми операторами.
    #[test]
    fn contract_examples() {
        assert_eq!(evaluate("5 % 2"), Ok(1));
        assert_eq!(evaluate("0 % 7"), Ok(0));
        assert_eq!(evaluate("2 ^ 3"), Ok(8));
        assert_eq!(evaluate("0 ^ 5"), Ok(0));
        assert_eq!(evaluate("5 ^ 0"), Ok(1));
    }

    /// Контракт ТЗ KAS-6356967E: литералы с подчёркиванием и оператор `**`.
    #[test]
    fn contract_examples_underscore_and_double_star() {
        // AC-01, AC-02.
        assert_eq!(evaluate("1_000"), Ok(1000));
        assert_eq!(evaluate("100_000"), Ok(100000));
        assert_eq!(evaluate("12_345_678"), Ok(12345678));
        // AC-03, AC-04.
        assert_eq!(evaluate("2**10"), Ok(1024));
        assert_eq!(evaluate("3**2"), Ok(9));
        // F-07: приоритет и правоассоциативность `**`.
        assert_eq!(evaluate("2 + 3**2"), Ok(11));
        assert_eq!(evaluate("2 * 3**2"), Ok(18));
        assert_eq!(evaluate("2**3**2"), Ok(512));
        // AC-05: старые выражения без изменений.
        assert_eq!(evaluate("1000"), Ok(1000));
        assert_eq!(evaluate("2 * 5"), Ok(10));
        assert_eq!(evaluate("10 - 3"), Ok(7));
        assert_eq!(evaluate("100 / 2"), Ok(50));
    }

    /// Контракт ТЗ: ошибочные выражения дают ненулевой код возврата.
    #[test]
    fn contract_errors_have_non_zero_exit_codes() {
        for input in [
            "7 % 0", "5 ^ -1", "0 ^ -1", "", "1.5 ^ 2", "0 %",
            "_1", "1_", "1__000", "2**", "**2",
        ] {
            let error = evaluate(input).expect_err("ожидалась ошибка для {input:?}");
            assert_ne!(error.exit_code(), 0, "нулевой код возврата у {error}");
        }
    }
}
