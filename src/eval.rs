//! Вычисление AST.
//!
//! Все операции целочисленные (`i64`), паник нет: деление на ноль, остаток от деления на ноль,
//! отрицательный показатель и переполнение возвращают соответствующую [`CalcError`].
//!
//! Зафиксированная семантика (детали — в `README.md`):
//! * `/` — деление с усечением к нулю (`-7 / 2 == -3`);
//! * `%` — остаток по направлению к нулю: `r = a - b * trunc(a / b)`, знак совпадает со
//!   знаком делимого (`-7 % 2 == -1`, `7 % -2 == 1`);
//! * `^` — только неотрицательный целой показатель; конвенция `0 ^ 0 == 1`.

use crate::ast::{BinOp, Expr, UnaryOp};
use crate::error::CalcError;

/// Вычисляет дерево выражения.
pub fn eval(expr: &Expr) -> Result<i64, CalcError> {
    match expr {
        Expr::Number(value) => Ok(*value),
        Expr::Unary { op, operand } => {
            let value = eval(operand)?;
            match op {
                UnaryOp::Pos => Ok(value),
                UnaryOp::Neg => value.checked_neg().ok_or(CalcError::Overflow),
            }
        }
        Expr::Binary { left, op, right } => {
            let lhs = eval(left)?;
            let rhs = eval(right)?;
            apply(lhs, *op, rhs)
        }
    }
}

/// Применяет бинарный оператор к целым операндам — точка расширения для новых операторов.
pub fn apply(lhs: i64, op: BinOp, rhs: i64) -> Result<i64, CalcError> {
    match op {
        BinOp::Add => lhs.checked_add(rhs).ok_or(CalcError::Overflow),
        BinOp::Sub => lhs.checked_sub(rhs).ok_or(CalcError::Overflow),
        BinOp::Mul => lhs.checked_mul(rhs).ok_or(CalcError::Overflow),
        BinOp::Div => {
            if rhs == 0 {
                return Err(CalcError::DivisionByZero);
            }
            lhs.checked_div(rhs).ok_or(CalcError::Overflow)
        }
        BinOp::Rem => {
            // Ноль не имеет специальных обходных правил: ноль в делителе — та же ошибка,
            // что и для «/»; ноль в делимом даёт обычный результат 0.
            if rhs == 0 {
                return Err(CalcError::RemainderByZero);
            }
            lhs.checked_rem(rhs).ok_or(CalcError::Overflow)
        }
        BinOp::Pow => {
            if rhs < 0 {
                return Err(CalcError::NegativeExponent(rhs));
            }
            let exponent = u32::try_from(rhs).map_err(|_| CalcError::Overflow)?;
            lhs.checked_pow(exponent).ok_or(CalcError::Overflow)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    fn eval_str(input: &str) -> Result<i64, CalcError> {
        eval(&parse(input)?)
    }

    /// Контрактные примеры ТЗ для оператора `%`.
    #[test]
    fn remainder_valid_cases() {
        assert_eq!(eval_str("5 % 2"), Ok(1));
        assert_eq!(eval_str("0 % 7"), Ok(0));
        assert_eq!(eval_str("8 % 4"), Ok(0));
        assert_eq!(eval_str("7 % 3"), Ok(1));
    }

    /// Ноль в делимом не имеет специальных правил: `0 % n == 0` при `n != 0`.
    #[test]
    fn remainder_with_zero_dividend() {
        assert_eq!(eval_str("0 % 1"), Ok(0));
        assert_eq!(eval_str("0 % -1"), Ok(0));
        assert_eq!(eval_str("-0 % 1"), Ok(0));
    }

    /// Остаток усечён к нулю: знак совпадает со знаком делимого.
    #[test]
    fn remainder_semantics_for_negative_operands() {
        assert_eq!(eval_str("-7 % 2"), Ok(-1));
        assert_eq!(eval_str("7 % -2"), Ok(1));
        assert_eq!(eval_str("-7 % -2"), Ok(-1));
        assert_eq!(apply(-7, BinOp::Rem, 2), Ok(-7 - 2 * (-7 / 2)));
    }

    /// Делитель ноль — ошибка с ненулевым кодом возврата (включая `0 % 0`).
    #[test]
    fn remainder_by_zero_is_error() {
        for input in ["7 % 0", "5 % 0", "0 % 0", "-5 % 0", "1 % (3 - 3)"] {
            let error = eval_str(input).expect_err("ожидалась ошибка");
            assert_eq!(error, CalcError::RemainderByZero, "для {input}");
            assert_ne!(error.exit_code(), 0);
        }
    }

    /// Контрактные примеры ТЗ для оператора `^`.
    #[test]
    fn power_valid_cases() {
        assert_eq!(eval_str("2 ^ 3"), Ok(8));
        assert_eq!(eval_str("0 ^ 5"), Ok(0));
        assert_eq!(eval_str("5 ^ 0"), Ok(1));
        assert_eq!(eval_str("2 ^ 0"), Ok(1));
        assert_eq!(eval_str("2 ^ 1"), Ok(2));
        assert_eq!(eval_str("10 ^ 3"), Ok(1000));
    }

    /// Принятая конвенция: `0 ^ 0 == 1` (совпадает с `i64::pow` и требует подтверждения Оператором).
    #[test]
    fn zero_to_the_zero_is_one_by_convention() {
        assert_eq!(eval_str("0 ^ 0"), Ok(1));
    }

    #[test]
    fn power_with_negative_base() {
        assert_eq!(eval_str("(-2) ^ 2"), Ok(4));
        assert_eq!(eval_str("(-2) ^ 3"), Ok(-8));
        // Без скобок унарный минус применяется после возведения: -(2 ^ 2).
        assert_eq!(eval_str("-2 ^ 2"), Ok(-4));
    }

    /// Отрицательный показатель — ошибка с ненулевым кодом возврата.
    #[test]
    fn negative_exponent_is_error() {
        for (input, exponent) in [("5 ^ -1", -1), ("0 ^ -1", -1), ("2 ^ (0 - 3)", -3)] {
            let error = eval_str(input).expect_err("ожидалась ошибка");
            assert_eq!(error, CalcError::NegativeExponent(exponent), "для {input}");
            assert_ne!(error.exit_code(), 0);
        }
    }

    /// Переполнение `i64` не приводит к панике или «зацикливанию» — это ошибка.
    #[test]
    fn power_overflow_is_error() {
        assert_eq!(eval_str("2 ^ 1000"), Err(CalcError::Overflow));
        assert_eq!(eval_str("2 ^ 63"), Err(CalcError::Overflow));
        assert_eq!(eval_str("2 ^ 62"), Ok(4_611_686_018_427_387_904));
        assert_eq!(eval_str("10 ^ 18"), Ok(1_000_000_000_000_000_000));
        assert_eq!(eval_str("5 ^ 4294967296"), Err(CalcError::Overflow));
    }

    /// Приоритет и ассоциативность из ТЗ.
    #[test]
    fn precedence_and_associativity() {
        assert_eq!(eval_str("2 + 3 % 2"), Ok(3));
        assert_eq!(eval_str("2 * 3 % 4"), Ok(2));
        assert_eq!(eval_str("2 ^ 2 % 3"), Ok(1));
        assert_eq!(eval_str("2 % 3 ^ 2"), Ok(2));
        assert_eq!(eval_str("2 ^ 3 ^ 2"), Ok(512));
        assert_eq!(eval_str("1 + 2 * 3 ^ 2 % 5"), Ok(4));
    }

    #[test]
    fn new_operators_combine_with_existing_ones() {
        assert_eq!(eval_str("(5 % 3) ^ 3 + 1"), Ok(9));
        assert_eq!(eval_str("2 ^ (1 + 2)"), Ok(8));
        assert_eq!(eval_str("-(-4) % 3"), Ok(1));
    }

    /// Старые ошибки сохранены: пустая схема и невалидные числа ведут себя как раньше
    /// (ненулевой код возврата, тот же класс ошибки).
    #[test]
    fn existing_errors_are_preserved() {
        assert_eq!(eval_str(""), Err(CalcError::EmptyExpression));
        assert_eq!(eval_str(" \t "), Err(CalcError::EmptyExpression));
        assert_eq!(
            eval_str("1.5 ^ 2").unwrap_err(),
            CalcError::InvalidNumber("1.5".to_owned())
        );
        assert_eq!(
            eval_str("3.0 % 2").unwrap_err(),
            CalcError::InvalidNumber("3.0".to_owned())
        );
        assert_eq!(
            eval_str("a ^ b").unwrap_err(),
            CalcError::InvalidNumber("a".to_owned())
        );
        assert_eq!(eval_str("7 / 0"), Err(CalcError::DivisionByZero));
        assert_eq!(eval_str("i64"), Err(CalcError::InvalidNumber("i".to_owned())));
    }

    /// Зафиксированный в README диапазон: литерал вне `i64` — `InvalidNumber`,
    /// арифметическое переполнение — `Overflow` (включая отрицание `i64::MIN`).
    #[test]
    fn i64_range_contract() {
        assert!(matches!(
            eval_str("9223372036854775807"),
            Ok(i64::MAX)
        ));
        assert_eq!(
            eval_str("-9223372036854775808").unwrap_err(),
            CalcError::InvalidNumber("9223372036854775808".to_owned())
        );
        assert_eq!(eval_str("0 - 9223372036854775807"), Ok(i64::MIN + 1));
        assert_eq!(eval_str("-(0 - 9223372036854775807 - 1)"), Err(CalcError::Overflow));
        assert_eq!(eval_str("9223372036854775807 + 1"), Err(CalcError::Overflow));
    }

    /// Существующие операторы не изменились поведению.
    #[test]
    fn legacy_operators_unchanged() {
        assert_eq!(eval_str("2 + 3 * 4"), Ok(14));
        assert_eq!(eval_str("(2 + 3) * 4"), Ok(20));
        assert_eq!(eval_str("7 / 2"), Ok(3));
        assert_eq!(eval_str("-7 / 2"), Ok(-3));
        assert_eq!(eval_str("10 - 2 - 3"), Ok(5));
    }
}
