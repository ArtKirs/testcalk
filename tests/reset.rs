//! Интеграционный контракт KAS-D6C456E7 («Сброс в `calk`») — ЧЕРНОВИК.
//!
//! ТЗ получено нечитаемым: объект, триггер, область, идемпотентность, права и интерфейс
//! сброса помечены «[уточнить у Оператора]», решение HITL#1 не вынесено. Файл фиксирует
//! **минимальный безопасный** доменный контракт, задокументированный в `README.md`
//! (секция «Сброс состояния»): сбрасывается состояние сессии `Calculator`
//! (`last_result` + история), сброс идемпотентен, CLI-интерфейс сброса отсутствует.
//!
//! Любое изменение поведения ниже допустимо только после решения Оператора; критерии
//! приёмки фичи на HITL#1 не подтверждены, поэтому тесты проверяют черновую конвенцию,
//! а не согласованное требование.

use calk::{CalcError, Calculator};

/// Сброс непустой сессии очищает последний результат и историю и возвращает `true`.
#[test]
fn reset_clears_last_result_and_history() {
    let mut calculator = Calculator::new();
    assert_eq!(calculator.evaluate("2 ^ 10"), Ok(1024));
    assert_eq!(calculator.evaluate("5 % 2"), Ok(1));
    assert_eq!(calculator.last_result(), Some(1));
    assert_eq!(calculator.history(), &[1024, 1][..]);

    assert!(calculator.reset(), "сброс непустой сессии возвращает true");
    assert!(calculator.is_empty());
    assert_eq!(calculator.last_result(), None);
    assert_eq!(calculator.history(), &[][..]);
}

/// Повторный сброс — no-op без ошибки (`false`), состояние остаётся пустым.
#[test]
fn reset_is_idempotent() {
    let mut calculator = Calculator::new();
    calculator.evaluate("6 * 7").unwrap();
    assert!(calculator.reset());

    let snapshot = calculator.clone();
    assert!(!calculator.reset(), "первый повторный сброс — false, ничего не меняется");
    assert_eq!(calculator, snapshot);
    assert!(!calculator.reset(), "второй повторный сброс — тоже no-op");
    assert_eq!(calculator, snapshot);
    assert!(calculator.is_empty());
}

/// Сброс свежесозданной (пустой) сессии безопасен и эквивалентен пустому состоянию.
#[test]
fn reset_on_fresh_session_is_noop() {
    let mut calculator = Calculator::new();
    assert!(calculator.is_empty());
    assert!(!calculator.reset(), "пустая сессия уже сброшена — false без ошибки");
    assert!(calculator.is_empty());
    assert_eq!(calculator, Calculator::default());
}

/// Ошибки вычисления не меняют состояние — ни до сброса, ни после (нет частичных эффектов).
#[test]
fn failed_evaluations_never_mutate_state() {
    let mut calculator = Calculator::new();
    assert_eq!(calculator.evaluate("7 % 0"), Err(CalcError::RemainderByZero));
    assert_eq!(calculator.evaluate("5 ^ -1"), Err(CalcError::NegativeExponent(-1)));
    assert_eq!(
        calculator.evaluate("1.5"),
        Err(CalcError::InvalidNumber("1.5".to_owned()))
    );
    assert!(calculator.is_empty(), "ошибки не попадают ни в last_result, ни в историю");

    assert_eq!(calculator.evaluate("1 + 1"), Ok(2));
    assert!(calculator.reset());
    assert!(calculator.evaluate("").is_err(), "пустое выражение — ошибка");
    assert!(calculator.is_empty(), "ошибка после сброса не оставляет состояния");
}

/// После сброса сессия пригодна к повторному использованию; ядро вычисления не затронуто.
#[test]
fn session_and_core_work_after_reset() {
    let mut calculator = Calculator::new();
    calculator.evaluate("40 + 2").unwrap();
    assert!(calculator.reset());

    assert_eq!(calculator.evaluate("2 * 3"), Ok(6));
    assert_eq!(calculator.last_result(), Some(6));
    assert_eq!(calculator.history(), &[6][..], "история начинается заново");

    assert_eq!(calk::evaluate("2 * 3"), Ok(6), "свободная функция evaluate не изменена");
    assert_eq!(calk::evaluate("1_000 + 1"), Ok(1001), "старый синтаксис сохранён");
}

/// Черновая граница объёма: CLI остаётся однократным и **не** имеет команды/флага сброса
/// (внешний интерфейс сброса не подтверждён ТЗ). Тест — регрессия на незапланированное
/// расширение CLI; при подтверждении интерфейса на HITL#1 подлежит пересмотру.
#[test]
fn cli_has_no_reset_interface_yet() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_calk"))
        .args(["--reset"])
        .output()
        .expect("не удалось запустить бинар calk");
    assert_ne!(
        output.status.code().unwrap_or(-1),
        0,
        "«--reset» не подтверждён как CLI-команда и не должен завершаться успехом"
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        "",
        "успешный вывод результата на неподтверждённый аргумент запрещён"
    );
}
