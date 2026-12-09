//! Ядро вычислений (FR-7, INT-6): чистая функция `calc`, типизированные ошибки.
//!
//! Модуль не зависит от CLI: не читает `argv`, не пишет в консоль, не завершает
//! процесс, не использует файлы/сеть/ввод (NFR-2, IMPL-3). Все ошибки
//! сигнализациируются через [`CalcError`], без `panic!` на пользовательских данных.

use std::fmt;
use std::str::FromStr;

/// Поддерживаемые арифметические операторы (FR-2, INT-3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Operator {
    /// `+`
    Add,
    /// `-`
    Subtract,
    /// `*`
    Multiply,
    /// `/`
    Divide,
}

impl Operator {
    /// Полный список поддерживаемых операторов — используется в сообщениях.
    pub const ALL: [Operator; 4] = [
        Operator::Add,
        Operator::Subtract,
        Operator::Multiply,
        Operator::Divide,
    ];

    /// Символьное представление оператора.
    pub const fn symbol(self) -> &'static str {
        match self {
            Operator::Add => "+",
            Operator::Subtract => "-",
            Operator::Multiply => "*",
            Operator::Divide => "/",
        }
    }

    /// Перечисление символов через пробел: `+ - * /`.
    pub fn symbols() -> String {
        Operator::ALL
            .iter()
            .map(|op| op.symbol())
            .collect::<Vec<&'static str>>()
            .join(" ")
    }
}

impl fmt::Display for Operator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.symbol())
    }
}

impl FromStr for Operator {
    type Err = CalcError;

    /// Строгий разбор: только `+`, `-`, `*`, `/` (FR-2). Всё остальное —
    /// [`CalcError::UnsupportedOperator`].
    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        match raw {
            "+" => Ok(Operator::Add),
            "-" => Ok(Operator::Subtract),
            "*" => Ok(Operator::Multiply),
            "/" => Ok(Operator::Divide),
            other => Err(CalcError::UnsupportedOperator(other.to_owned())),
        }
    }
}

/// Типизированные ошибки ядра (INT-7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CalcError {
    /// Оператор вне множества `+ - * /` (FR-2, AC-7).
    UnsupportedOperator(String),
    /// Числовой аргумент не является конечным числом (FR-3, AC-9, EDGE-7).
    /// Сюда же относятся операнды, переданные в `calc` как `NaN`/`±inf`.
    InvalidNumber(String),
    /// Деление на ноль, включая `0 / 0` и деление на `-0` (FR-5, EDGE-2, EDGE-4).
    DivisionByZero,
    /// Результат не является конечным числом — переполнение IEEE-754 (EDGE-6).
    NonFiniteResult,
}

impl fmt::Display for CalcError {
    /// Человекочитаемое сообщение без stack trace (NFR-4, FR-5).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CalcError::UnsupportedOperator(op) => write!(
                f,
                "unsupported operator '{}'; expected one of: {}",
                op,
                Operator::symbols()
            ),
            CalcError::InvalidNumber(value) => write!(f, "invalid number: '{}'", value),
            CalcError::DivisionByZero => write!(f, "division by zero"),
            CalcError::NonFiniteResult => {
                write!(f, "result is not a finite number (overflow)")
            }
        }
    }
}

impl std::error::Error for CalcError {}

/// Вычисление бинарной операции над двумя числами (FR-7, INT-6).
///
/// Детерминированно (NFR-1): одинаковые аргументы дают одинаковый результат.
/// Ошибки возвращаются типизированно, без побочных эффектов.
///
/// ```
/// use calk::{calc, Operator};
/// assert_eq!(calc(7.0, Operator::Add, 3.0).unwrap(), 10.0);
/// ```
pub fn calc(left: f64, operator: Operator, right: f64) -> Result<f64, CalcError> {
    // Бесконечности и NaN недопустимы как операнды (EDGE-6, EDGE-7).
    if !left.is_finite() {
        return Err(CalcError::InvalidNumber(format!("{left}")));
    }
    if !right.is_finite() {
        return Err(CalcError::InvalidNumber(format!("{right}")));
    }

    let result = match operator {
        Operator::Add => left + right,
        Operator::Subtract => left - right,
        Operator::Multiply => left * right,
        Operator::Divide => {
            // `== 0.0` истинно и для -0.0 → единая обработка EDGE-2 и EDGE-4.
            if right == 0.0 {
                return Err(CalcError::DivisionByZero);
            }
            left / right
        }
    };

    if !result.is_finite() {
        return Err(CalcError::NonFiniteResult);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f64 = 0.0;

    fn expect_value(left: f64, operator: Operator, right: f64, expected: f64) {
        let actual = calc(left, operator, right).expect("вычисление должно завершиться успешно");
        assert_eq!(actual, expected, "{left} {operator} {right}");
    }

    #[test]
    fn addition() {
        // AC-2
        expect_value(7.0, Operator::Add, 3.0, 10.0);
        expect_value(-1.5, Operator::Add, 1.5, 0.0);
    }

    #[test]
    fn subtraction() {
        // AC-3
        expect_value(7.0, Operator::Subtract, 3.0, 4.0);
        // EDGE-3: отрицательные операнды
        expect_value(-1.0, Operator::Subtract, -2.0, 1.0);
    }

    #[test]
    fn multiplication() {
        // AC-4
        expect_value(7.0, Operator::Multiply, 3.0, 21.0);
        expect_value(-7.0, Operator::Multiply, 3.0, -21.0);
    }

    #[test]
    fn division() {
        // AC-5
        expect_value(10.0, Operator::Divide, 2.0, 5.0);
        expect_value(1.0, Operator::Divide, 4.0, 0.25);
        expect_value(-9.0, Operator::Divide, 3.0, -3.0);
    }

    #[test]
    fn division_by_zero_is_error() {
        // AC-6, FR-5
        assert_eq!(
            calc(10.0, Operator::Divide, 0.0),
            Err(CalcError::DivisionByZero)
        );
    }

    #[test]
    fn zero_divided_by_zero_is_error() {
        // EDGE-2
        assert_eq!(
            calc(0.0, Operator::Divide, 0.0),
            Err(CalcError::DivisionByZero)
        );
    }

    #[test]
    fn division_by_negative_zero_is_error() {
        // EDGE-4
        assert_eq!(
            calc(5.0, Operator::Divide, -0.0),
            Err(CalcError::DivisionByZero)
        );
    }

    #[test]
    fn zero_operands() {
        // EDGE-1
        expect_value(0.0, Operator::Add, 0.0, 0.0);
        expect_value(0.0, Operator::Subtract, 0.0, 0.0);
        expect_value(0.0, Operator::Multiply, 5.0, 0.0);
        expect_value(5.0, Operator::Multiply, 0.0, 0.0);
    }

    #[test]
    fn fractional_operands() {
        // EDGE-5: семантика IEEE-754 без дополнительного округления
        expect_value(1.5, Operator::Add, 2.5, 4.0);
        let sum = calc(0.1, Operator::Add, 0.2).unwrap();
        assert_eq!(sum, 0.1_f64 + 0.2_f64);
        assert!((sum - 0.3).abs() > EPS);
    }

    #[test]
    fn unsupported_operator_from_str() {
        // AC-7 / FR-2
        assert_eq!(
            "^".parse::<Operator>(),
            Err(CalcError::UnsupportedOperator("^".to_owned()))
        );
        for raw in ["", " ", "++", "div", "x", "−"] {
            let err = raw
                .parse::<Operator>()
                .expect_err("оператор должен быть отвергнут");
            assert!(matches!(err, CalcError::UnsupportedOperator(_)));
        }
    }

    #[test]
    fn all_operators_parse_from_symbols() {
        for operator in Operator::ALL {
            assert_eq!(operator.symbol().parse::<Operator>().unwrap(), operator);
        }
    }

    #[test]
    fn non_finite_operands_are_rejected() {
        // EDGE-6, EDGE-7 на уровне ядра
        assert_eq!(
            calc(f64::NAN, Operator::Add, 1.0),
            Err(CalcError::InvalidNumber("NaN".to_owned()))
        );
        assert_eq!(
            calc(1.0, Operator::Multiply, f64::INFINITY),
            Err(CalcError::InvalidNumber("inf".to_owned()))
        );
        assert_eq!(
            calc(f64::NEG_INFINITY, Operator::Subtract, 1.0),
            Err(CalcError::InvalidNumber("-inf".to_owned()))
        );
    }

    #[test]
    fn overflow_result_is_error() {
        // EDGE-6: результат Infinity считается ошибкой
        assert_eq!(
            calc(1e308, Operator::Multiply, 10.0),
            Err(CalcError::NonFiniteResult)
        );
        assert_eq!(
            calc(1.7976931348623157e308, Operator::Add, 1.0e308),
            Err(CalcError::NonFiniteResult)
        );
    }

    #[test]
    fn very_small_results_are_ok() {
        expect_value(5e-324, Operator::Multiply, 0.5, 0.0);
    }

    #[test]
    fn is_deterministic() {
        // NFR-1
        let first = calc(0.1, Operator::Add, 0.2).unwrap();
        for _ in 0..100 {
            assert_eq!(calc(0.1, Operator::Add, 0.2).unwrap(), first);
        }
    }

    #[test]
    fn error_messages_are_human_readable() {
        // NFR-4: без stack trace, человекочитаемо
        assert_eq!(
            CalcError::DivisionByZero.to_string(),
            "division by zero".to_owned()
        );
        assert!(CalcError::UnsupportedOperator("^".to_owned())
            .to_string()
            .contains("+ - * /"));
        assert_eq!(
            CalcError::InvalidNumber("abc".to_owned()).to_string(),
            "invalid number: 'abc'".to_owned()
        );
    }
}
