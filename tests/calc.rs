//! Интеграционный тест библиотеки: публичный контракт `calc` импортируется и
//! работает без каких-либо побочных эффектов CLI (AC-10, AC-11, FR-8).

use calk::{calc, format_number, parse_number, parse_operator, CalcError, Operator};

/// Полный цикл «строка → число → ядро → вывод» без запуска процесса.
fn cli_like(left: &str, operator: &str, right: &str) -> Result<String, CalcError> {
    let a = parse_number(left)?;
    let op = parse_operator(operator)?;
    let b = parse_number(right)?;
    Ok(format_number(calc(a, op, b)?))
}

#[test]
fn covers_all_supported_operators() {
    // FR-8: сложение, вычитание, умножение, деление
    assert_eq!(calc(7.0, Operator::Add, 3.0), Ok(10.0));
    assert_eq!(calc(7.0, Operator::Subtract, 3.0), Ok(4.0));
    assert_eq!(calc(7.0, Operator::Multiply, 3.0), Ok(21.0));
    assert_eq!(calc(10.0, Operator::Divide, 2.0), Ok(5.0));
}

#[test]
fn covers_required_error_scenarios() {
    assert_eq!(
        calc(10.0, Operator::Divide, 0.0),
        Err(CalcError::DivisionByZero)
    );
    assert_eq!(
        calc(0.0, Operator::Divide, 0.0),
        Err(CalcError::DivisionByZero)
    );
    assert_eq!(
        calc(5.0, Operator::Divide, -0.0),
        Err(CalcError::DivisionByZero)
    );
    assert_eq!(
        "=".parse::<Operator>(),
        Err(CalcError::UnsupportedOperator("=".to_owned()))
    );
    assert_eq!(
        parse_number("abc"),
        Err(CalcError::InvalidNumber("abc".to_owned()))
    );
}

#[test]
fn library_end_to_end_strings() {
    assert_eq!(cli_like("7", "+", "3").unwrap(), "10");
    assert_eq!(cli_like("-1", "-", "-2").unwrap(), "1");
    assert_eq!(cli_like("1.5", "+", "2.5").unwrap(), "4");
    assert_eq!(cli_like("0", "*", "-5").unwrap(), "0");
    assert_eq!(
        cli_like("10", "/", "0").unwrap_err(),
        CalcError::DivisionByZero
    );
    assert!(matches!(
        cli_like("10", "^", "2"),
        Err(CalcError::UnsupportedOperator(_))
    ));
    assert!(matches!(
        cli_like("7,3", "+", "1"),
        Err(CalcError::InvalidNumber(_))
    ));
}

#[test]
fn operator_round_trips_with_symbols() {
    for operator in Operator::ALL {
        assert_eq!(
            operator.symbol().parse::<Operator>().unwrap(),
            operator,
            "символ '{operator}' должен разбираться обратно"
        );
    }
    assert_eq!(Operator::symbols(), "+ - * /".to_owned());
}

#[test]
fn errors_are_std_errors_and_display_cleanly() {
    // NFR-4
    let err: &dyn std::error::Error = &CalcError::DivisionByZero;
    assert_eq!(err.to_string(), "division by zero");
    assert!(!err.to_string().contains('\n'));
}

#[test]
fn import_has_no_side_effects() {
    // AC-10: импорт библиотеки не печатает и не завершает процесс;
    // достаточно того, что вызовы ниже выполняются многократно и стабильно.
    for _ in 0..1000 {
        assert_eq!(calc(2.0, Operator::Multiply, 3.0), Ok(6.0));
    }
}
