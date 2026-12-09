//! # calk
//!
//! Минимальный калькулятор: чистое ядро вычислений + CLI-обёртка.
//!
//! Слои (раздел «Реализация» ТЗ):
//! - `calc` — домен/ядро: `Operator`, `CalcError`, чистая функция `calc` (FR-7);
//! - `parse` — валидация строковых аргументов (FR-3, NFR-5);
//! - `format` — формат вывода результата (FR-4);
//! - `cli` — application/CLI-слой: `evaluate`, `run`, коды возврата (FR-9);
//! - `src/bin/calk.rs` — точка входа: только `argv`, потоки и `exit code`.
//!
//! Библиотека не выполняет побочных действий при импорте (AC-10):
//!
//! ```
//! use calk::{calc, Operator};
//! assert_eq!(calc(7.0, Operator::Multiply, 3.0), Ok(21.0));
//! ```

pub mod calc;
pub mod cli;
pub mod format;
pub mod parse;

pub use calc::{calc, CalcError, Operator};
pub use cli::{evaluate, run, CliError, USAGE};
pub use format::format_number;
pub use parse::{parse_number, parse_operator};

/// Заглушка скелета: сохранена для совместимости с `tests/skeleton.rs`.
pub fn placeholder() -> &'static str {
    "calk skeleton"
}
