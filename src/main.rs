//! Тонкая CLI-обёртка: аргумент → [`calk::evaluate`] → stdout/stderr и код возврата.
//!
//! Вся логика (лексика, разбор, вычисление, коды ошибок) — в библиотеке `calk`; здесь только
//! ввод/вывод. Логику экранов/интерфейса правит FrontendAgent, поэтому файл намеренно минимален.

use std::process::ExitCode;

use calk::{evaluate, USAGE_EXIT_CODE};

fn main() -> ExitCode {
    let mut arguments = std::env::args().skip(1);

    let Some(input) = arguments.next() else {
        eprintln!("calk: usage: calk \"<выражение>\"");
        return ExitCode::from(USAGE_EXIT_CODE);
    };

    if let Some(extra) = arguments.next() {
        eprintln!("calk: usage: calk \"<выражение>\" (лишний аргумент: {extra})");
        return ExitCode::from(USAGE_EXIT_CODE);
    }

    match evaluate(&input) {
        Ok(value) => {
            println!("{value}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("calk: {error}");
            // `.max(1)` — страховка, что ошибка никогда не вернёт «успешный» код возврата.
            ExitCode::from(error.exit_code().max(1))
        }
    }
}
