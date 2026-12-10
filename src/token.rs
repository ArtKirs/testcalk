//! Лексер: входная строка → поток токенов.
//!
//! Лексемы: целое число в десятичной записи, операторы `+ - * / % ^`, скобки `( )`.
//! Дробные числа (`1.5`, `3.0`), буквы и любые прочие символы — ошибка [`CalcError::InvalidNumber`],
//! то есть поведение «невалидное число» сохраняется для новых операторов без исключений.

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
    /// Бинарный оператор целочисленной степени — `^`.
    Caret,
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
            Token::LParen => "«(»",
            Token::RParen => "«)»",
        }
    }
}

/// Разбивает выражение на токены.
///
/// * любые пробельные символы (пробел, табуляция, перевод строки) игнорируются;
/// * `1.5`, `3.0`, `1.` → [`CalcError::InvalidNumber`] (операнды только целые);
/// * число вне диапазона `i64` → [`CalcError::InvalidNumber`];
/// * неизвестный символ (`a`, `!`, …) → [`CalcError::InvalidNumber`];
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
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
                if i < chars.len() && chars[i] == '.' {
                    // Дробная запись не поддерживается: операторы работают только с целыми.
                    i += 1;
                    while i < chars.len() && chars[i].is_ascii_digit() {
                        i += 1;
                    }
                    return Err(CalcError::InvalidNumber(
                        chars[start..i].iter().collect(),
                    ));
                }
                let text: String = chars[start..i].iter().collect();
                let value = text
                    .parse::<i64>()
                    .map_err(|_| CalcError::InvalidNumber(text))?;
                tokens.push(Token::Number(value));
                continue; // индекс уже указывает на следующий символ
            }
            other => return Err(CalcError::InvalidNumber(other.to_string())),
        };

        tokens.push(token);
        i += 1;
    }

    Ok(tokens)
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
}
