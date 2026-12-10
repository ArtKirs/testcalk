//! `calk` — минималистичный калькулятор целых чисел.
//!
//! Доменный/прикладной слой (контракт для CLI-обёртки):
//!
//! * [`tokenize`] — лексер: числа, операторы `+ - * / % ^`, скобки;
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

    /// Контракт ТЗ: ошибочные выражения дают ненулевой код возврата.
    #[test]
    fn contract_errors_have_non_zero_exit_codes() {
        for input in ["7 % 0", "5 ^ -1", "0 ^ -1", "", "1.5 ^ 2", "0 %"] {
            let error = evaluate(input).expect_err("ожидалась ошибка для {input:?}");
            assert_ne!(error.exit_code(), 0, "нулевой код возврата у {error}");
        }
    }
}
