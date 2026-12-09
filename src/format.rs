//! Форматирование числового результата для вывода в терминал (FR-4, INT-4).

/// Максимум модуля, при котором целое `f64` печатается как `i64` без `.0`
/// (все значения ниже `1e15` представимы в `i64` точно).
const INTEGRAL_MAX_ABS: f64 = 1e15;

/// Строковое представление результата вычисления (FR-4, INT-9).
///
/// Политика по незакрытым пунктам ТЗ («[уточнить у Оператора]»):
/// - целые выводятся без дробной части: `10`, `4`, `21`, `5` (AC-2…AC-5);
/// - результат `-0` нормализуется в `0` (EDGE-9);
/// - дробные выводятся кратчайшей round-trip записью IEEE-754 без
///   дополнительного округления, то есть `0.1 + 0.2` даёт
///   `0.30000000000000004` (EDGE-5);
/// - очень большие/очень малые конечные значения печатаются в десятичной форме.
pub fn format_number(value: f64) -> String {
    if value.fract() == 0.0 && value.abs() < INTEGRAL_MAX_ABS {
        // Приведение к i64 отбрасывает знак у -0.0 → "0" (EDGE-9).
        format!("{}", value as i64)
    } else {
        format!("{value}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integers_print_without_fraction() {
        // AC-2…AC-5
        assert_eq!(format_number(10.0), "10");
        assert_eq!(format_number(4.0), "4");
        assert_eq!(format_number(21.0), "21");
        assert_eq!(format_number(5.0), "5");
        assert_eq!(format_number(-3.0), "-3");
    }

    #[test]
    fn zero_and_negative_zero_print_as_zero() {
        // EDGE-1, EDGE-9
        assert_eq!(format_number(0.0), "0");
        assert_eq!(format_number(-0.0), "0");
        // «вычисленный» -0 (0 * -5) тоже печатается как 0
        assert_eq!(format_number(0.0 * -5.0), "0");
    }

    #[test]
    fn fractions_print_round_trip() {
        assert_eq!(format_number(0.25), "0.25");
        assert_eq!(format_number(1.0 / 3.0), "0.3333333333333333");
        // EDGE-5: семантика IEEE-754 сохраняется
        assert_eq!(format_number(0.1 + 0.2), "0.30000000000000004");
    }

    #[test]
    fn large_values_print_in_decimal_notation() {
        assert_eq!(format_number(1e20), "100000000000000000000");
        assert_eq!(format_number(1e-10), "0.0000000001");
    }

    #[test]
    fn is_deterministic() {
        // NFR-1
        assert_eq!(format_number(1.0 / 3.0), format_number(1.0 / 3.0));
    }
}
