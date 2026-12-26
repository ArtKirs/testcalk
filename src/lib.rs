//! `calk` — минималистичный калькулятор целых чисел.
//!
//! Доменный/прикладной слой (контракт для CLI-обёртки):
//!
//! * [`tokenize`] — лексер: целые числа с необязательным `_` между цифрами (`1_000`),
//!   операторы `+ - * / % ^ **` (`**` — синоним `^`), скобки;
//! * [`parse`] — разбор в AST ([`Expr`], [`BinOp`], [`UnaryOp`]);
//! * [`eval`] / [`apply`] / [`pow`] — вычисление дерева, отдельного оператора и степени;
//! * [`evaluate`] — готовый сервис «строка → результат»;
//! * [`Command`] / [`dispatch`] — реестр CLI-команд: аргументы процесса → результат
//!   (базовый режим — выражение, команда [`POW_COMMAND`] — `pow a b`);
//! * [`CalcError`] — ошибки с контрактом кодов возврата ([`CalcError::exit_code`]).
//!
//! Синтаксис, приоритеты и таблица операторов зафиксированы в `README.md`.

pub mod ast;
pub mod command;
pub mod error;
pub mod eval;
pub mod parser;
pub mod token;

pub use ast::{BinOp, Expr, UnaryOp};
pub use command::{dispatch, parse_operand, Command, COMMANDS, POW_ARITY, POW_COMMAND};
pub use error::CalcError;
pub use eval::{apply, eval, pow};
pub use parser::parse;
pub use token::{tokenize, Token};

/// Код возврата CLI при неправильном вызове (нет аргумента / лишний аргумент / неверная
/// арность команды `pow`; совпадает с [`CalcError::Usage`]).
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

    /// Контракт ТЗ KAS-CCEC0412: функция `pow` и команда CLI `pow a b`.
    #[test]
    fn contract_examples_pow_command() {
        // Реестр знает команду; арифметика — тот же `pow`, что и у оператора `^`.
        assert_eq!(POW_COMMAND, "pow");
        assert_eq!(COMMANDS, &[POW_COMMAND][..]);
        assert_eq!(POW_ARITY, 2);

        assert_eq!(pow(2, 10), Ok(1024), "пример из ТЗ: pow 2 10 → 1024");
        assert_eq!(pow(3, 0), Ok(1));
        assert_eq!(pow(2, 1), Ok(2));
        assert_eq!(pow(-2, 3), Ok(-8));
        assert_eq!(pow(-2, 63), Ok(i64::MIN));
        assert_eq!(pow(10, 18), Ok(1_000_000_000_000_000_000));
        assert_eq!(pow(2, 63), Err(CalcError::Overflow), "пример из ТЗ");
        assert_eq!(pow(10, 19), Err(CalcError::Overflow));
        assert_eq!(pow(i64::MAX, 2), Err(CalcError::Overflow));

        // Граничный случай ТЗ: огромный показатель при основаниях `0`, `1`, `-1` даёт точное
        // значение (результат помещается в i64), а не ложное переполнение.
        assert_eq!(pow(0, 4294967296), Ok(0));
        assert_eq!(pow(1, i64::MAX), Ok(1));
        assert_eq!(pow(-1, i64::MAX), Ok(-1));
        assert_eq!(dispatch(["pow", "0", "4294967296"]), Ok(0));
        assert_eq!(dispatch(["pow", "-1", "9223372036854775807"]), Ok(-1));
        assert_eq!(dispatch(["pow", "2", "9223372036854775807"]), Err(CalcError::Overflow));

        // Команда: успешный разбор и вычисление, ошибка разбора, ошибка использования.
        assert_eq!(dispatch(["pow", "2", "10"]), Ok(1024));
        assert_eq!(dispatch(["pow 2 10"]), Ok(1024), "строка команды одним аргументом");
        assert_eq!(dispatch(["pow", "-2", "63"]), Ok(i64::MIN));
        assert_eq!(dispatch(["2 ^ 10"]), Ok(1024), "старый режим выражения");
        assert_eq!(dispatch(["pow", "2", "63"]), Err(CalcError::Overflow));
        assert!(matches!(
            dispatch(["pow", "1.5", "2"]),
            Err(CalcError::InvalidNumber(_))
        ));
        assert!(matches!(
            dispatch(["pow", "2", "9223372036854775808"]),
            Err(CalcError::InvalidNumber(_))
        ));
        for arguments in [
            &["pow"][..],
            &["pow", "2"][..],
            &["pow", "2", "10", "16"][..],
        ] {
            let error = dispatch(arguments.iter().copied()).expect_err("ожидалась ошибка арности");
            assert!(matches!(error, CalcError::Usage(_)), "получено {error:?}");
            assert_eq!(error.exit_code(), USAGE_EXIT_CODE, "для {arguments:?}");
        }

        // Любой ошибочный вызов команды даёт ненулевой код возврата.
        for arguments in [
            ["pow", "2", "63"],
            ["pow", "10", "19"],
            ["pow", "a", "2"],
            ["pow", "2", "1.5"],
            ["pow", "5", "-1"],
        ] {
            let error = dispatch(arguments).expect_err("ожидалась ошибка для {arguments:?}");
            assert_ne!(error.exit_code(), 0, "нулевой код возврата у {error}");
        }
    }

    /// Новая команда не меняет подтверждённую семантику `^` и `0 ^ 0 == 1`.
    #[test]
    fn pow_command_shares_operator_semantics() {
        assert_eq!(pow(0, 0), Ok(1));
        assert_eq!(dispatch(["pow", "0", "0"]), Ok(1));
        assert_eq!(dispatch(["pow", "0", "5"]), Ok(0));
        assert_eq!(dispatch(["pow", "5", "-1"]), Err(CalcError::NegativeExponent(-1)));
        assert_eq!(evaluate("5 ^ -1"), Err(CalcError::NegativeExponent(-1)));
        assert_eq!(evaluate("2 ^ 10"), pow(2, 10));
        assert_eq!(evaluate("5 % 2"), Ok(1), "старые команды не затронуты");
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
