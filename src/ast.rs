//! AST калькулятора.
//!
//! Новые операторы добавлены как бинарные узлы: [`BinOp::Rem`] (`%`) и [`BinOp::Pow`] (`^`,
//! а также синонимичная запись `**`). Таблица приоритетов/ассоциативности живёт здесь — парсер
//! и документация ссылаются на неё.

/// Бинарный оператор (обе стороны обязательны).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    /// `+` — сложение.
    Add,
    /// `-` — вычитание.
    Sub,
    /// `*` — умножение.
    Mul,
    /// `/` — целочисленное деление (усечение к нулю).
    Div,
    /// `%` — остаток от деления целых (знак совпадает со знаком делимого).
    Rem,
    /// `^` или `**` — целочисленная степень `base ^ exponent`, показатель неотрицателен.
    Pow,
}

impl BinOp {
    /// Символ оператора (для сообщений и таблицы в README). `Pow` канонически `^`;
    /// запись `**` — лексический синоним, собирающийся в тот же узел.
    pub const fn symbol(self) -> &'static str {
        match self {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::Rem => "%",
            BinOp::Pow => "^",
        }
    }

    /// Приоритет: чем больше, тем сильнее связывает оператор.
    /// `^`/`**` выше `* / %`, а `%` — на одном уровне с `*` и `/`.
    pub const fn precedence(self) -> u8 {
        match self {
            BinOp::Add | BinOp::Sub => 1,
            BinOp::Mul | BinOp::Div | BinOp::Rem => 2,
            BinOp::Pow => 3,
        }
    }

    /// Ассоциативность: `^`/`**` — правая (`2 ** 3 ** 2 == 2 ** (3 ** 2)`), остальные — левая.
    pub const fn is_right_associative(self) -> bool {
        matches!(self, BinOp::Pow)
    }

    /// Арность (все операторы в `calk` бинарные, унарные — отдельно, см. [`UnaryOp`]).
    pub const fn arity(self) -> u8 {
        2
    }
}

/// Унарный оператор (знак перед операндом).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    /// `+` — без изменения значения.
    Pos,
    /// `-` — смена знака.
    Neg,
}

/// Узел дерева выражения.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    /// Литерал целого числа.
    Number(i64),
    /// Унарное применение [`UnaryOp`].
    Unary { op: UnaryOp, operand: Box<Expr> },
    /// Бинарное применение [`BinOp`].
    Binary {
        left: Box<Expr>,
        op: BinOp,
        right: Box<Expr>,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_operators_are_binary() {
        assert_eq!(BinOp::Rem.arity(), 2);
        assert_eq!(BinOp::Pow.arity(), 2);
    }

    #[test]
    fn power_binds_tighter_than_multiplicative() {
        assert!(BinOp::Pow.precedence() > BinOp::Mul.precedence());
        assert!(BinOp::Pow.precedence() > BinOp::Rem.precedence());
        assert!(BinOp::Pow.precedence() > BinOp::Div.precedence());
    }

    #[test]
    fn remainder_shares_precedence_with_mul_and_div() {
        assert_eq!(BinOp::Rem.precedence(), BinOp::Mul.precedence());
        assert_eq!(BinOp::Rem.precedence(), BinOp::Div.precedence());
        assert!(BinOp::Rem.precedence() > BinOp::Add.precedence());
    }

    #[test]
    fn only_power_is_right_associative() {
        assert!(BinOp::Pow.is_right_associative());
        assert!(!BinOp::Rem.is_right_associative());
        assert!(!BinOp::Mul.is_right_associative());
    }

    #[test]
    fn symbols_match_documentation() {
        assert_eq!(BinOp::Rem.symbol(), "%");
        assert_eq!(BinOp::Pow.symbol(), "^");
    }
}
