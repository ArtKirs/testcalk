//! Лексер: входная строка → поток токенов.
//!
//! Лексемы: целое число в десятичной записи — в том числе с одиночным `_` между группами
//! цифр (`1_000` == `1000`), операторы `+ - * / % ^ **` (`**` — синоним `^`), скобки `( )`.
//! Дробные числа (`1.5`, `3.0`, `1_000.5`), литералы с недопустимым подчёркиванием (`_1`,
//! `1_`, `1__000`), буквы и любые прочие символы — ошибка [`CalcError::InvalidNumber`],
//! то есть поведение «невалидное число» сохраняется для новых форм без исключений.

use crate::error::CalcError;

/// Одна лексема выражения.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Token {
    /// Целое число (всегда неотрицательное: знак даёт унарный оператор).
    Number(i64),
    Plus,
    Minus,
    Star,
    Slash,
    /// Бинарный оператор остатка от деления целых — `%`.
    Percent,
    /// Бинарный оператор целочисленной степени — `^` (синоним `**`, см. [`Token::StarStar`]).
    Caret,
    /// Бинарный оператор целочисленной степени — `**` (синоним `^`, см. [`Token::Caret`]).
    StarStar,
    LParen,
    RParen,
}

impl Token {
    /// Человекочитаемое имя лексемы для сообщений об ошибках.
    pub fn describe(&self) -> &'static str {
        match self {
            Token::Number(_) => "число",
            Token::Plus => "«+»",
            Token::Minus => "«-»",
            Token::Star => "«*»",
            Token::Slash => "«/»",
            Token::Percent => "«%»",
            Token::Caret => "«^»",
            Token::StarStar => "«**»",
            Token::LParen => "«(»",
            Token::RParen => "«)»",
        }
    }
}

/// Разбивает выражение на токены.
///
/// * любые пробельные символы (пробел, табуляция, перевод строки) игнорируются;
/// * `**` склеивается в одну лексему [`Token::StarStar`] (синоним `^`), разделённые пробелом
///   звёзды (`* *`) остаются двумя [`Token::Star`];
/// * целые литералы допускают одиночное `_` между группами цифр: `1_000` → `Token::Number(1000)`;
///   ведущее, завершающее и сдвоенное подчёркивание (`_1`, `1_`, `1__000`) —
///   [`CalcError::InvalidNumber`];
/// * `1.5`, `3.0`, `1.`, `1_000.5` → [`CalcError::InvalidNumber`] (операнды только целые);
/// * число вне диапазона `i64` → [`CalcError::InvalidNumber`];
/// * неизвестный символ (`a`, `!`, одиночный `_` вне числа, …) → [`CalcError::InvalidNumber`];
/// * пустая строка даёт пустой вектор — проверку на пустоту делает парсер.
pub fn tokenize(input: &str) -> Result<Vec<Token>, CalcError> {
    let chars: Vec<char> = input.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];

        if c.is_whitespace() {
            i += 1;
            continue;
        }

        // `**` — одна лексема; склеиваются только соседние звёзды без пробела.
        if c == '*' && chars.get(i + 1) == Some(&'*') {
            tokens.push(Token::StarStar);
            i += 2;
            continue;
        }

        let token = match c {
            '+' => Token::Plus,
            '-' => Token::Minus,
            '*' => Token::Star,
            '/' => Token::Slash,
            '%' => Token::Percent,
            '^' => Token::Caret,
            '(' => Token::LParen,
            ')' => Token::RParen,
            '0'..='9' => {
                let start = i;
                // Жадно собираем числовую лексему: группы цифр, разделённые `_`.
                // Неправильные позиции подчёркивания («1_», «1__0») валидируются после сбора.
                loop {
                    while i < chars.len() && chars[i].is_ascii_digit() {
                        i += 1;
                    }
                    if i < chars.len() && chars[i] == '.' {
                        // Дробная запись не поддерживается: операторы работают только с целыми.
                        i += 1;
                        while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '_') {
                            i += 1;
                        }
                        return Err(CalcError::InvalidNumber(
                            chars[start..i].iter().collect(),
                        ));
                    }
                    if i < chars.len() && chars[i] == '_' {
                        i += 1;
                        continue;
                    }
                    break;
                }
                let text: String = chars[start..i].iter().collect();
                if !is_valid_integer_literal(&text) {
                    return Err(CalcError::InvalidNumber(text));
                }
                let digits: String = text.chars().filter(|ch| *ch != '_').collect();
                let value = digits
                    .parse::<i64>()
                    .map_err(|_| CalcError::InvalidNumber(text))?;
                tokens.push(Token::Number(value));
                continue; // индекс уже указывает на следующий символ
            }
            // `_` перед цифрой — тоже начало числовой лексемы, но заведомо неверной формы
            // («_1»): собираем её целиком, чтобы сообщение показывало весь битый литерал.
            '_' if chars.get(i + 1).is_some_and(|next| next.is_ascii_digit()) => {
                let start = i;
                i += 1;
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '_') {
                    i += 1;
                }
                let text: String = chars[start..i].iter().collect();
                return Err(CalcError::InvalidNumber(text));
            }
            other => return Err(CalcError::InvalidNumber(other.to_string())),
        };

        tokens.push(token);
        i += 1;
    }

    Ok(tokens)
}

/// Допустимая форма целого литерала: `цифра+ ('_' цифра+)*`.
///
/// Подчёркивание разрешено только между группами цифр: ведущее, завершающее и сдвоенное
/// (`1_`, `1__000`, `00__1`) делает литерал невалидным.
fn is_valid_integer_literal(text: &str) -> bool {
    text.split('_')
        .all(|group| !group.is_empty() && group.chars().all(|ch| ch.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokenizes_remainder_operator() {
        assert_eq!(
            tokenize("5 % 2").unwrap(),
            vec![Token::Number(5), Token::Percent, Token::Number(2)]
        );
    }

    #[test]
    fn tokenizes_power_operator() {
        assert_eq!(
            tokenize("2^3").unwrap(),
            vec![Token::Number(2), Token::Caret, Token::Number(3)]
        );
    }

    #[test]
    fn tokenizes_mixed_expression() {
        assert_eq!(
            tokenize("(-2) ^ 3 % 4").unwrap(),
            vec![
                Token::LParen,
                Token::Minus,
                Token::Number(2),
                Token::RParen,
                Token::Caret,
                Token::Number(3),
                Token::Percent,
                Token::Number(4),
            ]
        );
    }

    #[test]
    fn whitespace_variants_are_ignored() {
        assert_eq!(
            tokenize(" 7\t%\n2 ").unwrap(),
            vec![Token::Number(7), Token::Percent, Token::Number(2)]
        );
    }

    #[test]
    fn empty_input_yields_no_tokens() {
        assert_eq!(tokenize("").unwrap(), vec![]);
        assert_eq!(tokenize("   ").unwrap(), vec![]);
    }

    #[test]
    fn float_literals_are_invalid_numbers() {
        assert_eq!(
            tokenize("1.5 ^ 2").unwrap_err(),
            CalcError::InvalidNumber("1.5".to_owned())
        );
        assert_eq!(
            tokenize("3.0 % 2").unwrap_err(),
            CalcError::InvalidNumber("3.0".to_owned())
        );
        assert_eq!(
            tokenize("1. % 2").unwrap_err(),
            CalcError::InvalidNumber("1.".to_owned())
        );
    }

    #[test]
    fn letters_are_invalid_numbers() {
        assert_eq!(
            tokenize("a ^ b").unwrap_err(),
            CalcError::InvalidNumber("a".to_owned())
        );
        assert_eq!(
            tokenize("12x").unwrap_err(),
            CalcError::InvalidNumber("x".to_owned())
        );
    }

    #[test]
    fn number_out_of_i64_range_is_invalid_number() {
        assert_eq!(
            tokenize("99999999999999999999 % 2").unwrap_err(),
            CalcError::InvalidNumber("99999999999999999999".to_owned())
        );
    }

    /// F-01: подчёркивание между группами цифр — часть целого литерала.
    #[test]
    fn tokenizes_underscores_inside_integer_literals() {
        assert_eq!(tokenize("1_000").unwrap(), vec![Token::Number(1000)]);
        assert_eq!(tokenize("100_000").unwrap(), vec![Token::Number(100_000)]);
        assert_eq!(tokenize("12_345_678").unwrap(), vec![Token::Number(12_345_678)]);
        assert_eq!(tokenize("1_0_0").unwrap(), vec![Token::Number(100)]);
        assert_eq!(tokenize("0_0").unwrap(), vec![Token::Number(0)]);
        assert_eq!(
            tokenize("1_000 + 1").unwrap(),
            vec![Token::Number(1000), Token::Plus, Token::Number(1)]
        );
    }

    /// F-02/F-07: `**` — одна лексема (синоним `^`), `2**10` различается без пробелов.
    #[test]
    fn tokenizes_double_star_as_single_power_lexeme() {
        assert_eq!(
            tokenize("2**10").unwrap(),
            vec![Token::Number(2), Token::StarStar, Token::Number(10)]
        );
        assert_eq!(
            tokenize("2 ** 3 ^ 2").unwrap(),
            vec![
                Token::Number(2),
                Token::StarStar,
                Token::Number(3),
                Token::Caret,
                Token::Number(2),
            ]
        );
    }

    /// Разнесённые звёзды (`* *`) не склеиваются в `**`.
    #[test]
    fn separated_stars_stay_two_multiplications() {
        assert_eq!(
            tokenize("2 * * 3").unwrap(),
            vec![Token::Number(2), Token::Star, Token::Star, Token::Number(3)]
        );
        assert_eq!(
            tokenize("2***3").unwrap(),
            vec![
                Token::Number(2),
                Token::StarStar,
                Token::Star,
                Token::Number(3),
            ]
        );
    }

    /// F-04: ведущее, завершающее и сдвоенное подчёркивание — «невалидное число».
    #[test]
    fn malformed_underscore_literals_are_invalid_numbers() {
        assert_eq!(
            tokenize("_1").unwrap_err(),
            CalcError::InvalidNumber("_1".to_owned())
        );
        assert_eq!(
            tokenize("1_").unwrap_err(),
            CalcError::InvalidNumber("1_".to_owned())
        );
        assert_eq!(
            tokenize("1__000").unwrap_err(),
            CalcError::InvalidNumber("1__000".to_owned())
        );
        assert_eq!(
            tokenize("00__1").unwrap_err(),
            CalcError::InvalidNumber("00__1".to_owned())
        );
        assert_eq!(
            tokenize("1_000_").unwrap_err(),
            CalcError::InvalidNumber("1_000_".to_owned())
        );
        assert_eq!(
            tokenize("1_ + 2").unwrap_err(),
            CalcError::InvalidNumber("1_".to_owned())
        );
    }

    /// Одинокий `_` вне числа — неизвестная лексема (как буква).
    #[test]
    fn lone_underscore_is_invalid_number() {
        assert_eq!(
            tokenize("1 + _ 2").unwrap_err(),
            CalcError::InvalidNumber("_".to_owned())
        );
    }

    /// F-06: дробные и экспоненциальные формы с подчёркиванием не поддерживаются — ошибка.
    #[test]
    fn underscore_float_and_exponent_forms_are_invalid_numbers() {
        assert_eq!(
            tokenize("1_000.5").unwrap_err(),
            CalcError::InvalidNumber("1_000.5".to_owned())
        );
        assert_eq!(
            tokenize("0.000_001").unwrap_err(),
            CalcError::InvalidNumber("0.000_001".to_owned())
        );
        assert_eq!(
            tokenize("0.5_5").unwrap_err(),
            CalcError::InvalidNumber("0.5_5".to_owned())
        );
        // «1e1_0»: литерал «1» корректен, а «e» — неизвестный символ (как в «12x»).
        assert_eq!(
            tokenize("1e1_0").unwrap_err(),
            CalcError::InvalidNumber("e".to_owned())
        );
    }

    /// Подчёркивание не спасает от выхода за диапазон `i64`.
    #[test]
    fn underscore_literal_out_of_i64_range_is_invalid_number() {
        assert_eq!(
            tokenize("922337203685477580_8").unwrap_err(),
            CalcError::InvalidNumber("922337203685477580_8".to_owned())
        );
    }

    #[test]
    fn integer_literal_validation_table() {
        assert!(is_valid_integer_literal("1"));
        assert!(is_valid_integer_literal("1_000"));
        assert!(is_valid_integer_literal("12_345_678"));
        assert!(!is_valid_integer_literal("_1"));
        assert!(!is_valid_integer_literal("1_"));
        assert!(!is_valid_integer_literal("1__000"));
        assert!(!is_valid_integer_literal("00__1"));
        assert!(!is_valid_integer_literal(""));
    }
}
