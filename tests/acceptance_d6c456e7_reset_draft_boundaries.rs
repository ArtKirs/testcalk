//! Интеграционные тесты KAS-D6C456E7 («Сброс в `calk`») — границы черновика, часть 2.
//!
//! Трассировка к секции «Критерии приёмки» задачи (нумерация по порядку пунктов):
//!
//! | Критерий | Статус                                                                 |
//! | -------- | ---------------------------------------------------------------------- |
//! | C1       | [уточнить у Оператора] — HITL#1 не вынесено, интеграционному тесту не подлежит |
//! | C2       | [уточнить у Оператора] — сценарий не согласован, тест имитировать нельзя |
//! | C3       | [уточнить у Оператора] — ожидаемые ошибки сброса не заданы             |
//! | C4       | [уточнить у Оператора] — проверяемые AC будут сформулированы после уточнения |
//! | C5       | Тестируется здесь и в `acceptance_d6c456e7_reset_pending.rs` / `tests/reset.rs` |
//!
//! Файл дополняет `tests/acceptance_d6c456e7_reset_pending.rs` (там закреплены: маркировка
//! черновика в README, отсутствие CLI-интерфейса, ограниченность точек входа, неизменность
//! подтверждённого ядра) и НЕ дублирует его. Здесь проверяются оставшиеся проверяемые
//! границы черновика C5:
//!
//! 1. `acceptance_c5_reset_is_local_to_session_no_global_state` — сброс односторонний:
//!    другие экземпляры `Calculator` и свободные функции API не затронуты (черновик README
//!    определяет объект сброса как состояние КОНКРЕТНОЙ сессии; скрытое глобальное состояние
//!    было бы расширением неподтверждённого контракта);
//! 2. `acceptance_c5_readme_draft_snippet_matches_code` — пример из секции «Сброс состояния»
//!    сходится с реализацией (черновик задокументирован не «в пустоту»);
//! 3. `acceptance_c5_cli_reads_reset_words_as_legacy_expressions` — слова «reset» и
//!    синонимы трактуются CLI как прежние ошибочные выражения (`InvalidNumber`, код 3),
//!    а не как новая команда/подсказка: семантика неподтверждённого интерфейса не «протаскивается»;
//! 4. `acceptance_c5_core_api_snapshot_stable_across_resets` — снимки исходов ядра
//!    (`evaluate`/`tokenize`) до и после черновых сбросов идентичны.
//!
//! Пункты C1–C4 сознательно НЕ покрыты тестами: их содержание — «уточнить у Оператором»,
//! любая проверка поведения сброса до HITL#1 была бы имитацией критерия. Подтверждённое
//! поведение ядра закреплено в других файлах и здесь не ослабляется.

use std::path::Path;
use std::process::Command;

use calk::{evaluate, tokenize, CalcError, Calculator, Token};

// ---------------------------------------------------------------------------
// Хелперы
// ---------------------------------------------------------------------------

/// Запускает бинар `calk` с аргументами: (stdout, stderr, код возврата).
fn run(args: &[&str]) -> (String, String, i32) {
    let output = Command::new(env!("CARGO_BIN_EXE_calk"))
        .args(args)
        .output()
        .expect("не удалось запустить бинар calk");
    (
        String::from_utf8_lossy(&output.stdout).trim().to_owned(),
        String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        output.status.code().unwrap_or(-1),
    )
}

/// Текст секции README, заголовок которой содержит `heading` (до следующего `## `).
fn readme_section(markdown: &str, heading: &str) -> String {
    let mut section = Vec::new();
    let mut inside = false;
    for line in markdown.lines() {
        if line.trim_start().starts_with("## ") {
            if inside {
                break;
            }
            inside = line.contains(heading);
        }
        if inside {
            section.push(line);
        }
    }
    assert!(inside, "в README нет секции с заголовком, содержащим «{heading}»");
    section.join("\n")
}

/// Стабильное текстовое представление исхода `evaluate` (для снимков «до/после»).
fn outcome(expression: &str) -> String {
    match evaluate(expression) {
        Ok(value) => format!("Ok({value})"),
        Err(error) => format!("Err({error:?})"),
    }
}

// ---------------------------------------------------------------------------
// C5-5: сброс локален для сессии — глобального/скрытого состояния нет
// ---------------------------------------------------------------------------

/// C5: `Calculator::reset` очищает только состояние вызвавшей сессии. Другие экземпляры,
/// свободная функция [`calk::evaluate`] и последующие вычисления сброшенной сессии ведут себя
/// так, как задокументировано черновиком; скрытое глобальное состояние (общий «последний
/// результат» на все сессии) нарушило бы неподтверждённый контракт и считается дефектом.
#[test]
fn acceptance_c5_reset_is_local_to_session_no_global_state() {
    let mut first = Calculator::new();
    let mut second = Calculator::new();

    assert_eq!(first.evaluate("2 ^ 10"), Ok(1024));
    assert_eq!(first.evaluate("5 % 2"), Ok(1));
    assert_eq!(second.evaluate("40 + 2"), Ok(42));
    assert_eq!(first.history(), &[1024, 1][..]);
    assert_eq!(second.history(), &[42][..]);

    assert!(first.reset(), "сброс непустой черновой сессии — true");

    // 1) другая живая сессия не затронута.
    assert_eq!(second.last_result(), Some(42), "чужая сессия потеряла last_result");
    assert_eq!(second.history(), &[42][..], "чужая сессия потеряла историю");

    // 2) сброшенная сессия эквивалентна свежей и пригодна к повторному использованию.
    assert!(first.is_empty());
    assert_eq!(first, Calculator::default());
    assert_eq!(first.evaluate("1 + 1"), Ok(2));
    assert_eq!(first.history(), &[2][..], "история после сброса начинается заново");

    // 3) свободный API не знает про состояние сессий.
    assert_eq!(evaluate("2 ^ 10"), Ok(1024), "черновой сброс повлиял на calk::evaluate");

    // 4) повторный сброс первой сессии по-прежнему локален.
    let mut third = Calculator::new();
    assert_eq!(third.evaluate("7"), Ok(7));
    assert!(first.reset());
    assert_eq!(third.last_result(), Some(7));
    assert_eq!(third.history(), &[7][..]);
    assert_eq!(second.history(), &[42][..]);
}

// ---------------------------------------------------------------------------
// C5-6: пример из черновой секции README сходится с кодом
// ---------------------------------------------------------------------------

/// C5: последовательность из секции «Сброс состояния (черновик KAS-D6C456E7)» воспроизводится
/// публичным API с теми же исходами, что заявлено в комментариях README
/// (`Ok(1024)`, `история: [1024]`, `true` при сбросе непустого, `false` — no-op).
#[test]
fn acceptance_c5_readme_draft_snippet_matches_code() {
    let readme = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("README.md"))
        .expect("не удалось прочитать README.md");
    let section = readme_section(&readme, "Сброс состояния");

    // сам пример присутствует в черновой секции;
    // em dash и кавычки не проверяем — только смысловые маркеры исходов.
    for marker in ["2 ^ 10", "Ok(1024)", "[1024]", "calc.reset()", "is_empty()"] {
        assert!(
            section.contains(marker),
            "в секции «Сброс состояния» нет фрагмента примера «{marker}»"
        );
    }

    // воспроизведение примера ровно в том порядке, что в README:
    let mut calc = Calculator::new();
    assert_eq!(calc.evaluate("2 ^ 10"), Ok(1024), "README: «Ok(1024)»");
    assert_eq!(calc.history(), &[1024][..], "README: «история: [1024]»");
    assert!(calc.reset(), "README: «true — сброшено непустое состояние»");
    assert!(calc.is_empty(), "README: «assert!(calc.is_empty())»");
    assert!(!calc.reset(), "README: «false — уже пусто, no-op»");
    assert_eq!(calc, Calculator::default(), "no-op сброса не оставил следов в состоянии");
}

// ---------------------------------------------------------------------------
// C5-7: CLI трактует «сбросовые» слова как прежние ошибочные выражения
// ---------------------------------------------------------------------------

/// C5: неподтверждённый интерфейс сброса не «протаскивается» семантикой: CLI обязан видеть
/// в словах reset/CLEAR/-r обычное битое выражение — прежний класс `InvalidNumber`
/// (код 3, сообщение «невалидное число: …»), пустой stdout. Появление кода 0, «подсказки»
/// или нового класса ошибки означало бы реализацию внешнего интерфейса до решения Оператора.
#[test]
fn acceptance_c5_cli_reads_reset_words_as_legacy_expressions() {
    let reference = CalcError::InvalidNumber("a".to_owned()); // legacy-эталон: calk "a"
    assert_eq!(reference.exit_code(), 3, "эталонный код InvalidNumber зафиксирован (README)");

    for word in [
        "reset",
        "Reset",
        "RESET",
        "clear",
        "CLEAR",
        "session reset",
        "0 reset",
        "--reset",
        "-r",
    ] {
        // тот же исход через библиотеку — класс «невалидное число», а не новый вариант ошибки.
        let error = match evaluate(word) {
            Err(error) => error,
            Ok(value) => panic!("для {word:?} ожидалась ошибка, получено {value}"),
        };
        assert!(
            matches!(error, CalcError::InvalidNumber(_)),
            "для {word:?} ожидался legacy-класс InvalidNumber, получено {error:?}"
        );
        assert_eq!(error.exit_code(), 3, "для {word:?}");

        // экран CLI совпадает с библиотечным контрактом: код, пустой stdout, прежний текст.
        let (stdout, stderr, code) = run(&[word]);
        assert_eq!(stdout, "", "для {word:?} вывод результата на «слово-команду» запрещён");
        assert_eq!(code, i32::from(error.exit_code()), "код CLI для {word:?}, stderr: {stderr}");
        assert_eq!(
            stderr,
            format!("calk: {error}"),
            "для {word:?} сообщение должно быть прежним (не подсказка новой команды)"
        );
        assert!(
            stderr.contains("невалидное число"),
            "для {word:?} ожидался legacy-текст ошибки, получено {stderr:?}"
        );
    }
}

// ---------------------------------------------------------------------------
// C5-8: снимки подтверждённого ядра не «плывут» от вызовов черновой reset
// ---------------------------------------------------------------------------

const SNAPSHOT_EXPRESSIONS: &[&str] = &[
    "5 % 2",
    "2 ^ 3",
    "1_000 + 1",
    "2**10",
    "2 ^ 3 ^ 2",
    "1 + 2 * 3 ^ 2 % 5",
    "0 % 7",
    "(-2) ^ 3",
    "7 % 0",
    "5 ^ -1",
    "2 ^ 1000",
    "1.5",
    "_1",
    "1__000",
    "2**",
    "(1 + 2",
    "",
    "   ",
];

/// C5: после многократных вызовов черновой `Calculator::reset` исходы публичного ядра
/// (`evaluate`, `tokenize`) побайтово равны снимку «до» — черновик не вносит скрытых
/// побочных эффектов в подтверждённое поведение (дополняет статическую проверку C5-4,
/// где ядро не использовалось после сброса).
#[test]
fn acceptance_c5_core_api_snapshot_stable_across_resets() {
    let before: Vec<String> = SNAPSHOT_EXPRESSIONS.iter().map(|e| outcome(e)).collect();
    let tokens_before = tokenize("2**10").expect("лексер accepting 2**10");

    // нагружаем черновой сброс: непустые/пустые сессии, повторные вызовы, несколько инстансов;
    // ошибка вычисления не меняет состояние, сброс идемпотентен (черновые инварианты).
    let mut busy = Calculator::new();
    busy.evaluate("2 ^ 10").unwrap();
    assert!(busy.evaluate("7 % 0").is_err());
    assert!(busy.reset());

    let mut fresh = Calculator::new();
    assert!(!fresh.reset(), "сброс пустой сессии — no-op без ошибки");
    assert!(!busy.reset(), "повторный сброс — no-op без ошибки");
    assert_eq!(busy.evaluate("5 % 2"), Ok(1), "сессия жива после сброса");
    busy.reset();

    // свободный API после серии сбросов даёт тот же снимок, что и до них.
    let after: Vec<String> = SNAPSHOT_EXPRESSIONS.iter().map(|e| outcome(e)).collect();
    assert_eq!(before, after, "исходы ядра изменились после черновых сбросов");

    let tokens_after = tokenize("2**10").expect("лексер стабилен");
    assert_eq!(tokens_before, tokens_after, "поток токенов изменился после сбросов");
    assert_eq!(
        tokens_after,
        vec![Token::Number(2), Token::StarStar, Token::Number(10)],
        "лексема `**` разошлась с зафиксированным контрактом"
    );
}
