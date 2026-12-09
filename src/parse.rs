//! Разбор строковых аргументов в типизированные значения ядра (FR-9, IMPL-4).
//!
//! Реализация опирается только на стандартные средства (`str::parse::<f64>`),
//! без `eval` и динамического выполнения выражений (NFR-5, IMPL-6).

use crate::calc::{CalcError, Operator};

/// Разбирает строку в число (FR-3, INT-2).
///
/// Политика по незакрытым пунктам ТЗ («[уточнить у Оператора]»):
/// - принимаются целые (`7`), десятичные дроби с точкой (`1.5`, `-.25`),
///   отрицательные числа (`-7`) и экспоненциальная запись (`1e3`, `-2.5E-4`);
/// - обрамляющие пробелы допускаются и отбрасываются (EDGE-8);
/// - отклоняются: пустая строка и строка из пробелов, произвольный текст,
///   `NaN`, `inf`/`infinity` в любом регистре (EDGE-7), бесконечные значения
///   (EDGE-6), десятичная запятая и иные локали (EDGE-12), а также
///   `+7`-подобные лишние символы не поддерживаются сверх стандартного разбора.
pub fn parse_number(raw: &str) -> Result<f64, CalcError> {
    let token = raw.trim();
    if token.is_empty() {
        return Err(CalcError::InvalidNumber(raw.to_owned()));
    }
    match token.parse::<f64>() {
        // Стандартный разбор Rust принимает "NaN"/"inf" — они вне политики (EDGE-7).
        Ok(value) if value.is_finite() => Ok(value),
        _ => Err(CalcError::InvalidNumber(raw.to_owned())),
    }
}

/// Разбирает строку в оператор (FR-2, INT-3) с тем же допуском на пробелы.
pub fn parse_operator(raw: &str) -> Result<Operator, CalcError> {
    raw.trim().parse::<Operator>()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(raw: &str, expected: f64) {
        assert_eq!(
            parse_number(raw).unwrap_or_else(|err| panic!("'{raw}' должно валидироваться: {err}")),
            expected
        );
    }

    fn rejected(raw: &str) {
        assert_eq!(
            parse_number(raw),
            Err(CalcError::InvalidNumber(raw.to_owned())),
            "'{raw}' должно отвергаться"
        );
    }

    #[test]
    fn parses_integers() {
        ok("7", 7.0);
        ok("0", 0.0);
        ok("-7", -7.0);
        ok("10", 10.0);
    }

    #[test]
    fn parses_decimals_and_signs() {
        // EDGE-3, EDGE-5
        ok("1.5", 1.5);
        ok("-0.25", -0.25);
        ok("-1.5", -1.5);
        ok(".5", 0.5);
    }

    #[test]
    fn parses_exponential_notation() {
        ok("1e3", 1000.0);
        ok("-2.5E-4", -0.00025);
        ok("1e-3", 0.001);
    }

    #[test]
    fn trims_surrounding_whitespace() {
        // EDGE-8
        ok(" 7 ", 7.0);
        ok("\t0.5\n", 0.5);
        ok("  -3  ", -3.0);
    }

    #[test]
    fn rejects_empty_and_blank() {
        // EDGE-7
        rejected("");
        rejected(" ");
        rejected("\t ");
    }

    #[test]
    fn rejects_non_numeric_text() {
        // AC-9, FR-3
        rejected("abc");
        rejected("7a");
        rejected("1 2");
        rejected("--1");
        rejected("1e");
        rejected("0x10");
        rejected("-");
        rejected("+");
    }

    #[test]
    fn rejects_special_values() {
        // EDGE-7: NaN / Infinity трактуем как невалидные числа
        rejected("NaN");
        rejected("nan");
        rejected("inf");
        rejected("Infinity");
        rejected("-Infinity");
        rejected("1e400");
    }

    #[test]
    fn rejects_locale_dependent_forms() {
        // EDGE-12: десятичная запятая не поддерживается
        rejected("7,3");
        rejected("1.5f");
        rejected("٧");
    }

    #[test]
    fn parses_negative_zero() {
        // EDGE-9: значение принимается, `-0` нормализуется на этапе вывода
        assert_eq!(parse_number("-0").unwrap(), -0.0);
        assert!(parse_number("-0").unwrap().is_sign_negative());
    }

    #[test]
    fn parses_operators() {
        assert_eq!(parse_operator("+").unwrap(), Operator::Add);
        assert_eq!(parse_operator("-").unwrap(), Operator::Subtract);
        assert_eq!(parse_operator("*").unwrap(), Operator::Multiply);
        assert_eq!(parse_operator("/").unwrap(), Operator::Divide);
        assert_eq!(parse_operator(" / ").unwrap(), Operator::Divide);
    }

    #[test]
    fn rejects_unsupported_operators() {
        // AC-7, EDGE-10
        for raw in ["^", "%", "3", "", " ", "add", "//"] {
            assert!(
                matches!(parse_operator(raw), Err(CalcError::UnsupportedOperator(_))),
                "'{raw}' не должен быть оператором"
            );
        }
    }
}
