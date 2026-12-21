//! Сессия вычислений `calk` и её сброс.
//!
//! ЧЕРНОВИК (KAS-D6C456E7): ТЗ «Сброс в calk» получено нечитаемым, объект, триггер,
//! область и нефункциональные требования сброса помечены «[уточнить у Оператора]»,
//! HITL#1 не вынесено. Реализован минимальный безопасный вариант доменного слоя:
//!
//! * единственный «сбрасываемый» объект в `calk` — состояние сессии вычислений:
//!   последний результат и история успешно вычисленных значений (внешних хранилищ,
//!   кэшей, конфигураций и пользовательских данных в проекте нет; CLI — однократный
//!   запуск без состояния между процессами);
//! * [`Calculator::reset`] очищает это состояние — идемпотентно (повторный вызов —
//!   no-op), без подтверждения, без прав доступа, без журнала и без ошибки
//!   (соответствующих требований ТЗ не задано);
//! * ошибка вычисления состояние не меняет (оператор или невалидная лексема —
//!   сессия остаётся прежней);
//! * CLI-контракт не затронут: `calk` по-прежнему принимает ровно одно выражение,
//!   команд/флагов сброса не добавлялось — внешний интерфейс сброса не подтверждён;
//! * аудит/журнал сброса не ведётся: ТЗ упоминает аудит как возможную зону влияния, но
//!   поле-накопитель в сессии либо внешнее хранилище расширили бы неподтверждённый
//!   объект сброса (C2) — это решение Оператора на HITL#1, а не допущение кода.
//!
//! Экспорт: [`crate::Calculator`].

use crate::error::CalcError;

/// Состояние сессии калькулятора: последний результат и история вычислений.
///
/// Значение по умолчанию — пустая сессия (аналогична состоянию сразу после
/// [`Calculator::reset`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Calculator {
    last_result: Option<i64>,
    history: Vec<i64>,
}

impl Calculator {
    /// Создаёт пустую сессию.
    pub fn new() -> Self {
        Self::default()
    }

    /// Вычисляет выражение тем же ядром, что и [`crate::evaluate`], и при успехе
    /// фиксирует результат в сессии (последний результат + история).
    ///
    /// При ошибке состояние не изменяется — результат и история остаются такими,
    /// какими были до вызова.
    ///
    /// ```
    /// let mut calc = calk::Calculator::new();
    /// assert_eq!(calc.evaluate("5 % 2"), Ok(1));
    /// assert_eq!(calc.evaluate("2 ^ 10"), Ok(1024));
    /// assert_eq!(calc.last_result(), Some(1024));
    /// assert_eq!(calc.history(), &[1, 1024][..]);
    /// ```
    pub fn evaluate(&mut self, input: &str) -> Result<i64, CalcError> {
        let value = crate::evaluate(input)?;
        self.last_result = Some(value);
        self.history.push(value);
        Ok(value)
    }

    /// Последний успешно вычисленный результат, если он есть.
    pub fn last_result(&self) -> Option<i64> {
        self.last_result
    }

    /// История успешных вычислений в хронологическом порядке.
    pub fn history(&self) -> &[i64] {
        &self.history
    }

    /// Пуста ли сессия (ничего не вычислено либо выполнено [`Calculator::reset`]).
    pub fn is_empty(&self) -> bool {
        self.last_result.is_none() && self.history.is_empty()
    }

    /// Сброс сессии: очищает последний результат и историю.
    ///
    /// Идемпотентен: повторные вызовы на уже сброшенной сессии допустимы и ничего
    /// не меняют, ошибки не возвращается. Возвращает `true`, если сброшено
    /// непустое состояние, и `false`, если сессия была пуста (статус-сигнал для
    /// будущих потребителей; формат ответа ТЗ не задан).
    ///
    /// ```
    /// let mut calc = calk::Calculator::new();
    /// calc.evaluate("6 * 7").unwrap();
    /// assert!(calc.reset());
    /// assert!(calc.is_empty());
    /// assert_eq!(calc.last_result(), None);
    /// assert!(!calc.reset(), "повторный сброс — no-op");
    /// ```
    pub fn reset(&mut self) -> bool {
        let was_non_empty = !self.is_empty();
        self.last_result = None;
        self.history.clear();
        was_non_empty
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Черновая конвенция (подтвердить Оператору): сброс затрагивает состояние
    /// сессии вычислений — `last_result` и историю.
    #[test]
    fn reset_clears_session_state() {
        let mut calc = Calculator::new();
        calc.evaluate("5 % 2").unwrap();
        calc.evaluate("2 ^ 10").unwrap();
        assert_eq!(calc.last_result(), Some(1024));
        assert_eq!(calc.history(), &[1, 1024][..]);

        assert!(calc.reset());
        assert_eq!(calc.last_result(), None);
        assert_eq!(calc.history(), &[][..]);
        assert!(calc.is_empty());
    }

    /// Требование не подтверждено, зафиксировано кодом: повторный вызов сброса
    /// безопасен (идемпотентность) и не порождает ошибок.
    #[test]
    fn reset_is_idempotent() {
        let mut calc = Calculator::new();
        calc.evaluate("1 + 1").unwrap();
        calc.reset();
        let after_first = calc.clone();
        assert!(!calc.reset(), "повторный сброс не должен ничего менять");
        assert_eq!(calc, after_first);
        assert!(calc.is_empty());
    }

    /// Сброс уже пустой (свежей) сессии — no-op без ошибки.
    #[test]
    fn reset_on_empty_session_is_noop() {
        let mut calc = Calculator::new();
        assert!(calc.is_empty());
        assert!(!calc.reset());
        assert!(calc.is_empty());
        assert_eq!(calc, Calculator::default());
    }

    /// Сессия вычисляет те же значения и ошибки, что и свободная функция [`crate::evaluate`].
    #[test]
    fn session_matches_stateless_evaluate() {
        for expression in [
            "5 % 2",
            "2 ^ 3",
            "1_000 + 1",
            "2**10",
            "1 + 2 * 3 ^ 2 % 5",
            "7 % 0",
            "5 ^ -1",
            "1.5",
            "",
        ] {
            let mut calc = Calculator::new();
            assert_eq!(
                calc.evaluate(expression),
                crate::evaluate(expression),
                "для {expression:?}"
            );
        }
    }

    /// Ошибка вычисления не изменяет состояние: ни последний результат, ни история.
    #[test]
    fn failed_evaluation_leaves_state_unchanged() {
        let mut calc = Calculator::new();
        assert_eq!(calc.evaluate("5 % 2"), Ok(1));
        for expression in ["7 % 0", "5 ^ -1", "1__000", "2**", ""] {
            assert!(calc.evaluate(expression).is_err(), "ожидалась ошибка {expression:?}");
            assert_eq!(calc.last_result(), Some(1), "для {expression:?}");
            assert_eq!(calc.history(), &[1][..], "для {expression:?}");
        }
    }

    /// История хронологична и пополняется только успешными результатами.
    #[test]
    fn history_keeps_chronological_successes() {
        let mut calc = Calculator::new();
        calc.evaluate("1 + 1").unwrap();
        calc.evaluate("0 % 7").unwrap();
        assert!(calc.evaluate("6 / 0").is_err());
        calc.evaluate("2 ^ 3").unwrap();
        assert_eq!(calc.history(), &[2, 0, 8][..]);
        assert_eq!(calc.last_result(), Some(8));
    }

    /// После сброса сессия пригодна к повторному использованию, состояние накапливается заново.
    #[test]
    fn session_reusable_after_reset() {
        let mut calc = Calculator::new();
        calc.evaluate("40 + 2").unwrap();
        calc.reset();
        calc.evaluate("2 * 3").unwrap();
        assert_eq!(calc.last_result(), Some(6));
        assert_eq!(calc.history(), &[6][..]);
    }

    /// Черновой контракт (подтвердить Оператору): статус `true` возвращается ровно на
    /// переходе «непустое → пустое»; циклы «накопление → сброс» эквивалентны, сброшенная
    /// сессия неразличима со свежей (`new` == `default`, следов между циклами нет).
    #[test]
    fn reset_status_marks_only_non_empty_to_empty_transitions() {
        let mut calc = Calculator::default();
        assert_eq!(calc, Calculator::new(), "свежая сессия и default неразличимы");
        for round in 0..3 {
            assert!(!calc.reset(), "пустая сессия в цикле {round} уже сброшена — false");
            calc.evaluate("2 ^ 3").unwrap();
            calc.evaluate("5 % 2").unwrap();
            assert_eq!(calc.history(), &[8, 1][..], "в цикле {round} история накоплена");
            assert!(calc.reset(), "непустая сессия в цикле {round} — true");
            assert_eq!(calc, Calculator::default(), "после сброса в цикле {round} следов нет");
        }
    }

    /// Граница черновика (C2: область сброса не подтверждена): состояние сессий не разделяется —
    /// сброс одной сессии не виден другим, в том числе при конкурентном вызове. Требование к
    /// параллельным сбросам ТЗ не задано; тест фиксирует только отсутствие скрытого общего
    /// состояния (единый «последний результат» на все сессии был бы реализацией
    /// неподтверждённой семантики).
    #[test]
    fn reset_of_one_session_is_invisible_to_others_across_threads() {
        let mut left = Calculator::new();
        let mut right = Calculator::new();
        assert_eq!(left.evaluate("2 ^ 3"), Ok(8));
        assert_eq!(right.evaluate("5 % 2"), Ok(1));

        let (left_state, right_state) = std::thread::scope(|scope| {
            let left_session = scope.spawn(move || {
                assert!(left.reset(), "сброс непустой сессии — true");
                assert!(!left.reset(), "повторный сброс своей сессии — no-op");
                (left.last_result(), left.history().to_vec())
            });
            let right_session = scope.spawn(move || {
                let again = right.evaluate("6 * 7");
                (again, right.last_result(), right.history().to_vec())
            });
            (
                left_session.join().expect("сброс не паникует"),
                right_session.join().expect("вычисление не паникует"),
            )
        });

        assert_eq!(left_state, (None, Vec::<i64>::new()), "сброшенная сессия без следов");
        assert_eq!(
            right_state,
            (Ok(42), Some(42), vec![1, 42]),
            "чужая сессия не затронута чужим сбросом"
        );
    }

    /// Сессия, в которой были только ошибки вычисления, остаётся пустой: её сброс — no-op
    /// со статусом `false` и без следов (ошибки не создают сбрасываемого объекта).
    #[test]
    fn reset_of_error_only_session_reports_noop() {
        let mut calc = Calculator::new();
        for expression in ["7 % 0", "5 ^ -1", "1.5", "", "2**", "(1 + 2"] {
            assert!(calc.evaluate(expression).is_err(), "ожидалась ошибка {expression:?}");
        }
        assert!(calc.is_empty(), "ошибки не создают состояния сессии");
        assert!(!calc.reset(), "сбрасывать нечего — статус false");
        assert_eq!(calc, Calculator::default(), "за сбросом ошибочной сессии нет следов");
    }

    /// Подтверждённое ядро не зависит от вызовов черновой сброса: снимок исходов публичного
    /// API побайтово совпадает до и после серии «накопление → сброс» (у сброса нет побочных
    /// эффектов в лексике/разборе/вычислении).
    #[test]
    fn core_outcomes_are_stable_across_resets() {
        let expressions = [
            "5 % 2",
            "2 ^ 3",
            "1_000 + 1",
            "2**10",
            "(-2) ^ 3",
            "7 % 0",
            "5 ^ -1",
            "1.5",
            "2**",
            "",
            "   ",
        ];
        let snapshot = || -> Vec<String> {
            expressions
                .iter()
                .map(|expression| format!("{:?}", crate::evaluate(expression)))
                .collect()
        };

        let before = snapshot();
        let mut calc = Calculator::new();
        for round in 0..3 {
            assert!(calc.evaluate("2 ^ 10").is_ok(), "цикл {round}");
            assert!(calc.reset(), "цикл {round}: непустая сессия сбрасывается");
            assert!(!calc.reset(), "цикл {round}: повторный сброс — no-op");
        }
        assert_eq!(before, snapshot(), "исходы ядра разошлись после черновых сбросов");
    }

    /// Клон сессии — снимок по значению: последующий сброс оригинала его не меняет
    /// (общих данных между копиями нет, отменяющий «undo»-сценарий через клон не завязан
    /// на неподтверждённое общее состояние).
    #[test]
    fn cloned_snapshot_is_independent_of_later_reset() {
        let mut calc = Calculator::new();
        assert_eq!(calc.evaluate("40 + 2"), Ok(42));
        let snapshot = calc.clone();

        assert!(calc.reset());
        assert!(calc.is_empty(), "оригинал сброшен");
        assert_eq!(snapshot.last_result(), Some(42), "клон не затронут сбросом");
        assert_eq!(snapshot.history(), &[42][..], "клон сохранил историю");
    }
}
