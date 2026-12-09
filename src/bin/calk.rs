//! Точка входа CLI `calk` (INT-1): читает `argv`, вызывает библиотечный
//! [`calk::run`], пишет результат/ошибку и возвращает код завершения.
//!
//! Вся логика проверки, вычисления и форматирования живёт в библиотеке, чтобы
//! её можно было тестировать без запуска процесса (FR-7, IMPL-5).
//!
//! Использование:
//!
//! ```text
//! calk <number> <operator> <number>
//! calk 7 + 3      # -> 10
//! ```

use std::io::{self, Write};
use std::process::ExitCode;

/// Код возврата при недоступности `stderr` для записи сообщения об ошибке.
const FALLBACK_EXIT_CODE: u8 = 1;

fn main() -> ExitCode {
    // Аргументы, не являющиеся корректным UTF-8, `args()` отбрасывает;
    // отсутствие аргументов приводит к ошибке количества (код 2).
    let args: Vec<String> = std::env::args().skip(1).collect();

    let stdout = io::stdout();
    let stderr = io::stderr();
    let mut out = stdout.lock();
    let mut err = stderr.lock();

    let code = calk::run(&args, &mut out, &mut err);

    if out.flush().is_err() && code == calk::cli::EXIT_OK {
        return ExitCode::from(FALLBACK_EXIT_CODE);
    }
    let _ = err.flush();

    // Все коды возврата заведомо помещаются в u8 (см. calk::cli::*).
    ExitCode::from(u8::try_from(code).unwrap_or(FALLBACK_EXIT_CODE))
}
