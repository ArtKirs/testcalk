//! Приёмочные интеграционные тесты KAS-1D4E23E7 (`calk`: операторы `%` и `^`).
//!
//! Каждый пункт секции «Критерии приёмки» ТЗ закреплён тестом(ами) с префиксом
//! `criterion_NN`. Проверяются публичный API crate (`calk::evaluate`, `calk::apply`,
//! `calk::parse`, `calk::tokenize`, `calk::CalcError`) и контракт бинаря `calk`
//! (stdout/stderr/код возврата), а также консистентность `README.md` с кодом.
//!
//! См. также `tests/operators.rs` — контрактные примеры ТЗ и CLI-коды ошибок.

use std::path::{Path, PathBuf};
use std::process::Command;

use calk::{apply, evaluate, parse, tokenize, BinOp, CalcError, Expr, Token, USAGE_EXIT_CODE};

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

/// Абсолютный путь к файлу внутри пакета (интеграционные тесты идут от корня пакета).
fn manifest_path(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(relative)
}

/// Содержимое файла пакета; паника с понятным текстом, если файла нет.
fn read_manifest_file(relative: &str) -> String {
    std::fs::read_to_string(manifest_path(relative))
        .unwrap_or_else(|error| panic!("не удалось прочитать {relative}: {error}"))
}

/// Все `.rs` файлы библиотечных/бинарных модулей (`src/`) — для проверки наличия unit-тестов.
fn source_files() -> Vec<PathBuf> {
    fn walk(directory: &Path, out: &mut Vec<PathBuf>) {
        let entries = std::fs::read_dir(directory).unwrap_or_else(|error| {
            panic!("не удалось прочитать каталог {directory:?}: {error}")
        });
        for entry in entries {
            let path = entry.expect("запись каталога src/").path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().and_then(|value| value.to_str()) == Some("rs") {
                out.push(path);
            }
        }
    }

    let mut files = Vec::new();
    walk(&manifest_path("src"), &mut files);
    assert!(!files.is_empty(), "в src/ нет исходников");
    files
}

/// Тела всех `#[test]`-функций из `src/` (текст от атрибута до следующего атрибута/конца файла).
///
/// Используется только для метрик приёмки: «unit-тесты добавлены/не сломаны» —
/// зелёность самих unit-тестов обеспечивает запуск `cargo test`.
fn unit_test_bodies() -> Vec<String> {
    let mut bodies = Vec::new();
    for file in source_files() {
        let source = std::fs::read_to_string(&file)
            .unwrap_or_else(|error| panic!("не удалось прочитать {file:?}: {error}"));
        let mut haystack = source.as_str();
        while let Some(position) = haystack.find("#[test]") {
            let after = &haystack[position + "#[test]".len()..];
            let end = after.find("#[test]").unwrap_or(after.len());
            bodies.push(after[..end].to_owned());
            haystack = after;
        }
    }
    bodies
}

/// Сколько unit-тестов упоминают хотя бы один из маркеров.
fn tests_mentoring(markers: &[&str]) -> usize {
    unit_test_bodies()
        .iter()
        .filter(|body| markers.iter().any(|marker| body.contains(marker)))
        .count()
}

/// Строки markdown-таблиц: вектор ячеек для каждой строки, начинающейся с `|`.
fn table_rows(markdown: &str) -> Vec<Vec<String>> {
    markdown
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with('|'))
        .map(|line| {
            line.trim_matches('|')
                .split('|')
                .map(|cell| cell.trim().to_owned())
                .collect::<Vec<String>>()
        })
        .filter(|cells: &Vec<String>| {
            // отсекаем строку-разделитель вида | --- | --- |
            !cells.iter().all(|cell| cell.is_empty() || cell.starts_with('-'))
        })
        .collect()
}

/// Ячейка без markdown-акцентов (только обратные кавычки): `` `%` `` → `%`.
fn plain(cell: &str) -> String {
    cell.replace('`', "").trim().to_owned()
}

/// Первая непрерывная последовательность цифр в тексте (для колонок «приоритет»/«код»).
fn first_number(text: &str) -> Option<u8> {
    text.chars()
        .skip_while(|character| !character.is_ascii_digit())
        .take_while(|character| character.is_ascii_digit())
        .collect::<String>()
        .parse::<u8>()
        .ok()
}

/// Строка таблицы операторов для символа (`%`, `^`, …): первая колонка равна символу.
fn operator_row(markdown: &str, symbol: &str) -> Vec<String> {
    table_rows(markdown)
        .into_iter()
        .filter(|cells| cells.len() >= 4)
        .find(|cells| cells.first().is_some_and(|name| plain(name) == symbol))
        .unwrap_or_else(|| panic!("в README нет строки таблицы операторов для «{symbol}»"))
}

/// Выражение обязано завершиться ошибкой — иначе паника с контекстом; возвращает ошибку.
fn expect_error(expression: &str) -> CalcError {
    match evaluate(expression) {
        Err(error) => error,
        Ok(value) => panic!("ожидалась ошибка для {expression:?}, получено {value}"),
    }
}

// ---------------------------------------------------------------------------
// Самопроверка хелперов: приёмочные тесты не должны быть «пустыми»
// ---------------------------------------------------------------------------

/// Хелперы разбирают синтетический markdown и корректно считают приоритеты/коды.
#[test]
fn helpers_parse_tables_and_numbers() {
    let synthetic = "
| Оператор | Описание | Тип / арность                   | Приоритет   | Ограничения              | Ошибки                |
| -------- | -------- | ------------------------------- | ----------- | ------------------------ | --------------------- |
| `%`      | остаток  | бинарный, арность 2             | 2           | делитель ≠ 0             | `RemainderByZero` (6) |
| `^`      | степень  | бинарный, арность 2, правоассоциативный | 3 (выше `%`) | показатель неотрицательный | `NegativeExponent` (7) |
| 6        | `RemainderByZero` | остаток `%` на ноль | `остаток от деления на ноль` |
";
    assert_eq!(plain("`^`"), "^");
    assert_eq!(operator_row(synthetic, "%")[3], "2");
    assert_eq!(operator_row(synthetic, "^")[3], "3 (выше `%`)");
    assert_eq!(first_number("3 (выше `%`)"), Some(3));
    assert_eq!(first_number("наивысший"), None);
    assert_eq!(
        first_number("i64 (8)"),
        Some(64),
        "берётся первая последовательность цифр"
    );
    assert_eq!(first_number("бинарный, арность 2"), Some(2));
    // строки-разделители и текст вне таблиц не считаются строками таблицы
    assert!(table_rows(synthetic).iter().all(|cells| !cells[0].starts_with('-')));
    assert_eq!(table_rows("текст | внутри | строки").len(), 0);
    // README действительно содержит разбираемые таблицы — проверки доков не «пустые»
    assert!(!table_rows(&read_manifest_file("README.md")).is_empty());
}

/// Если нужной строки в таблице нет — тест обязан упасть, а не пройти «в пустоту».
#[test]
#[should_panic(expected = "нет строки таблицы операторов")]
fn helpers_panic_when_readme_row_is_missing() {
    let readme = "| Оператор | Описание | Тип / арность | Приоритет |\n\
                  | `%` | остаток | бинарный, арность 2 | 2 |";
    operator_row(readme, "^");
}

/// Если выражение оказалось валидным, а ожидалась ошибка — паника с контекстом.
#[test]
#[should_panic(expected = "ожидалась ошибка")]
fn helpers_panic_when_error_is_expected_but_expression_is_valid() {
    expect_error("5 % 2");
}

// ---------------------------------------------------------------------------
// Критерий 1: `calk` корректно вычисляет выражения с `%` для валидных целых чисел
// ---------------------------------------------------------------------------

/// Контрактные примеры ТЗ и базовая арифметика остатка через [`calk::evaluate`].
#[test]
fn criterion_01_remainder_valid_expressions() {
    assert_eq!(evaluate("5 % 2"), Ok(1), "пример из ТЗ: 5 % 2 → 1");
    assert_eq!(evaluate("7 % 3"), Ok(1));
    assert_eq!(evaluate("8 % 4"), Ok(0));
    assert_eq!(evaluate("100 % 7"), Ok(2));
    assert_eq!(evaluate("(10 - 3) % 5"), Ok(2));
    assert_eq!(evaluate("5 % 5"), Ok(0));
    assert_eq!(evaluate("1 % 2"), Ok(1));
}

/// Зафиксированная семантика: остаток усечён к нулю, знак — как у делимого.
#[test]
fn criterion_01_remainder_semantics_for_negative_operands() {
    assert_eq!(evaluate("7 % -2"), Ok(1));
    assert_eq!(evaluate("-7 % 2"), Ok(-1));
    assert_eq!(evaluate("-7 % -2"), Ok(-1));
    assert_eq!(evaluate("-1 % 3"), Ok(-1));

    for lhs in -40i64..=40 {
        for rhs in -40i64..=40 {
            if rhs == 0 {
                continue;
            }
            let expected = lhs - rhs * (lhs / rhs); // trunc(a / b)
            assert_eq!(
                apply(lhs, BinOp::Rem, rhs),
                Ok(expected),
                "для {lhs} % {rhs}"
            );
            assert_eq!(
                evaluate(&format!("{lhs} % {rhs}")),
                Ok(expected),
                "для {lhs} % {rhs} через evaluate"
            );
        }
    }
}

/// `%` — часть публичного API: лексема, узел AST, вычисление дерева.
#[test]
fn criterion_01_remainder_through_public_api_layers() {
    assert_eq!(
        tokenize("5 % 2").unwrap(),
        vec![Token::Number(5), Token::Percent, Token::Number(2)]
    );
    assert_eq!(
        parse("5 % 2").unwrap(),
        Expr::Binary {
            left: Box::new(Expr::Number(5)),
            op: BinOp::Rem,
            right: Box::new(Expr::Number(2)),
        }
    );
    assert_eq!(BinOp::Rem.symbol(), "%");
    assert_eq!(BinOp::Rem.arity(), 2);
}

/// Экран CLI: корректный целочисленный результат в `stdout`, код возврата `0`.
#[test]
fn criterion_01_remainder_valid_expressions_via_cli() {
    for (expression, expected) in [
        ("5 % 2", "1"),
        ("7 % -2", "1"),
        ("-7 % 2", "-1"),
        ("100 % 7", "2"),
        ("2 + 3 % 2", "3"),
    ] {
        let (stdout, stderr, code) = run(&[expression]);
        assert_eq!(code, 0, "для {expression:?}, stderr: {stderr}");
        assert_eq!(stdout, expected, "для {expression:?}");
        assert_eq!(stderr, "", "для {expression:?}");
    }
}

// ---------------------------------------------------------------------------
// Критерий 2: `calk` корректно вычисляет выражения с `^` (неотрицательный показатель)
// ---------------------------------------------------------------------------

/// Контрактные примеры ТЗ для возведения в степень.
#[test]
fn criterion_02_power_valid_expressions() {
    assert_eq!(evaluate("2 ^ 3"), Ok(8), "пример из ТЗ: 2 ^ 3 → 8");
    assert_eq!(evaluate("0 ^ 5"), Ok(0), "пример из ТЗ: 0 ^ 5 → 0");
    assert_eq!(evaluate("5 ^ 0"), Ok(1), "пример из ТЗ: 5 ^ 0 → 1");
    assert_eq!(evaluate("2^10"), Ok(1024), "пробелы необязательны");
    assert_eq!(evaluate("0 ^ 1"), Ok(0));
    assert_eq!(evaluate("0 ^ 2"), Ok(0));
    assert_eq!(evaluate("3 ^ 1"), Ok(3));
    assert_eq!(evaluate("10 ^ 9"), Ok(1_000_000_000));
    assert_eq!(evaluate("2 ^ 62"), Ok(4_611_686_018_427_387_904));
    assert_eq!(evaluate("2 ^ 2 ^ 2"), Ok(16));
    assert_eq!(evaluate("2 ^ 3 ^ 2"), Ok(512), "правоассоциативность");
}

/// Конвенция ТЗ (подлежит подтверждению Оператором, зафиксирована кодом и README): `0 ^ 0 == 1`.
#[test]
fn criterion_02_zero_to_the_zero_follows_documented_convention() {
    assert_eq!(evaluate("0 ^ 0"), Ok(1));
}

/// `^` эквивалентен `i64::checked_pow`: там, где арифметика не влезает в `i64`, —
/// `Overflow`, паники нет.
#[test]
fn criterion_02_power_matches_checked_pow_semantics() {
    for base in -12i64..=12 {
        for exponent in 0u32..=8 {
            let expected = base.checked_pow(exponent);
            let result = apply(base, BinOp::Pow, i64::from(exponent));
            match expected {
                Some(value) => assert_eq!(result, Ok(value), "для {base} ^ {exponent}"),
                None => assert_eq!(result, Err(CalcError::Overflow), "для {base} ^ {exponent}"),
            }
        }
    }
}

/// Приоритет и ассоциативность из ТЗ: `^` выше `* / %`, `%` на уровне `* /`.
#[test]
fn criterion_02_precedence_and_associativity() {
    assert!(BinOp::Pow.precedence() > BinOp::Mul.precedence());
    assert!(BinOp::Pow.precedence() > BinOp::Div.precedence());
    assert!(BinOp::Pow.precedence() > BinOp::Rem.precedence());
    assert_eq!(BinOp::Rem.precedence(), BinOp::Mul.precedence());
    assert_eq!(BinOp::Rem.precedence(), BinOp::Div.precedence());
    assert!(BinOp::Pow.is_right_associative());
    assert!(!BinOp::Rem.is_right_associative());

    assert_eq!(evaluate("2 + 3 % 2"), Ok(3));
    assert_eq!(evaluate("2 * 3 % 4"), Ok(2));
    assert_eq!(evaluate("2 ^ 2 % 3"), Ok(1));
    assert_eq!(evaluate("2 % 3 ^ 2"), Ok(2));
    assert_eq!(evaluate("1 + 2 * 3 ^ 2 % 5"), Ok(4));
    assert_eq!(evaluate("(5 % 3) ^ 3 + 1"), Ok(9));
    assert_eq!(evaluate("2 ^ (1 + 2)"), Ok(8));
    // Унарный минус связывается слабее `^`: -2 ^ 2 == -(2 ^ 2).
    assert_eq!(evaluate("-2 ^ 2"), Ok(-4));
    assert_eq!(evaluate("(-2) ^ 3"), Ok(-8));
}

/// Экран CLI: результаты `^` видны в `stdout` корректными целыми числами.
#[test]
fn criterion_02_power_valid_expressions_via_cli() {
    for (expression, expected) in [
        ("2 ^ 3", "8"),
        ("0 ^ 5", "0"),
        ("5 ^ 0", "1"),
        ("(-2) ^ 3", "-8"),
        ("2 ^ 3 ^ 2", "512"),
    ] {
        let (stdout, stderr, code) = run(&[expression]);
        assert_eq!(code, 0, "для {expression:?}, stderr: {stderr}");
        assert_eq!(stdout, expected, "для {expression:?}");
        assert_eq!(stderr, "", "для {expression:?}");
    }
}

// ---------------------------------------------------------------------------
// Критерий 3: отрицательный показатель `^` → ошибка с ненулевым кодом возврата
// ---------------------------------------------------------------------------

#[test]
fn criterion_03_negative_exponent_is_error_with_non_zero_exit_code() {
    for (expression, exponent) in [
        ("5 ^ -1", -1),
        ("0 ^ -1", -1),
        ("2 ^ -3", -3),
        ("(-2) ^ -1", -1),
        ("2 ^ (0 - 2)", -2),
        ("1 + 2 ^ -1", -1),
    ] {
        let error = expect_error(expression);
        assert_eq!(error, CalcError::NegativeExponent(exponent), "для {expression:?}");
        assert_ne!(error.exit_code(), 0, "нулевой код возврата у {error}");
        assert_eq!(
            error.to_string(),
            format!("отрицательный показатель степени: {exponent}"),
            "для {expression:?}"
        );
    }
}

/// Экран CLI: понятное сообщение в `stderr`, ненулевой код, пустой `stdout`.
#[test]
fn criterion_03_negative_exponent_cli_contract() {
    for expression in ["5 ^ -1", "0 ^ -1", "2 ^ -3"] {
        let (stdout, stderr, code) = run(&[expression]);
        let error = expect_error(expression);
        assert_eq!(stdout, "", "для {expression:?}");
        assert_ne!(code, 0, "для {expression:?}");
        assert_eq!(code, i32::from(error.exit_code()), "для {expression:?}");
        assert!(stderr.contains("отрицательный показатель"), "stderr: {stderr}");
    }
}

/// Вещественный показатель (`2 ^ 0.5`) остаётся ошибкой невалидного числа, а не «тихим» результатом.
#[test]
fn criterion_03_real_exponent_stays_invalid_number() {
    assert!(matches!(
        evaluate("2 ^ 0.5"),
        Err(CalcError::InvalidNumber(_))
    ));
    assert_ne!(CalcError::InvalidNumber("0.5".to_owned()).exit_code(), 0);
}

// ---------------------------------------------------------------------------
// Критерий 4: остаток от деления на ноль → ошибка с ненулевым кодом возврата
// ---------------------------------------------------------------------------

#[test]
fn criterion_04_remainder_by_zero_is_error_with_non_zero_exit_code() {
    for expression in ["7 % 0", "5 % 0", "0 % 0", "-5 % 0", "1 % (4 - 4)", "2 + 3 % 0"] {
        let error = expect_error(expression);
        assert_eq!(error, CalcError::RemainderByZero, "для {expression:?}");
        assert_ne!(error.exit_code(), 0, "нулевой код возврата у {error}");
    }
}

/// Экран CLI: `% 0` отличается от `/ 0` и текстом, и кодом — маскировки ошибки нет.
#[test]
fn criterion_04_remainder_by_zero_cli_contract() {
    let (stdout, stderr, code) = run(&["7 % 0"]);
    assert_eq!(stdout, "");
    assert_ne!(code, 0);
    assert!(stderr.contains("остаток от деления на ноль"), "stderr: {stderr}");

    let division = run(&["7 / 0"]);
    assert_ne!(division.2, 0);
    assert_ne!(code, division.2, "коды «% 0» и «/ 0» должны различаться");
    assert_ne!(stderr, division.1, "тексты «% 0» и «/ 0» должны различаться");
}

/// Нулевой делитель, вычисленный из выражения, тоже ошибка (нет «обходных правил» для нуля).
#[test]
fn criterion_04_remainder_by_computed_zero() {
    assert_eq!(evaluate("9 % (3 - 3)"), Err(CalcError::RemainderByZero));
    assert_eq!(evaluate("9 % (0 * 5)"), Err(CalcError::RemainderByZero));
    assert_eq!(apply(9, BinOp::Rem, 0), Err(CalcError::RemainderByZero));
}

// ---------------------------------------------------------------------------
// Критерий 5: `0 % n` при `n != 0` возвращает `0`
// ---------------------------------------------------------------------------

#[test]
fn criterion_05_zero_dividend_remainder_is_zero() {
    for divisor in -64i64..=64 {
        if divisor == 0 {
            continue;
        }
        assert_eq!(
            evaluate(&format!("0 % {divisor}")),
            Ok(0),
            "для 0 % {divisor}"
        );
        assert_eq!(apply(0, BinOp::Rem, divisor), Ok(0), "для apply(0, %, {divisor})");
    }

    for expression in ["0 % 1", "0 % -1", "-0 % 1", "0 % 7", "(0) % (3 - 10)", "0 % (0 - 4)"] {
        assert_eq!(evaluate(expression), Ok(0), "для {expression:?}");
    }
}

/// Экран CLI: нулевой остаток — успех (код `0`), а не ошибка.
#[test]
fn criterion_05_zero_dividend_cli_reports_success() {
    for (expression, expected) in [("0 % 7", "0"), ("0 % -1", "0"), ("-0 % 1", "0")] {
        let (stdout, stderr, code) = run(&[expression]);
        assert_eq!(code, 0, "для {expression:?}, stderr: {stderr}");
        assert_eq!(stdout, expected, "для {expression:?}");
        assert_eq!(stderr, "", "для {expression:?}");
    }
}

// ---------------------------------------------------------------------------
// Критерий 6: существующие unit-тесты для пустой схемы и невалидных чисел не сломаны
// ---------------------------------------------------------------------------

/// Поведение legacy-ошибок сохранено: те же классы, те же коды, те же тексты.
#[test]
fn criterion_06_legacy_empty_and_invalid_number_behaviour_is_preserved() {
    for expression in ["", "   ", "\t\n"] {
        assert_eq!(evaluate(expression), Err(CalcError::EmptyExpression), "для {expression:?}");
        assert_eq!(parse(expression), Err(CalcError::EmptyExpression), "для {expression:?}");
    }
    assert_eq!(CalcError::EmptyExpression.exit_code(), 2);
    assert_eq!(CalcError::EmptyExpression.to_string(), "пустое выражение");

    for expression in [
        "1.5",
        "3.0",
        "a",
        "12x",
        "1.",
        "99999999999999999999",
        "-9223372036854775808",
    ] {
        let error = expect_error(expression);
        assert!(
            matches!(error, CalcError::InvalidNumber(_)),
            "для {expression:?} получено {error:?}"
        );
    }
    assert_eq!(CalcError::InvalidNumber("1.5".to_owned()).exit_code(), 3);
    assert_eq!(
        CalcError::InvalidNumber("1.5".to_owned()).to_string(),
        "невалидное число: «1.5»"
    );

    // невалидные числа в выражениях с новыми операторами дают ту же legacy-ошибку
    for expression in ["1.5 ^ 2", "3.0 % 2", "a ^ b", "b % 2"] {
        assert!(
            matches!(evaluate(expression), Err(CalcError::InvalidNumber(_))),
            "для {expression:?} получено {:?}",
            evaluate(expression)
        );
    }
}

/// Unit-тесты на пустую схему и невалидные числа остались в `src/` (и зелёные при `cargo test`).
#[test]
fn criterion_06_legacy_unit_tests_are_still_present() {
    assert!(
        tests_mentoring(&["EmptyExpression"]) >= 1,
        "в src/ не найдено unit-тестов на пустую схему"
    );
    assert!(
        tests_mentoring(&["InvalidNumber"]) >= 1,
        "в src/ не найдено unit-тестов на невалидные числа"
    );
}

/// Незавершённые/синтаксически битые выражения с `%` и `^` — ошибки с ненулевым кодом.
#[test]
fn criterion_06_incomplete_expressions_with_new_operators_fail() {
    for expression in [
        "%", "^", "0 %", "1 ^", "^ 2", "% 2", "2 ^ ^ 3", "(1 % 2", "1 % 2)", "1 % % 2",
    ] {
        let error = expect_error(expression);
        assert!(
            matches!(error, CalcError::Syntax(_)),
            "для {expression:?} получено {error:?}"
        );
        assert_ne!(error.exit_code(), 0, "для {expression:?}");
        assert_eq!(
            run(&[expression]).2,
            i32::from(error.exit_code()),
            "код возврата CLI для {expression:?}"
        );
    }
}

// ---------------------------------------------------------------------------
// Критерий 7: добавлены новые unit-тесты для всех основных случаев `%` и `^`
// ---------------------------------------------------------------------------

#[test]
fn criterion_07_unit_tests_cover_main_cases_of_new_operators() {
    let bodies = unit_test_bodies();
    assert!(!bodies.is_empty(), "в src/ нет unit-тестов");

    let covering = |markers: &[&str]| -> usize {
        bodies
            .iter()
            .filter(|body| markers.iter().any(|marker| body.contains(marker)))
            .count()
    };

    assert!(
        covering(&[BinOp::Rem.symbol()]) >= 4,
        "мало unit-тестов с оператором «%»"
    );
    assert!(
        covering(&[BinOp::Pow.symbol()]) >= 4,
        "мало unit-тестов с оператором «^»"
    );
    assert!(
        covering(&["RemainderByZero", "% 0"]) >= 1,
        "нет unit-теста на остаток от деления на ноль"
    );
    assert!(
        covering(&["NegativeExponent"]) >= 1,
        "нет unit-теста на отрицательный показатель степени"
    );
    assert!(
        covering(&["0 % "]) >= 1,
        "нет unit-теста на нулевой делимое для «%»"
    );
    assert!(covering(&["^ 0"]) >= 1, "нет unit-теста на показатель 0 для «^»");
    assert!(
        covering(&["0 ^ "]) >= 1,
        "нет unit-теста на нулевое основание для «^»"
    );
    assert!(
        covering(&["Overflow"]) >= 1,
        "нет unit-теста на переполнение i64"
    );
}

// ---------------------------------------------------------------------------
// Критерий 8: README содержит обновлённую таблицу операторов с `%` и `^`
// ---------------------------------------------------------------------------

#[test]
fn criterion_08_readme_operator_table_documents_new_operators() {
    let readme = read_manifest_file("README.md");

    let header = table_rows(&readme)
        .into_iter()
        .find(|cells| cells.first().is_some_and(|name| plain(name) == "Оператор"))
        .expect("в README нет таблицы операторов с заголовком «Оператор»");
    // требования ТЗ к колонкам: символ, описание, тип/арность, приоритет, ограничения, ошибки
    let joined = header.join(" ").to_lowercase();
    for requirement in ["арность", "приоритет", "ограничени", "ошибк"] {
        assert!(
            joined.contains(requirement),
            "шапка таблицы операторов не описывает «{requirement}»: {header:?}"
        );
    }

    for (symbol, description_marker) in [("%", "остаток"), ("^", "степен")] {
        let row = operator_row(&readme, symbol);
        assert!(row.len() >= 6, "строка «{symbol}» неполная: {row:?}");
        assert!(
            row.iter().any(|cell| cell.to_lowercase().contains(description_marker)),
            "в строке «{symbol}» нет описания: {row:?}"
        );
        assert!(
            row.iter().any(|cell| plain(cell).contains("арность 2")),
            "для «{symbol}» не зафиксирована арность 2: {row:?}"
        );
    }

    // ограничения и типичные ошибки новых операторов зафиксированы в тех же строках
    let remainder_row = operator_row(&readme, "%");
    assert!(
        remainder_row.iter().any(|cell| cell.contains("RemainderByZero")),
        "в строке «%» нет ошибки деления на ноль: {remainder_row:?}"
    );
    let power_row = operator_row(&readme, "^");
    assert!(
        power_row.iter().any(|cell| cell.contains("NegativeExponent")),
        "в строке «^» нет ошибки отрицательного показателя: {power_row:?}"
    );
    assert!(
        power_row
            .iter()
            .any(|cell| cell.to_lowercase().contains("неотрицательн")),
        "в строке «^» не зафиксировано ограничение на показатель: {power_row:?}"
    );
    assert!(
        power_row
            .iter()
            .any(|cell| cell.to_lowercase().contains("правоассоциатив")),
        "в README не зафиксирована правоассоциативность «^»: {power_row:?}"
    );
}

/// Числа приоритета в README совпадают с таблицей приоритетов в коде (`BinOp::precedence`).
#[test]
fn criterion_08_readme_precedence_matches_ast_table() {
    let readme = read_manifest_file("README.md");
    let documented_precedence = |symbol: &str| -> u8 {
        let row = operator_row(&readme, symbol);
        // колонка «Приоритет» — четвёртая (индекс 3)
        first_number(&row[3])
            .unwrap_or_else(|| panic!("в строке «{symbol}» нет приоритета: {row:?}"))
    };

    assert_eq!(documented_precedence("+"), BinOp::Add.precedence());
    assert_eq!(documented_precedence("-"), BinOp::Sub.precedence());
    assert_eq!(documented_precedence("*"), BinOp::Mul.precedence());
    assert_eq!(documented_precedence("/"), BinOp::Div.precedence());
    assert_eq!(documented_precedence("%"), BinOp::Rem.precedence());
    assert_eq!(documented_precedence("^"), BinOp::Pow.precedence());
    assert!(documented_precedence("^") > documented_precedence("%"));
    assert_eq!(documented_precedence("%"), documented_precedence("*"));
}

// ---------------------------------------------------------------------------
// Критерий 9: README описывает ошибки, связанные с новыми операторами
// ---------------------------------------------------------------------------

/// Коды возврата и тексты из README совпадают с контрактом `CalcError` (доки ↔ код).
#[test]
fn criterion_09_readme_documents_new_operator_errors() {
    let readme = read_manifest_file("README.md");

    let variants: &[(&str, CalcError)] = &[
        ("EmptyExpression", CalcError::EmptyExpression),
        ("InvalidNumber", CalcError::InvalidNumber("1.5".to_owned())),
        ("Syntax", CalcError::Syntax("проверка".to_owned())),
        ("DivisionByZero", CalcError::DivisionByZero),
        ("RemainderByZero", CalcError::RemainderByZero),
        ("NegativeExponent", CalcError::NegativeExponent(-1)),
        ("Overflow", CalcError::Overflow),
    ];

    let rows = table_rows(&readme);
    for (name, error) in variants {
        let code = error.exit_code().to_string();
        let row = rows
            .iter()
            .find(|cells| cells.len() >= 2 && cells[0] == code && cells[1].contains(name));
        assert!(
            row.is_some(),
            "в README нет строки ошибок для {name} с кодом {}",
            error.exit_code()
        );

        // человекочитаемая часть сообщения об ошибке обязана быть в документации
        let message = error.to_string();
        let stem = message.split(':').next().unwrap_or(&message).trim();
        assert!(
            !stem.is_empty() && readme.contains(stem),
            "в README не описано сообщение «{message}» ({name})"
        );
    }

    // новые операторы: конкретные ошибочные выражения из ТЗ задокументированы
    for marker in ["7 % 0", "5 % 0", "0 % 0", "5 ^ -1", "0 ^ -1"] {
        assert!(readme.contains(marker), "в README нет примера ошибки «{marker}»");
    }
    assert!(readme.contains("% 0"), "в README нет раздела об ошибке «% 0»");
    assert!(
        readme.contains("2 ^ 1000"),
        "в README не описано поведение при переполнении «^»"
    );
}

// ---------------------------------------------------------------------------
// Критерий 10: поведение и синтаксис существующих выражений не изменился
// ---------------------------------------------------------------------------

#[test]
fn criterion_10_existing_operators_and_syntax_unchanged() {
    assert_eq!(evaluate("1 + 2"), Ok(3));
    assert_eq!(evaluate("10 - 4"), Ok(6));
    assert_eq!(evaluate("3 * 4"), Ok(12));
    assert_eq!(evaluate("9 / 4"), Ok(2));
    assert_eq!(evaluate("7 / 2"), Ok(3));
    assert_eq!(evaluate("-7 / 2"), Ok(-3), "деление усечено к нулю");
    assert_eq!(evaluate("2 + 3 * 4"), Ok(14));
    assert_eq!(evaluate("(2 + 3) * 4"), Ok(20));
    assert_eq!(evaluate("10 - 2 - 3"), Ok(5), "вычитание левоассоциативно");
    assert_eq!(evaluate("100 / 5 / 2"), Ok(10), "деление левоассоциативно");
    assert_eq!(evaluate("+5 * -2"), Ok(-10), "унарные +/- сохранены");
    assert_eq!(evaluate("(((7)))"), Ok(7), "вложенные скобки сохранены");
    assert_eq!(evaluate(" 6 / (2 * 3) "), Ok(1));
    assert_eq!(evaluate("7\t+\n8"), Ok(15), "пробельные символы игнорируются");
    assert_eq!(evaluate("99 % 12"), Ok(3));
    assert_eq!(evaluate("9223372036854775807"), Ok(i64::MAX));
    assert_eq!(evaluate("6 / 0"), Err(CalcError::DivisionByZero));
}

/// Синтаксис старых выражений не «поплыл»: `%`/`^` не ломают разбор и старые сообщения.
#[test]
fn criterion_10_existing_cli_contract_unchanged() {
    let (stdout, stderr, code) = run(&["1 + 2 * 3"]);
    assert_eq!((stdout.as_str(), stderr.as_str(), code), ("7", "", 0));

    let (stdout, stderr, code) = run(&["6 / 0"]);
    assert_eq!(stdout, "");
    assert_eq!(stderr, format!("calk: {}", CalcError::DivisionByZero));
    assert_eq!(code, i32::from(CalcError::DivisionByZero.exit_code()));

    let (_, stderr, code) = run(&[""]);
    assert_eq!(stderr, format!("calk: {}", CalcError::EmptyExpression));
    assert_ne!(code, 0);

    let (_, stderr, code) = run(&[]);
    assert_eq!(code, i32::from(USAGE_EXIT_CODE));
    assert!(stderr.contains("usage"), "stderr: {stderr}");

    let (_, stderr, code) = run(&["1.5"]);
    assert_eq!(code, i32::from(CalcError::InvalidNumber("1.5".to_owned()).exit_code()));
    assert!(stderr.contains("невалидное число"), "stderr: {stderr}");
}

/// Старые классы ошибок не смешались с новыми: коды различны и ненулевые.
#[test]
fn criterion_10_error_classes_stay_distinct() {
    let codes = [
        CalcError::EmptyExpression.exit_code(),
        CalcError::InvalidNumber("a".to_owned()).exit_code(),
        CalcError::Syntax("x".to_owned()).exit_code(),
        CalcError::DivisionByZero.exit_code(),
        CalcError::RemainderByZero.exit_code(),
        CalcError::NegativeExponent(-1).exit_code(),
        CalcError::Overflow.exit_code(),
    ];
    for code in &codes {
        assert_ne!(*code, 0, "ошибка не может возвращать код 0");
    }
    let mut unique = codes.to_vec();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(codes.len(), unique.len(), "коды ошибок не уникальны: {codes:?}");

    assert_ne!(
        run(&["7 % 0"]).2,
        run(&["5 ^ -1"]).2,
        "«% 0» и «^ -1» должны различаться кодом возврата"
    );
}

/// Граничные случаи ТЗ: переполнение остатка и степени не приводит к панике.
#[test]
fn criterion_10_overflow_and_large_exponent_are_errors_not_panics() {
    assert_eq!(evaluate("2 ^ 63"), Err(CalcError::Overflow));
    assert_eq!(evaluate("2 ^ 1000"), Err(CalcError::Overflow));
    assert_eq!(evaluate("5 ^ 4294967296"), Err(CalcError::Overflow));
    assert_eq!(evaluate("9223372036854775807 + 1"), Err(CalcError::Overflow));

    let min_expression = "(0 - 9223372036854775807 - 1)";
    assert_eq!(evaluate(&format!("{min_expression} % 2")), Ok(0));
    // i64::MIN % -1 арифметически непредставим — checked-арифметика даёт ошибку, не панику
    assert_eq!(
        evaluate(&format!("{min_expression} % -1")),
        Err(CalcError::Overflow)
    );

    for expression in ["2 ^ 1000", "5 ^ 4294967296"] {
        let (stdout, stderr, code) = run(&[expression]);
        assert_eq!(stdout, "", "для {expression:?}");
        assert_eq!(
            code,
            i32::from(CalcError::Overflow.exit_code()),
            "для {expression:?}, stderr: {stderr}"
        );
    }
}
