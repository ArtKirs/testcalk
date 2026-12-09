//! Presentation-слой: экран «Терминал CLI» (раздел «Экраны» дизайн-плана).
//!
//! Экран не имеет графической формы — пользователь взаимодействует через
//! командную строку ОС. Модуль отвечает ровно за блоки дизайн-плана:
//!
//! | Блок дизайна              | Реализация в этом модуле                                   |
//! | ------------------------- | ---------------------------------------------------------- |
//! | Панель ввода команды      | [`decode_args`] / [`process_arguments`] (чтение `argv`)      |
//! | Область вывода результата | поток `stdout` в [`render`] (одна строка, FR-4)             |
//! | Область сообщений об ошибках | поток `stderr` в [`render`] (человекочитаемо, FR-5)     |
//! | Блок help/usage           | [`cli::USAGE`], печатается на любой ошибке (FR-6)          |
//! | Статус завершения и код   | возвращаемое [`render`] число (INT-4, INT-5)               |
//!
//! Экранная логика (валидация, вычисление, форматирование, маппинг ошибок в
//! коды) не дублируется: всё это делегируется API бэкенда —
//! [`crate::cli::run`], [`crate::cli::evaluate`], [`crate::format::format_number`].
//! Сам модуль не читает `argv` и не пишет в консоль напрямую: потоки и аргументы
//! передаются параметрами, поэтому экран тестируется без реального терминала
//! (IMPL-5).

use std::ffi::OsStr;
use std::io::Write;

use crate::cli;

/// Панель ввода: безопасное преобразование аргументов операционной системы в
/// строки экрана.
///
/// Используется `OsStr::to_string_lossy`, а не `std::env::args()`: последний на
/// Unix **паникует** на аргументах вне UTF-8 (например, байты OEM/локальной
/// кодовой страницы), что нарушало бы NFR-4 («без stack trace в обычном
/// пользовательском режиме»). Здесь некорректные байты становятся обычным
/// невалидным вводом: они отбрасываются позже слоем валидации (`parse_number` /
/// `parse_operator`) с человекочитаемым сообщением и ненулевым кодом возврата
/// (FR-3, FR-6, EDGE-7).
///
/// Свойства: количество и порядок аргументов сохраняются (FR-1), побайтовые
/// замены детерминированы (NFR-1), паника невозможна (NFR-5, IMPL-6).
///
/// ```
/// use std::ffi::OsString;
/// use calk::terminal::decode_args;
///
/// let argv = [OsString::from("7"), OsString::from("+"), OsString::from("3")];
/// assert_eq!(decode_args(argv.iter()), vec!["7".to_owned(), "+".to_owned(), "3".to_owned()]);
/// ```
#[must_use]
pub fn decode_args<I, S>(raw: I) -> Vec<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    raw.into_iter()
        .map(|arg| arg.as_ref().to_string_lossy().into_owned())
        .collect()
}

/// Панель ввода для реального процесса: аргументы `argv` без имени программы.
///
/// Имя программы (`argv[0]`) экрану не нужно — contract CLI фиксирует ровно три
/// позиционных аргумента (FR-1, INT-2). Не-UTF-8 аргументы не приводят к панике.
#[must_use]
pub fn process_arguments() -> Vec<String> {
    decode_args(std::env::args_os().skip(1))
}

/// Отрисовка экрана по готовым аргументам: результат в `stdout`, ошибка и
/// help/usage в `stderr`, код завершения — возвращаемое значение.
///
/// Полностью делегирует [`cli::run`] (без своей бизнес-логики), поэтому
/// поведение идентично библиотеке и CLI: коды `0`/`1`/`2`/`3`/`4`/`5`/`6`
/// (INT-4, INT-5, IMPL-4).
///
/// ```
/// use calk::cli::{EXIT_OK, EXIT_INVALID_ARG_COUNT};
///
/// let mut out: Vec<u8> = Vec::new();
/// let mut err: Vec<u8> = Vec::new();
/// let code = calk::terminal::render(&["7".to_owned(), "+".to_owned(), "3".to_owned()], &mut out, &mut err);
/// assert_eq!(code, EXIT_OK);
/// assert_eq!(String::from_utf8(out).unwrap(), "10\n");
///
/// let mut out: Vec<u8> = Vec::new();
/// let mut err: Vec<u8> = Vec::new();
/// let code = calk::terminal::render(&["7".to_owned()], &mut out, &mut err);
/// assert_eq!(code, EXIT_INVALID_ARG_COUNT);
/// assert!(String::from_utf8(err).unwrap().contains("usage:"));
/// ```
pub fn render<W, E>(args: &[String], stdout: &mut W, stderr: &mut E) -> i32
where
    W: Write + ?Sized,
    E: Write + ?Sized,
{
    cli::run(args, stdout, stderr)
}

/// Отрисовка экрана для аргументов текущего процесса (обёртка над
/// [`process_arguments`] и [`render`]) — используется точкой входа `calk`.
pub fn run_stdio<W, E>(stdout: &mut W, stderr: &mut E) -> i32
where
    W: Write + ?Sized,
    E: Write + ?Sized,
{
    render(&process_arguments(), stdout, stderr)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::{
        EXIT_DIVISION_BY_ZERO, EXIT_INVALID_ARG_COUNT, EXIT_INVALID_NUMBER, EXIT_OK, USAGE,
    };
    use std::ffi::OsString;

    fn render_str(args: &[&str]) -> (i32, String, String) {
        let decoded = decode_args(args.iter().map(OsString::from));
        let mut stdout: Vec<u8> = Vec::new();
        let mut stderr: Vec<u8> = Vec::new();
        let code = render(&decoded, &mut stdout, &mut stderr);
        (
            code,
            String::from_utf8(stdout).expect("stdout UTF-8"),
            String::from_utf8(stderr).expect("stderr UTF-8"),
        )
    }

    #[test]
    fn decodes_arguments_in_order_without_normalization() {
        // FR-1, INT-2: панель ввода ничего не меняет в валидном вводе.
        let argv = ["7", "+", "3"];
        assert_eq!(
            decode_args(argv.iter().map(OsString::from)),
            vec!["7".to_owned(), "+".to_owned(), "3".to_owned()]
        );
        assert!(decode_args(Vec::<OsString>::new()).is_empty());
    }

    #[test]
    fn renders_success_to_stdout_and_reports_zero_status() {
        // AC-2…AC-5, INT-4: одна строка результата, stderr пуст.
        for (args, expected) in [
            (vec!["7", "+", "3"], "10"),
            (vec!["7", "-", "3"], "4"),
            (vec!["7", "*", "3"], "21"),
            (vec!["10", "/", "2"], "5"),
        ] {
            let (code, out, err) = render_str(&args);
            assert_eq!(code, EXIT_OK);
            assert_eq!(out, format!("{expected}\n"));
            assert!(err.is_empty());
        }
    }

    #[test]
    fn renders_errors_with_usage_and_status() {
        // AC-6…AC-9, INT-5: область ошибок + help/usage блок, stdout пуст.
        let (code, out, err) = render_str(&["10", "/", "0"]);
        assert_eq!(code, EXIT_DIVISION_BY_ZERO);
        assert!(out.is_empty());
        assert!(err.contains("division by zero"));
        assert_eq!(err.lines().last(), Some(USAGE));

        assert_eq!(
            render_str(&["7", "+", "3", "extra"]).0,
            EXIT_INVALID_ARG_COUNT
        );
        assert_eq!(render_str(&["abc", "+", "3"]).0, EXIT_INVALID_NUMBER);
    }

    #[test]
    fn output_matches_backend_api_contract() {
        // Presentation не вносит своих правил: результат экрана == evaluate + format.
        let args = ["-1", "-", "-2"];
        let value = cli::evaluate(&args).expect("ожидался успех");
        let (code, out, _) = render_str(&args);
        assert_eq!(code, EXIT_OK);
        assert_eq!(out, format!("{}\n", crate::format::format_number(value)));
    }

    #[test]
    fn invalid_unicode_argument_does_not_panic() {
        // NFR-4, EDGE-7: «битый» аргумент — невалидный ввод, а не паника.
        // (Ровно этот случай `std::env::args()` превращал в panic на Unix.)
        let broken = broken_os_string();
        let decoded = decode_args(vec![broken, OsString::from("+"), OsString::from("3")]);
        assert_eq!(decoded.len(), 3, "количество аргументов сохраняется");

        let mut stdout: Vec<u8> = Vec::new();
        let mut stderr: Vec<u8> = Vec::new();
        let code = render(&decoded, &mut stdout, &mut stderr);
        assert_eq!(code, EXIT_INVALID_NUMBER);
        assert!(stdout.is_empty());
        let message = String::from_utf8(stderr).expect("stderr UTF-8");
        assert!(message.contains("invalid number"), "{message}");
        assert!(
            !message.contains("panicked") && !message.contains("backtrace"),
            "без stack trace: {message}"
        );
    }

    #[test]
    fn decoding_is_deterministic() {
        // NFR-1
        let broken = broken_os_string();
        let first = decode_args(vec![broken.clone(), OsString::from("+")]);
        for _ in 0..50 {
            assert_eq!(
                decode_args(vec![broken.clone(), OsString::from("+")]),
                first
            );
        }
    }

    #[cfg(unix)]
    fn broken_os_string() -> OsString {
        use std::os::unix::ffi::OsStringExt;
        // 0xFF/0xFE не могут встретиться в UTF-8 — раньше это роняло CLI.
        OsString::from_vec(vec![b'N', b'A', b'N', 0xFF, 0xFE])
    }

    #[cfg(windows)]
    fn broken_os_string() -> OsString {
        use std::os::windows::ffi::OsStringExt;
        // Одинокий суррогат не декодируется в корректный UTF-16 → U+FFFD.
        OsString::from_wide(&[0xD800, 0x0041])
    }

    #[test]
    fn process_arguments_skips_program_name() {
        // Инвариант панели ввода: ровно argv[1..], без имени программы.
        let expected = std::env::args_os().count().saturating_sub(1);
        assert_eq!(process_arguments().len(), expected);
    }

    #[test]
    fn run_stdio_reads_environment_and_never_panics() {
        // Проверка связки env → экран без запуска процесса; при пустом окружении
        // ожидается ошибка количества аргументов (код 2) с usage.
        let mut stdout: Vec<u8> = Vec::new();
        let mut stderr: Vec<u8> = Vec::new();
        let code = run_stdio(&mut stdout, &mut stderr);
        if std::env::args_os().count() <= 1 {
            assert_eq!(code, EXIT_INVALID_ARG_COUNT);
            assert!(stdout.is_empty());
            assert!(String::from_utf8_lossy(&stderr).contains("usage:"));
        }
    }
}
