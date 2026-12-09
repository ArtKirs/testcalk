//! Точка входа CLI `calk` (INT-1): только захват потоков и `exit code`.
//!
//! Ввод аргументов процесса и отрисовка экрана «Терминал CLI» живут в
//! presentation-слое [`calk::terminal`], а вся проверка, вычисление и
//! форматирование — в библиотеке, чтобы их можно было тестировать без запуска
//! процесса (FR-7, IMPL-5).
//!
//! Аргументы читаются через `args_os` (как делает `calk::terminal`), а не через
//! `std::env::args()`: на Unix последний паникует на байтах вне UTF-8, тогда как
//! экран обязан показать человекочитаемую ошибку и ненулевой код возврата
//! (NFR-4, FR-3, FR-6).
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
    let stdout = io::stdout();
    let stderr = io::stderr();
    let mut out = stdout.lock();
    let mut err = stderr.lock();

    // Экран сам определяет количество аргументов: отсутствие аргументов даёт
    // ошибку количества (код 2) с usage, а не панику.
    let code = calk::terminal::run_stdio(&mut out, &mut err);

    if out.flush().is_err() && code == calk::cli::EXIT_OK {
        return ExitCode::from(FALLBACK_EXIT_CODE);
    }
    let _ = err.flush();

    // Все коды возврата заведомо помещаются в u8 (см. calk::cli::*).
    ExitCode::from(u8::try_from(code).unwrap_or(FALLBACK_EXIT_CODE))
}
