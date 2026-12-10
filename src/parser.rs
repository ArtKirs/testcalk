//! Парсер: токены → [`Expr`].
//!
//! Грамматика (приоритет по умолчанию — снизу вверх):
//!
//! ```text
//! expression := unary (binary_op unary)*      // приоритет оператора см. BinOp::precedence
//! unary      := ('+' | '-') unary | power
//! power      := atom (('^' | '**') unary)?    // правоассоциативно: 2 ** 3 ** 2 == 2 ** (3 ** 2)
//! atom       := NUMBER | '(' expression ')'   // NUMBER — целое, допустимы «1_000» == 1000
//! ```
//!
//! `**` — синоним `^`: оба варианта собираются в один узел [`BinOp::Pow`] с одинаковыми
//! приоритетом и ассоциативностью.
//! Незавершённые выражения (`0 %`, `1 ^`, `2**`, `**2`, `% 2`, `^ 2`) и лишний хвост (`1 2`, `1)`) —
//! [`CalcError::Syntax`]; пустой ввод — [`CalcError::EmptyExpression`].

use crate::ast::{BinOp, Expr, UnaryOp};
use crate::error::CalcError;
use crate::token::{tokenize, Token};

/// Разбирает строку выражения в AST.
pub fn parse(input: &str) -> Result<Expr, CalcError> {
    let tokens = tokenize(input)?;
    if tokens.is_empty() {
        return Err(CalcError::EmptyExpression);
    }

    let mut parser = Parser { tokens, pos: 0 };
    let expression = parser.parse_expression(0)?;

    match parser.peek() {
        Some(token) => Err(CalcError::Syntax(format!(
            "лишняя лексема {} после выражения",
            token.describe()
        ))),
        None => Ok(expression),
    }
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn advance(&mut self) -> Option<Token> {
        let token = self.tokens.get(self.pos).copied();
        if token.is_some() {
            self.pos += 1;
        }
        token
    }

    /// Бинарный оператор в текущей позиции (без учёта приоритета).
    fn peek_binary_op(&self) -> Option<BinOp> {
        match self.peek()? {
            Token::Plus => Some(BinOp::Add),
            Token::Minus => Some(BinOp::Sub),
            Token::Star => Some(BinOp::Mul),
            Token::Slash => Some(BinOp::Div),
            Token::Percent => Some(BinOp::Rem),
            Token::Caret | Token::StarStar => Some(BinOp::Pow),
            _ => None,
        }
    }

    /// Разбор цепочки бинарных операторов с приоритетом не ниже `min_precedence`.
    fn parse_expression(&mut self, min_precedence: u8) -> Result<Expr, CalcError> {
        let mut left = self.parse_unary()?;

        while let Some(op) = self.peek_binary_op() {
            if op.precedence() < min_precedence {
                break;
            }
            self.pos += 1;
            // Правоассоциативный оператор (`^`/`**`) принимает тот же уровень, левые — следующий.
            let next_min_precedence = if op.is_right_associative() {
                op.precedence()
            } else {
                op.precedence() + 1
            };
            let right = self.parse_expression(next_min_precedence)?;
            left = Expr::Binary {
                left: Box::new(left),
                op,
                right: Box::new(right),
            };
        }

        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr, CalcError> {
        let op = match self.peek() {
            Some(Token::Plus) => UnaryOp::Pos,
            Some(Token::Minus) => UnaryOp::Neg,
            _ => return self.parse_power(),
        };
        self.pos += 1;
        Ok(Expr::Unary {
            op,
            operand: Box::new(self.parse_unary()?),
        })
    }

    /// Основание степени — атом; показатель может быть со знаком (`5 ^ -1`, `5 ** -1`).
    /// Правоассоциативность обеспечивает рекурсия через `parse_unary` → `parse_power`.
    /// `**` — синоним `^`: оба варианта собираются в один узел [`BinOp::Pow`].
    fn parse_power(&mut self) -> Result<Expr, CalcError> {
        let base = self.parse_atom()?;
        if !matches!(self.peek(), Some(Token::Caret | Token::StarStar)) {
            return Ok(base);
        }
        self.pos += 1;
        Ok(Expr::Binary {
            left: Box::new(base),
            op: BinOp::Pow,
            right: Box::new(self.parse_unary()?),
        })
    }

    fn parse_atom(&mut self) -> Result<Expr, CalcError> {
        match self.advance() {
            Some(Token::Number(value)) => Ok(Expr::Number(value)),
            Some(Token::LParen) => {
                let inner = self.parse_expression(0)?;
                match self.advance() {
                    Some(Token::RParen) => Ok(inner),
                    Some(token) => Err(CalcError::Syntax(format!(
                        "ожидалась «)», найдена {}",
                        token.describe()
                    ))),
                    None => Err(CalcError::Syntax("ожидалась закрывающая скобка «)»".to_owned())),
                }
            }
            Some(token) => Err(CalcError::Syntax(format!(
                "ожидалось число или «(», найдена {}",
                token.describe()
            ))),
            None => Err(CalcError::Syntax(
                "неполное выражение: ожидалось число или «(»".to_owned(),
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Конструктор бинарного узла из целых литералов.
    fn binary(left: i64, op: BinOp, right: i64) -> Expr {
        Expr::Binary {
            left: Box::new(Expr::Number(left)),
            op,
            right: Box::new(Expr::Number(right)),
        }
    }

    fn negative(value: i64) -> Expr {
        Expr::Unary {
            op: UnaryOp::Neg,
            operand: Box::new(Expr::Number(value)),
        }
    }

    #[test]
    fn parses_remainder_as_binary_node() {
        assert_eq!(parse("5 % 2").unwrap(), binary(5, BinOp::Rem, 2));
    }

    #[test]
    fn parses_power_as_binary_node() {
        assert_eq!(parse("2 ^ 3").unwrap(), binary(2, BinOp::Pow, 3));
    }

    /// F-02: `**` — синоним `^`, собирается в тот же узел `BinOp::Pow`.
    #[test]
    fn double_star_is_synonym_of_caret() {
        assert_eq!(parse("2**10").unwrap(), binary(2, BinOp::Pow, 10));
        assert_eq!(parse("3 ** 2").unwrap(), binary(3, BinOp::Pow, 2));
        // Одинаковый AST с `^` для той же операции.
        assert_eq!(parse("2**3").unwrap(), parse("2 ^ 3").unwrap());
    }

    /// F-07: приоритет `**` выше `+ - * /`, правоассоциативность как у `^`.
    #[test]
    fn double_star_precedence_and_associativity() {
        // 2 + 3**2  ==>  2 + (3 ** 2)
        assert_eq!(
            parse("2 + 3**2").unwrap(),
            Expr::Binary {
                left: Box::new(Expr::Number(2)),
                op: BinOp::Add,
                right: Box::new(binary(3, BinOp::Pow, 2)),
            }
        );
        // 2 * 3**2  ==>  2 * (3 ** 2)
        assert_eq!(
            parse("2 * 3**2").unwrap(),
            Expr::Binary {
                left: Box::new(Expr::Number(2)),
                op: BinOp::Mul,
                right: Box::new(binary(3, BinOp::Pow, 2)),
            }
        );
        // 2**3**2  ==>  2 ** (3 ** 2)
        assert_eq!(
            parse("2**3**2").unwrap(),
            Expr::Binary {
                left: Box::new(Expr::Number(2)),
                op: BinOp::Pow,
                right: Box::new(binary(3, BinOp::Pow, 2)),
            }
        );
        // Смешанные записи `^`/`**` правоассоциативны вместе: 2**3^2 == 2**(3^2).
        assert_eq!(parse("2**3^2").unwrap(), parse("2**(3^2)").unwrap());
    }

    /// F-08 (спорные случаи, поведение = конвенции `^`): `-2**2 == -(2**2)`,
    /// отрицательное основание требует скобок, знак допустим в показателе.
    #[test]
    fn double_star_matches_power_unary_conventions() {
        assert_eq!(
            parse("-2**2").unwrap(),
            Expr::Unary {
                op: UnaryOp::Neg,
                operand: Box::new(binary(2, BinOp::Pow, 2)),
            }
        );
        assert_eq!(
            parse("(-2)**2").unwrap(),
            Expr::Binary {
                left: Box::new(negative(2)),
                op: BinOp::Pow,
                right: Box::new(Expr::Number(2)),
            }
        );
        assert_eq!(
            parse("2**-1").unwrap(),
            Expr::Binary {
                left: Box::new(Expr::Number(2)),
                op: BinOp::Pow,
                right: Box::new(negative(1)),
            }
        );
    }

    /// F-01: литерал с подчёркиванием попадает в AST уже нормализованным числом.
    #[test]
    fn parses_underscore_literals() {
        assert_eq!(parse("1_000 + 1").unwrap(), binary(1000, BinOp::Add, 1));
        assert_eq!(parse("100_000").unwrap(), Expr::Number(100_000));
        assert_eq!(
            parse("2 ** 1_0").unwrap(),
            Expr::Binary {
                left: Box::new(Expr::Number(2)),
                op: BinOp::Pow,
                right: Box::new(Expr::Number(10)),
            }
        );
    }

    #[test]
    fn power_binds_tighter_than_remainder() {
        // 2 % 3 ^ 2  ==>  2 % (3 ^ 2)
        assert_eq!(
            parse("2 % 3 ^ 2").unwrap(),
            Expr::Binary {
                left: Box::new(Expr::Number(2)),
                op: BinOp::Rem,
                right: Box::new(binary(3, BinOp::Pow, 2)),
            }
        );
        // 2 ^ 2 % 3  ==>  (2 ^ 2) % 3
        assert_eq!(
            parse("2 ^ 2 % 3").unwrap(),
            Expr::Binary {
                left: Box::new(binary(2, BinOp::Pow, 2)),
                op: BinOp::Rem,
                right: Box::new(Expr::Number(3)),
            }
        );
    }

    #[test]
    fn remainder_shares_precedence_with_mul_and_left_associative() {
        // 2 * 3 % 4  ==>  (2 * 3) % 4
        assert_eq!(
            parse("2 * 3 % 4").unwrap(),
            Expr::Binary {
                left: Box::new(binary(2, BinOp::Mul, 3)),
                op: BinOp::Rem,
                right: Box::new(Expr::Number(4)),
            }
        );
        // 2 + 3 % 2  ==>  2 + (3 % 2)
        assert_eq!(
            parse("2 + 3 % 2").unwrap(),
            Expr::Binary {
                left: Box::new(Expr::Number(2)),
                op: BinOp::Add,
                right: Box::new(binary(3, BinOp::Rem, 2)),
            }
        );
    }

    #[test]
    fn power_is_right_associative() {
        // 2 ^ 3 ^ 2  ==>  2 ^ (3 ^ 2)
        assert_eq!(
            parse("2 ^ 3 ^ 2").unwrap(),
            Expr::Binary {
                left: Box::new(Expr::Number(2)),
                op: BinOp::Pow,
                right: Box::new(binary(3, BinOp::Pow, 2)),
            }
        );
    }

    #[test]
    fn negative_base_requires_parentheses() {
        // Математическая конвенция: унарный минус связывается слабее «^».
        assert_eq!(
            parse("(-2) ^ 2").unwrap(),
            Expr::Binary {
                left: Box::new(negative(2)),
                op: BinOp::Pow,
                right: Box::new(Expr::Number(2)),
            }
        );
        assert_eq!(
            parse("-2 ^ 2").unwrap(),
            Expr::Unary {
                op: UnaryOp::Neg,
                operand: Box::new(binary(2, BinOp::Pow, 2)),
            }
        );
    }

    #[test]
    fn parses_signed_operand() {
        assert_eq!(
            parse("-7 % 2").unwrap(),
            Expr::Binary {
                left: Box::new(negative(7)),
                op: BinOp::Rem,
                right: Box::new(Expr::Number(2)),
            }
        );
        assert_eq!(
            parse("7 % -2").unwrap(),
            Expr::Binary {
                left: Box::new(Expr::Number(7)),
                op: BinOp::Rem,
                right: Box::new(negative(2)),
            }
        );
    }

    #[test]
    fn negative_exponent_is_parsed_then_rejected_at_eval() {
        assert_eq!(
            parse("5 ^ -1").unwrap(),
            Expr::Binary {
                left: Box::new(Expr::Number(5)),
                op: BinOp::Pow,
                right: Box::new(negative(1)),
            }
        );
    }

    #[test]
    fn empty_input_keeps_empty_expression_error() {
        assert_eq!(parse(""), Err(CalcError::EmptyExpression));
        assert_eq!(parse("   "), Err(CalcError::EmptyExpression));
    }

    #[test]
    fn incomplete_expressions_with_new_operators_are_syntax_errors() {
        for input in [
            "%", "^", "0 %", "1 ^", "% 2", "^ 2", "1 % ", "1 % )", "2 ^ ^ 3",
            "**", "2**", "**2", "2 ** * 3", "1 ** )", "2**3**",
        ] {
            let error = parse(input).expect_err("ожидалась ошибка для {input:?}");
            assert!(
                matches!(error, CalcError::Syntax(_)),
                "для {input:?} получено {error:?}"
            );
        }
    }

    #[test]
    fn unbalanced_parentheses_are_syntax_errors() {
        assert!(matches!(parse("(1 % 2"), Err(CalcError::Syntax(_))));
        assert!(matches!(parse("1 % 2)"), Err(CalcError::Syntax(_))));
    }

    #[test]
    fn invalid_numbers_stay_invalid_number_errors() {
        assert_eq!(
            parse("1.5 ^ 2").unwrap_err(),
            CalcError::InvalidNumber("1.5".to_owned())
        );
        assert_eq!(
            parse("3.0 % 2").unwrap_err(),
            CalcError::InvalidNumber("3.0".to_owned())
        );
        assert_eq!(
            parse("a ^ b").unwrap_err(),
            CalcError::InvalidNumber("a".to_owned())
        );
    }
}
