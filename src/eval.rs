//! Вычисление AST.
//!
//! Все операции целочисленные (`i64`), паник нет: деление на ноль, остаток от деления на ноль,
//! отрицательный показатель и переполнение возвращают соответствующую [`CalcError`].
//!
//! Зафиксированная семантика (детали — в `README.md`):
//! * `/` — деление с усечением к нулю (`-7 / 2 == -3`);
//! * `%` — остаток по направлению к нулю: `r = a - b * trunc(a / b)`, знак совпадает со
//!   знаком делимого (`-7 % 2 == -1`, `7 % -2 == 1`);
//! * `^` и синонимичная запись `**` — только неотрицательный целый показатель;
//!   конвенция `0 ^ 0 == 1` (`0 ** 0 == 1`);
//! * [`pow`] — та же арифметика степени отдельной функцией: на ней держится и оператор,
//!   и CLI-команда `pow a b` (`src/command.rs`), поэтому семантика у них одна;
//! * числовые литералы с подчёркиванием (`1_000`) нормализуются лексером в обычное целое
//!   до вычисления, семантика операций не зависит от записи.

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
        BinOp::Pow => pow(lhs, rhs),
    }
}

/// Возводит целое `base` в целую степень `exponent` — арифметика команды `pow a b`.
///
/// Семантика совпадает с оператором `^`/`**` (детали — в `README.md`) и реализована на
/// безопасной арифметике `i64` (`i64::checked_pow` — бинарное возведение в степень с
/// промежуточными `checked_mul`, без `.abs()` и без паник):
///
/// * `exponent < 0` → [`CalcError::NegativeExponent`] (подтверждённая конвенция `^`);
/// * `exponent > u32::MAX` → [`CalcError::Overflow`] — ограничение диапазона показателя
///   унаследовано оператором `^` (он был в коде до CLI-команды) и действует также для
///   оснований `0`, `1`, `-1`, хотя их степень математически помещается в `i64`; снятие
///   ограничения — на подтверждении Оператора (`README.md`, «Открытые вопросы», п. 10);
/// * результат вне `i64` → [`CalcError::Overflow`], никогда — усечение или обёртка;
/// * конвенция `pow(0, 0) == 1`, `pow(a, 0) == 1`, `pow(a, 1) == a`;
/// * `pow(-2, 63) == i64::MIN` — минимальное значение терялось бы при взятии модуля.
///
/// ```
/// assert_eq!(calk::pow(2, 10), Ok(1024));
/// assert_eq!(calk::pow(-2, 63), Ok(i64::MIN));
/// assert_eq!(calk::pow(2, 63), Err(calk::CalcError::Overflow));
/// assert_eq!(calk::pow(5, -1), Err(calk::CalcError::NegativeExponent(-1)));
/// ```
pub fn pow(base: i64, exponent: i64) -> Result<i64, CalcError> {
    if exponent < 0 {
        return Err(CalcError::NegativeExponent(exponent));
    }
    let exponent = u32::try_from(exponent).map_err(|_| CalcError::Overflow)?;
    base.checked_pow(exponent).ok_or(CalcError::Overflow)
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

    /// F-01/AC-01/AC-02: целые литералы с подчёркиванием вычисляются как обычные числа.
    #[test]
    fn underscore_literals_evaluate() {
        assert_eq!(eval_str("1_000"), Ok(1000));
        assert_eq!(eval_str("100_000"), Ok(100000));
        assert_eq!(eval_str("12_345_678"), Ok(12345678));
        assert_eq!(eval_str("1_000 + 1"), Ok(1001));
        assert_eq!(eval_str("1_0 * 1_0"), Ok(100));
        assert_eq!(eval_str("2_0 - 3"), Ok(17));
        assert_eq!(eval_str("1__000 % 2").unwrap_err(), CalcError::InvalidNumber("1__000".to_owned()));
    }

    /// F-02/AC-03/AC-04: `**` возводит левый операнд в правый.
    #[test]
    fn double_star_power_cases() {
        assert_eq!(eval_str("2**10"), Ok(1024));
        assert_eq!(eval_str("3**2"), Ok(9));
        assert_eq!(eval_str("2 ** 3"), Ok(8));
        assert_eq!(eval_str("5**0"), Ok(1));
        assert_eq!(eval_str("0**5"), Ok(0));
        assert_eq!(eval_str("0**0"), Ok(1));
        assert_eq!(eval_str("10**3"), Ok(1000));
    }

    /// F-07: приоритет и ассоциативность `**` совпадают с `^`.
    #[test]
    fn double_star_precedence_values() {
        assert_eq!(eval_str("2 + 3**2"), Ok(11));
        assert_eq!(eval_str("2 * 3**2"), Ok(18));
        assert_eq!(eval_str("2**3**2"), Ok(512));
        assert_eq!(eval_str("2**2 % 3"), Ok(1));
        assert_eq!(eval_str("1 + 2 * 3**2 % 5"), Ok(4));
        assert_eq!(eval_str("(1_0 ** 2) - 25"), Ok(75));
    }

    /// F-08 (незакрытое требование): поведение `**` с отрицательными операндами
    /// зеркально `^` (унарный минус слабее, отрицательный показатель — ошибка).
    #[test]
    fn double_star_negative_operands_match_power() {
        assert_eq!(eval_str("(-2)**2"), Ok(4));
        assert_eq!(eval_str("(-2)**3"), Ok(-8));
        assert_eq!(eval_str("-2**2"), Ok(-4));
        assert_eq!(eval_str("2**-1").unwrap_err(), CalcError::NegativeExponent(-1));
        assert_eq!(eval_str("2**63").unwrap_err(), CalcError::Overflow);
        assert_eq!(eval_str("2**1000").unwrap_err(), CalcError::Overflow);
    }

    /// Спорные (AC-11) дробные операнды `**` остаются ошибкой невалидного числа.
    #[test]
    fn double_star_rejects_real_operands_as_invalid_number() {
        assert!(matches!(eval_str("2**0.5"), Err(CalcError::InvalidNumber(_))));
        assert!(matches!(eval_str("0.5**2"), Err(CalcError::InvalidNumber(_))));
    }

    /// Ошибки синтаксиса для незавершённых `**` и невалидных подчёркиваний.
    #[test]
    fn new_syntax_errors_are_reported() {
        for input in ["2**", "**2", "_1", "1_", "1__000"] {
            let error = eval_str(input).expect_err("ожидалась ошибка для {input:?}");
            assert_ne!(error.exit_code(), 0, "для {input:?}");
        }
        assert!(matches!(eval_str("2**"), Err(CalcError::Syntax(_))));
        assert!(matches!(eval_str("**2"), Err(CalcError::Syntax(_))));
        assert!(matches!(eval_str("_1"), Err(CalcError::InvalidNumber(_))));
        assert!(matches!(eval_str("1_"), Err(CalcError::InvalidNumber(_))));
        assert!(matches!(eval_str("1__000"), Err(CalcError::InvalidNumber(_))));
    }

    /// F-03/AC-05: старые выражения сохраняют результаты.
    #[test]
    fn legacy_expressions_unchanged_by_underscore_and_double_star() {
        assert_eq!(eval_str("1000"), Ok(1000));
        assert_eq!(eval_str("2 * 5"), Ok(10));
        assert_eq!(eval_str("10 - 3"), Ok(7));
        assert_eq!(eval_str("100 / 2"), Ok(50));
        assert_eq!(eval_str("2 ^ 10"), Ok(1024));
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

    /// Контрактные примеры ТЗ для [`pow`] (команда CLI `pow a b`).
    #[test]
    fn pow_matches_documented_examples() {
        assert_eq!(pow(2, 10), Ok(1024), "пример из ТЗ: pow 2 10 → 1024");
        assert_eq!(pow(3, 0), Ok(1));
        assert_eq!(pow(2, 1), Ok(2));
        assert_eq!(pow(-2, 3), Ok(-8));
        assert_eq!(pow(10, 3), Ok(1000));
    }

    /// Тождества: нулевой и единичный показатель, нулевое и единичное основание, знак.
    #[test]
    fn pow_identities_and_special_bases() {
        assert_eq!(pow(0, 0), Ok(1), "конвенция 0^0 == 1 (как у `^`)");
        assert_eq!(pow(7, 0), Ok(1));
        assert_eq!(pow(-7, 0), Ok(1));
        assert_eq!(pow(0, 5), Ok(0));
        assert_eq!(pow(1, 12345), Ok(1));
        assert_eq!(pow(-1, 12345), Ok(-1), "odd exponent");
        assert_eq!(pow(-1, 12346), Ok(1), "even exponent");
        for base in [i64::MIN, -3, 0, 1, 42, i64::MAX] {
            assert_eq!(pow(base, 1), Ok(base), "a^1 == a для {base}");
        }
    }

    /// Границы `i64`: `(-2)^63 == i64::MIN` достижимо, остальные предельные случаи — Overflow.
    #[test]
    fn pow_i64_boundaries() {
        assert_eq!(pow(-2, 63), Ok(i64::MIN), "минимум i64 без потери значения");
        assert_eq!(pow(-2, 64), Err(CalcError::Overflow));
        assert_eq!(pow(2, 62), Ok(4_611_686_018_427_387_904));
        assert_eq!(pow(2, 63), Err(CalcError::Overflow), "пример из ТЗ");
        assert_eq!(pow(10, 18), Ok(1_000_000_000_000_000_000));
        assert_eq!(pow(10, 19), Err(CalcError::Overflow));
        assert_eq!(pow(i64::MAX, 1), Ok(i64::MAX));
        assert_eq!(pow(i64::MAX, 2), Err(CalcError::Overflow));
        assert_eq!(pow(i64::MIN, 1), Ok(i64::MIN));
        assert_eq!(pow(i64::MIN, 2), Err(CalcError::Overflow));
        assert_eq!(pow(i64::MIN, 3), Err(CalcError::Overflow));
    }

    /// Отрицательный показатель — ошибка `NegativeExponent` с ненулевым кодом возврата.
    #[test]
    fn pow_negative_exponent_is_error() {
        for exponent in [-1i64, -3, -64, i64::MIN] {
            let error = pow(2, exponent).expect_err("ожидалась ошибка показателя");
            assert_eq!(error, CalcError::NegativeExponent(exponent), "для b = {exponent}");
            assert_ne!(error.exit_code(), 0, "для b = {exponent}");
        }
    }

    /// Диапазон показателя ограничен `u32::MAX` — та же конвенция, что у `^`/`**` (README).
    /// Для оснований `0`, `1`, `-1` степень математически представима и при большем показателе,
    /// но лимит унаследован оператором `^` (он в коде раньше CLI-команды): команда не меняет
    /// поведение существующего оператора, а расхождение закреплено тестом и открытым вопросом
    /// Оператора (README, п. 10).
    #[test]
    fn pow_exponent_is_capped_like_the_operator() {
        assert_eq!(pow(0, i64::from(u32::MAX)), Ok(0));
        assert_eq!(pow(1, i64::from(u32::MAX)), Ok(1));
        assert_eq!(pow(-1, i64::from(u32::MAX)), Ok(-1));
        assert_eq!(pow(2, i64::from(u32::MAX)), Err(CalcError::Overflow));
        assert_eq!(pow(5, 4294967296), Err(CalcError::Overflow));

        // показатель вне `u32` — тот же `Overflow`, и у команды, и у оператора
        for base in [0i64, 1, -1, 2, -2, i64::MAX, i64::MIN] {
            assert_eq!(
                pow(base, i64::MAX),
                Err(CalcError::Overflow),
                "для pow({base}, i64::MAX)"
            );
            assert_eq!(
                pow(base, i64::MAX),
                apply(base, BinOp::Pow, i64::MAX),
                "оператор и команда совпадают для показателя i64::MAX"
            );
        }
    }

    /// Переполнение не паникует и не усечёт значение — возвращается ошибка.
    #[test]
    fn pow_overflow_never_panics() {
        for (base, exponent) in [
            (2i64, 63i64),
            (2, 1000),
            (-2, 64),
            (10, 19),
            (i64::MAX, 2),
            (i64::MIN, 3),
            (2, i64::MAX),
            (-3, 4294967295),
        ] {
            let outcome = std::panic::catch_unwind(|| pow(base, exponent))
                .unwrap_or_else(|_| panic!("паника для pow({base}, {exponent})"));
            assert_eq!(outcome, Err(CalcError::Overflow), "для pow({base}, {exponent})");
        }
    }

    /// Ядро одно: [`pow`] и оператор `^`/`**` дают идентичный результат.
    #[test]
    fn power_operator_delegates_to_pow() {
        for base in [-60i64, -12, -2, -1, 0, 1, 2, 7, 60, i64::MAX, i64::MIN] {
            for exponent in [-5i64, -1, 0, 1, 2, 3, 7, 31, 62, 63, 64, 4294967295, 4294967296] {
                assert_eq!(
                    pow(base, exponent),
                    apply(base, BinOp::Pow, exponent),
                    "для pow({base}, {exponent}) и «{base} ^ {exponent}»"
                );
            }
        }

        // Тот же результат через полный путь «строка → AST → вычисление».
        // Литерал `i64::MIN` в выражениях не записывается (см. README), поэтому набор уже.
        for base in [-60i64, -12, -2, -1, 0, 1, 2, 7, 60] {
            for exponent in [-3i64, -1, 0, 1, 2, 5, 63, 4294967296] {
                assert_eq!(
                    pow(base, exponent),
                    eval_str(&format!("({base}) ^ {exponent}")),
                    "для выражения «({base}) ^ {exponent}»"
                );
            }
        }
    }

    /// [`pow`] совпадает с точным вычислением в `i128` с проверкой диапазона `i64`:
    /// ложных ошибок переполнения нет, представимый результат не усечён.
    #[test]
    fn pow_agrees_with_exact_i128_reference() {
        for base in [-60i64, -12, -3, -2, -1, 0, 1, 2, 7, 10, 60, i64::MAX, i64::MIN] {
            for exponent in 0i64..=70 {
                assert_eq!(
                    pow(base, exponent),
                    reference_pow(base, exponent),
                    "для pow({base}, {exponent})"
                );
            }
        }
    }

    /// Независимый оракул: точное значение в `i64`, умножение в `i128` с проверкой диапазона.
    /// Для `|base| >= 2` модуль степеней монотонно растёт, поэтому выход за диапазон на
    /// промежуточном шаге означает переполнение и итогового значения.
    fn reference_pow(base: i64, exponent: i64) -> Result<i64, CalcError> {
        if exponent < 0 {
            return Err(CalcError::NegativeExponent(exponent));
        }
        if exponent > i64::from(u32::MAX) {
            return Err(CalcError::Overflow);
        }
        let mut value: i128 = 1;
        for _ in 0..exponent {
            value *= i128::from(base);
            if !(i128::from(i64::MIN)..=i128::from(i64::MAX)).contains(&value) {
                return Err(CalcError::Overflow);
            }
        }
        Ok(value as i64)
    }
}

