//! Экран «Терминал CLI» глазами пользователя: проверка реального бинаря
//! (AC-1…AC-9, INT-4, INT-5) в терминах блоков дизайн-плана — панель ввода,
//! область результата, область ошибок, help/usage, статус завершения.
//!
//! Ожидаемые значения берутся из API библиотеки (`calk::USAGE`, `calk::cli::*`),
//! а не продублированы литералами, чтобы экран и ядро не могли разойтись.

use std::ffi::OsString;
use std::process::{Command, Output};

use calk::cli::{
    EXIT_INVALID_ARG_COUNT, EXIT_INVALID_NUMBER, EXIT_OK, EXIT_UNSUPPORTED_OPERATOR, USAGE,
};

fn calk<I, S>(args: I) -> Output
where
    I: IntoIterator<Item = S>,
    S: AsRef<std::ffi::OsStr>,
{
    Command::new(env!("CARGO_BIN_EXE_calk"))
        .args(args)
        .output()
        .expect("бинарь calk должен собираться и запускаться")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).expect("вывод должен быть UTF-8")
}

/// Блок help/usage обязан присутствовать в области ошибок на любом провале.
fn assert_error_screen(args: &[&str], expected_code: i32, needle: &str) {
    let output = calk(args);
    assert_eq!(output.status.code(), Some(expected_code));
    assert!(
        output.stdout.is_empty(),
        "область результата пуста при ошибке"
    );

    let stderr = text(&output.stderr);
    assert!(
        stderr.contains(needle),
        "ожидался текст '{needle}': {stderr}"
    );
    assert!(stderr.contains("error:"), "область ошибок: {stderr}");
    assert_eq!(
        stderr.lines().last(),
        Some(USAGE),
        "usage-блок печатается последней строкой"
    );
    assert!(
        !stderr.contains("panicked") && !stderr.contains("backtrace") && !stderr.contains("note:"),
        "никаких stack trace в обычном режиме (NFR-4): {stderr}"
    );
}

#[test]
fn command_line_panel_returns_result_line() {
    // Панель ввода → область результата (FR-1, FR-4, INT-4).
    let output = calk(["7", "+", "3"]);
    assert_eq!(output.status.code(), Some(EXIT_OK));
    assert_eq!(text(&output.stdout), "10\n");
    assert!(text(&output.stderr).is_empty());
}

#[test]
fn usage_block_is_shared_with_library() {
    // Запуск без аргументов: экран показывает usage ровно из API (FR-6, AC-8).
    let output = calk(Vec::<OsString>::new());
    assert_eq!(output.status.code(), Some(EXIT_INVALID_ARG_COUNT));
    let stderr = text(&output.stderr);
    assert_eq!(stderr.lines().last(), Some(USAGE), "stderr: {stderr}");
    assert!(USAGE.contains("calk <number> <operator> <number>"));
}

#[test]
fn invalid_operator_and_invalid_number_are_reported_cleanly() {
    // AC-7, AC-9, NFR-4.
    assert_error_screen(
        &["10", "^", "2"],
        EXIT_UNSUPPORTED_OPERATOR,
        "unsupported operator",
    );
    assert_error_screen(&["abc", "+", "3"], EXIT_INVALID_NUMBER, "invalid number");
}

#[test]
fn exotic_unicode_arguments_do_not_break_the_screen() {
    // Аргументы вне ASCII (кириллица, CJK, эмодзи) — невалидное число, а не сбой:
    // кодовая страница терминала не должна влиять на корректность экрана.
    for raw in ["привет", "十", "🙂🙂"] {
        let output = calk([raw, "+", "3"]);
        assert_ne!(
            output.status.code(),
            Some(EXIT_OK),
            "'{raw}' обязан отклоняться"
        );
        let stderr = text(&output.stderr);
        assert!(stderr.contains("invalid number"), "stderr: {stderr}");
        assert!(!stderr.contains("panicked"), "без паники: {stderr}");
        assert!(output.stdout.is_empty());
    }
}

#[cfg(unix)]
#[test]
fn non_utf8_argument_exits_with_error_instead_of_panic() {
    // Регрессия NFR-4: `std::env::args()` на таких байтах паникует, экран обязан
    // вернуть типизированную ошибку (FR-3, EDGE-7).
    use std::os::unix::ffi::OsStringExt;

    let broken = OsString::from_vec(vec![0xFF, 0xFE, b'7']);
    let output = calk([broken, OsString::from("+"), OsString::from("3")]);
    assert_eq!(output.status.code(), Some(EXIT_INVALID_NUMBER));
    assert!(output.stdout.is_empty());

    let stderr = text(&output.stderr);
    assert!(stderr.contains("invalid number"), "stderr: {stderr}");
    assert!(
        !stderr.contains("panicked") && !stderr.contains("invalid utf-8"),
        "без паники и технических деталей: {stderr}"
    );
}

#[test]
fn screen_output_is_stable_across_runs() {
    // NFR-1: одинаковый ввод даёт одинаковый вывод и одинаковый статус.
    let first = calk(["0.1", "+", "0.2"]);
    let second = calk(["0.1", "+", "0.2"]);
    assert_eq!(first.status.code(), second.status.code());
    assert_eq!(text(&first.stdout), "0.30000000000000004\n");
    assert_eq!(first.stdout, second.stdout);
    assert_eq!(first.stderr, second.stderr);
}
