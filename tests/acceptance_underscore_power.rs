//! Приёмочные интеграционные тесты KAS-6356967E: целые литералы с `_` (`1_000`) и
//! оператор возведения в степень `**` (`2**10`).
//!
//! Трассировка: имя каждого теста начинается с `acceptance_acNN_`, где `NN` — номер
//! пункта секции «Критерии приёмки» ТЗ. Каждый критерий покрыт минимум одним тестом.
//!
//! Проверяется публичный API crate (`calk::tokenize`, `calk::parse`, `calk::eval`,
//! `calk::evaluate`, `calk::apply`, `calk::CalcError`), контракт бинаря `calk`
//! (stdout/stderr/код возврата) и консистентность пользовательской документации
//! (`README.md`) с реализацией.
//!
//! Существующие файлы `tests/operators.rs` и `tests/acceptance.rs` относятся к предыдущей
//! задаче (операторы `%` и `^`) и не изменены; регрессия по старым выражениям дублируется
//! здесь в объёме AC-05.

use std::path::{Path, PathBuf};
use std::process::Command;

use calk::{apply, eval, evaluate, parse, tokenize, BinOp, CalcError, Expr, Token, USAGE_EXIT_CODE};

const PACKAGE_ROOT: &str = env!("CARGO_MANIFEST_DIR");

/// Расширения/ассеты интерфейса, которых в результате задачи появиться не должно (AC-09).
const FORBIDDEN_UI_EXTENSIONS: &[&str] = &[
    "html", "htm", "css", "scss", "less", "js", "jsx", "ts", "tsx", "vue", "svelte", "svg", "png",
    "jpg", "jpeg", "gif", "ico", "ttf", "otf", "woff", "woff2", "qml", "glsl", "frag", "vert",
];

/// Подстроки имени модуля/файла, по которым узнаётся UI-слой (AC-09).
const UI_NAME_MARKERS: &[&str] = &[
    "gui", "view", "screen", "widget", "window", "dialog", "form", "html", "web", "front", "asset",
];

/// CRATE-имена UI/фронтенд-библиотек: ни одна не должна появиться в зависимостях (AC-09).
const UI_DEPENDENCY_MARKERS: &[&str] = &[
    "egui", "iced", "druid", "slint", "fltk", "gtk", "winit", "glutin", "ratatui", "crossterm",
    "termion", "tuikit", "ncurses", "piston", "macroquad", "minifw", "yew", "leptos", "dioxus",
    "askama", "tera", "handlebars", "rust-embed", "tiny-skia", "resvg", "wgpu", "sdl2", "sdl",
    "raylib", "pixels", "orbclient", "dcomp", "tauri", "wry",
];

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

fn manifest_path(relative: &str) -> PathBuf {
    Path::new(PACKAGE_ROOT).join(relative)
}

/// Содержимое файла пакета; паника с понятным текстом, если файла нет.
fn read_manifest_file(relative: &str) -> String {
    std::fs::read_to_string(manifest_path(relative))
        .unwrap_or_else(|error| panic!("не удалось прочитать {relative}: {error}"))
}

/// Выражение обязано завершиться ошибкой — иначе паника с контекстом; возвращает ошибку.
fn expect_failure(expression: &str) -> CalcError {
    match evaluate(expression) {
        Err(error) => error,
        Ok(value) => panic!("ожидалась ошибка для {expression:?}, получено {value}"),
    }
}

/// AC-06/AC-07/AC-08: выражение должно быть отвергнуто на этапе лексики/синтаксиса
/// (не «тихим» результатом и не ошибкой вычисления) с ненулевым кодом возврата CLI.
fn assert_lexical_or_syntax_error(expression: &str) -> CalcError {
    let error = expect_failure(expression);
    assert!(
        matches!(error, CalcError::InvalidNumber(_) | CalcError::Syntax(_)),
        "для {expression:?} ожидалась ошибка лексера/парсера, получено {error:?}"
    );
    assert_ne!(error.exit_code(), 0, "для {expression:?} нулевой код возврата у ошибки");
    assert!(
        parse(expression).is_err(),
        "для {expression:?} парсер обязан отказать (не только вычислитель)"
    );
    let (stdout, stderr, code) = run(&[expression]);
    assert_eq!(stdout, "", "для {expression:?} ошибка не должна печатать результат");
    assert_eq!(
        code,
        i32::from(error.exit_code()),
        "код возврата CLI для {expression:?}, stderr: {stderr}"
    );
    assert!(!stderr.is_empty(), "для {expression:?} stderr пуст");
    error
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

/// Ячейка целиком заключена в обратные кавычки — возвращаем её содержимое.
fn backticked(cell: &str) -> Option<String> {
    let cell = cell.trim();
    let inner = cell.strip_prefix('`')?.strip_suffix('`')?;
    (!inner.is_empty() && !inner.contains('`')).then(|| inner.to_owned())
}

/// Первая подстрока, заключённая в обратные кавычки, внутри произвольного текста.
fn first_backtick(text: &str) -> Option<String> {
    let mut parts = text.split('`');
    parts.next();
    parts.next().map(str::to_owned).filter(|value| !value.is_empty())
}

/// Число в первых круглых скобках текста: «… `Overflow` (8) …» → `Some(8)`.
fn parenthesised_number(text: &str) -> Option<u8> {
    let (_, rest) = text.split_once('(')?;
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse::<u8>().ok()
}

/// Ячейка вида «ошибка `Variant` (N)» → документированный класс ошибки и код возврата.
fn documented_error(cell: &str) -> Option<(String, Option<u8>)> {
    let cell = cell.trim();
    if !cell.starts_with("ошибка") {
        return None;
    }
    let variant = first_backtick(cell)?;
    Some((variant, parenthesised_number(cell)))
}

/// Первая непрерывная последовательность цифр (для колонок «Приоритет»).
fn first_number(text: &str) -> Option<u8> {
    text.chars()
        .skip_while(|character| !character.is_ascii_digit())
        .take_while(|character| character.is_ascii_digit())
        .collect::<String>()
        .parse::<u8>()
        .ok()
}

/// Строка таблицы операторов README для символа (`*`, `^`, `**`).
fn operator_row(markdown: &str, symbol: &str) -> Vec<String> {
    table_rows(markdown)
        .into_iter()
        .filter(|cells| cells.len() >= 4)
        .find(|cells| cells.first().is_some_and(|name| plain(name) == symbol))
        .unwrap_or_else(|| panic!("в README нет строки таблицы операторов для «{symbol}»"))
}

/// Индекс колонки таблицы операторов по подстроке заголовка («Приоритет», «Тип / арность»).
fn operator_column(markdown: &str, needle: &str) -> usize {
    let header = table_rows(markdown)
        .into_iter()
        .find(|cells| cells.first().is_some_and(|name| plain(name) == "Оператор"))
        .expect("в README нет таблицы операторов с заголовком «Оператор»");
    header
        .iter()
        .position(|cell| cell.to_lowercase().contains(needle))
        .unwrap_or_else(|| panic!("шапка таблицы операторов не содержит колонку «{needle}»: {header:?}"))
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
    assert!(
        inside,
        "в README нет секции с заголовком, содержащим «{heading}»"
    );
    section.join("\n")
}

/// Рекурсивный обход файлов пакета (без `.git` и `target`).
fn collect_repo_files(directory: &Path, out: &mut Vec<PathBuf>) {
    let entries = std::fs::read_dir(directory)
        .unwrap_or_else(|error| panic!("не удалось прочитать каталог {directory:?}: {error}"));
    for entry in entries {
        let path = entry.expect("запись каталога пакета").path();
        let name = path
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or_default()
            .to_owned();
        if path.is_dir() {
            if name == ".git" || name == "target" {
                continue;
            }
            collect_repo_files(&path, out);
        } else {
            out.push(path);
        }
    }
}

/// Строки секций Cargo.toml, заголовок которых содержит `needle` (например «dependencies»):
/// `(имя_секции, строки_секции)`. Отсутствующие секции просто не попадают в результат.
fn toml_sections(manifest: &str, needle: &str) -> Vec<(String, Vec<String>)> {
    let mut found: Vec<(String, Vec<String>)> = Vec::new();
    let mut active: Option<usize> = None;
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            active = if line.contains(needle) {
                found.push((line.to_owned(), Vec::new()));
                Some(found.len() - 1)
            } else {
                None
            };
            continue;
        }
        if let Some(index) = active {
            if !line.is_empty() && !line.starts_with('#') {
                found[index].1.push(line.to_owned());
            }
        }
    }
    found
}

/// Стабильное текстовое представление исхода вычисления (для снимков AC-11).
fn outcome(expression: &str) -> String {
    match evaluate(expression) {
        Ok(value) => format!("Ok({value})"),
        Err(error) => format!("Err({error:?})"),
    }
}

// ---------------------------------------------------------------------------
// Самопроверка хелперов: приёмочные тесты не должны проходить «в пустоту»
// ---------------------------------------------------------------------------

/// Хелперы корректно разбирают синтетические фрагменты документации.
#[test]
fn acceptance_helpers_parse_manifest_fragments() {
    assert_eq!(backticked(" `1_000` "), Some("1_000".to_owned()));
    assert_eq!(backticked("`2**10` == `2 ^ 10`"), None, "несколько пар кавычек — не ячейка-код");
    assert_eq!(backticked("2**10"), None, "без кавычек — не код");
    assert_eq!(
        documented_error("ошибка `InvalidNumber` (3) — вещественный показатель"),
        Some(("InvalidNumber".to_owned(), Some(3)))
    );
    assert_eq!(documented_error("`1024`"), None, "число — не ошибка");
    assert_eq!(first_number("3 (выше `*`, `/`, `%`)"), Some(3));
    assert_eq!(first_number("наивысший"), None);
    assert_eq!(plain("`**`"), "**");
    assert_eq!(plain(" бинарный, арность 2 "), "бинарный, арность 2");
    let synthetic = "| Оператор | Описание | Тип / арность | Приоритет |\n\
                     | --- | --- | --- | --- |\n\
                     | `**` | степень | бинарный, арность 2 | 3 |\n";
    assert_eq!(table_rows(synthetic).len(), 2, "строка-разделитель отсекается");
    assert_eq!(operator_row(synthetic, "**")[3], "3");
    assert_eq!(operator_column(synthetic, "приоритет"), 3);
    let sections = "## Другое\n1\n## Открытые вопросы (подтвердить)\n* `2**0.5` незакрыт\n";
    assert!(readme_section(sections, "Открытые вопросы").contains("незакрыт"));
    assert_eq!(toml_sections("[dependencies]\n", "dependencies")[0].1, Vec::<String>::new());
    assert_eq!(
        toml_sections("[package]\nname = \"calk\"\n\n[dependencies]\n", "dependencies")[0].0,
        "[dependencies]"
    );
    assert_eq!(outcome("1_000"), "Ok(1000)");
    assert_eq!(outcome("1__000"), "Err(InvalidNumber(\"1__000\"))");
    // скан репозитория действительно находит файлы, а не идёт по пустому списку
    let mut files = Vec::new();
    collect_repo_files(Path::new(PACKAGE_ROOT), &mut files);
    assert!(files.len() > 5, "обход пакета не нашёл файлов: {files:?}");
    assert!(files.iter().any(|path| path.ends_with("README.md")));
}

/// Если выражение с неправильным подчёркиванием вдруг станет валидным, проверка AC-06…AC-08 упадёт.
#[test]
#[should_panic(expected = "ожидалась ошибка")]
fn acceptance_helpers_panic_when_invalid_underscore_form_is_accepted() {
    assert_lexical_or_syntax_error("1_000");
}

/// Если README-пример перестанет сходиться с кодом, тест сверки документации упадёт —
/// проверка не «пустая»: отсутствие нужной строки в таблице считается ошибкой приёмки.
#[test]
#[should_panic(expected = "нет строки таблицы операторов")]
fn acceptance_helpers_panic_when_documented_row_is_missing() {
    operator_row("| Оператор | Описание | Приоритет |\n| `^` | степень | 3 |", "**");
}

// ---------------------------------------------------------------------------
// AC-01: выражение `1_000` вычисляется как `1000`
// ---------------------------------------------------------------------------

/// AC-01: `1_000` → `1000` на всех слоях публичного API и в экране CLI.
#[test]
fn acceptance_ac01_underscore_literal_1_000_is_1000() {
    assert_eq!(evaluate("1_000"), Ok(1000), "AC-01: контрактный пример ТЗ");
    assert_eq!(
        tokenize("1_000").unwrap(),
        vec![Token::Number(1000)],
        "лексер нормализует литерал в одно число"
    );
    let ast = parse("1_000").unwrap();
    assert_eq!(ast, Expr::Number(1000), "AST — обычный целый литерал без подчёркивания");
    assert_eq!(eval(&ast), Ok(1000), "вычислитель получает уже нормализованное значение");

    let (stdout, stderr, code) = run(&["1_000"]);
    assert_eq!(code, 0, "для \"1_000\", stderr: {stderr}");
    assert_eq!(stdout, "1000", "экран CLI для \"1_000\"");
    assert_eq!(stderr, "", "экран CLI для \"1_000\"");
}

/// AC-01: подчёркивание работает внутри выражений со всеми операторами.
#[test]
fn acceptance_ac01_underscore_literal_inside_expressions() {
    for (expression, expected) in [
        ("1_000 + 1", 1001),
        ("1_000 * 2", 2000),
        ("1_000 - 1_000", 0),
        ("(1_000) / 2", 500),
        ("1_000 % 7", 6),
        ("1_0 ** 2", 100),
        ("1_000 + 2_000 * 3", 7000),
        ("1_0_0", 100),
        ("1_000_000", 1_000_000),
    ] {
        assert_eq!(evaluate(expression), Ok(expected), "для {expression:?}");
    }

    let (stdout, stderr, code) = run(&["1_000 + 1"]);
    assert_eq!((stdout.as_str(), stderr.as_str(), code), ("1001", "", 0));
}

/// AC-01/AC-02: запись с `_` эквивалентна записи без него на всех слоях API.
#[test]
fn acceptance_ac01_ac02_underscore_forms_equal_plain_literals() {
    for (underscore, plain) in [
        ("1_000", "1000"),
        ("100_000", "100000"),
        ("12_345_678", "12345678"),
        ("1_0_0", "100"),
        ("9_223_372_036_854_775_807", "9223372036854775807"),
    ] {
        assert_eq!(
            tokenize(underscore).unwrap(),
            tokenize(plain).unwrap(),
            "поток токенов совпадает для {underscore:?} и {plain:?}"
        );
        assert_eq!(
            parse(underscore).unwrap(),
            parse(plain).unwrap(),
            "AST совпадает для {underscore:?} и {plain:?}"
        );
        assert_eq!(
            evaluate(underscore),
            evaluate(plain),
            "результат совпадает для {underscore:?} и {plain:?}"
        );
    }
}

// ---------------------------------------------------------------------------
// AC-02: выражение `100_000` вычисляется как `100000`
// ---------------------------------------------------------------------------

/// AC-02: `100_000` → `100000` (+ несколько групп цифр из F-01) на всех слоях и в CLI.
#[test]
fn acceptance_ac02_underscore_literal_100_000_is_100000() {
    assert_eq!(evaluate("100_000"), Ok(100000), "AC-02: контрактный пример ТЗ");
    assert_eq!(
        tokenize("100_000").unwrap(),
        vec![Token::Number(100_000)],
        "лексер: одна лексема числа"
    );
    assert_eq!(parse("100_000").unwrap(), Expr::Number(100_000));
    assert_eq!(evaluate("12_345_678"), Ok(12_345_678), "F-01: несколько `_` подряд в литерале");
    assert_eq!(evaluate("100_000 / 1_000"), Ok(100), "оба операнда с подчёркиванием");
    assert_eq!(evaluate("100_000 - 100_000"), Ok(0));

    let (stdout, stderr, code) = run(&["100_000"]);
    assert_eq!(code, 0, "для \"100_000\", stderr: {stderr}");
    assert_eq!(stdout, "100000", "экран CLI для \"100_000\"");
    assert_eq!(stderr, "", "экран CLI для \"100_000\"");
}

// ---------------------------------------------------------------------------
// AC-03: выражение `2**10` вычисляется как `1024`
// ---------------------------------------------------------------------------

/// AC-03: `2**10` → `1024` — лексема, AST, вычисление, `apply`, экран CLI.
#[test]
fn acceptance_ac03_double_star_2_pow_10_is_1024() {
    assert_eq!(evaluate("2**10"), Ok(1024), "AC-03: контрактный пример ТЗ");
    assert_eq!(
        tokenize("2**10").unwrap(),
        vec![Token::Number(2), Token::StarStar, Token::Number(10)],
        "`**` склеивается в одну лексему"
    );
    let ast = parse("2**10").unwrap();
    assert_eq!(
        ast,
        Expr::Binary {
            left: Box::new(Expr::Number(2)),
            op: BinOp::Pow,
            right: Box::new(Expr::Number(10)),
        },
        "AST: бинарный узел степени"
    );
    assert_eq!(eval(&ast), Ok(1024));
    assert_eq!(apply(2, BinOp::Pow, 10), Ok(1024), "публичная точка расширения apply");

    let (stdout, stderr, code) = run(&["2**10"]);
    assert_eq!(code, 0, "для \"2**10\", stderr: {stderr}");
    assert_eq!(stdout, "1024", "экран CLI для \"2**10\"");
    assert_eq!(stderr, "", "экран CLI для \"2**10\"");
}

/// AC-03: `**` — полноправный синоним `^` (одинаковые AST и исходы), пробелы не важны.
#[test]
fn acceptance_ac03_double_star_is_synonym_of_caret() {
    for expression in ["2 ** 10", " 2**10 ", "2\t**\n10"] {
        assert_eq!(evaluate(expression), Ok(1024), "пробельные символы игнорируются: {expression:?}");
    }

    for (double_star, caret) in [
        ("2**10", "2^10"),
        ("3**2", "3^2"),
        ("2**0", "2^0"),
        ("0**0", "0^0"),
        ("10**3", "10^3"),
        ("2**3**2", "2^3^2"),
        ("2 + 3**2", "2 + 3^2"),
        ("2 * 3**2", "2 * 3^2"),
        ("2**2 % 3", "2^2 % 3"),
        ("(-2)**3", "(-2)^3"),
        ("2**-1", "2^-1"),
        ("2**1000", "2^1000"),
    ] {
        assert_eq!(
            parse(double_star),
            parse(caret),
            "AST совпадает для {double_star:?} и {caret:?}"
        );
        assert_eq!(
            evaluate(double_star),
            evaluate(caret),
            "исход совпадает для {double_star:?} и {caret:?}"
        );
    }
}

/// AC-03: у `**` обязательны оба операнда (граничные случаи ТЗ `2**`, `**2`).
#[test]
fn acceptance_ac03_double_star_requires_both_operands() {
    for expression in ["2**", "**2", "**", "2**3**", "1 ** )", "2 ** * 3"] {
        let error = assert_lexical_or_syntax_error(expression);
        assert!(
            matches!(error, CalcError::Syntax(_)),
            "для {expression:?} ожидалась синтаксическая ошибка, получено {error:?}"
        );
    }
}

// ---------------------------------------------------------------------------
// AC-04: выражение `3**2` вычисляется как `9`
// ---------------------------------------------------------------------------

/// AC-04: `3**2` → `9` — лексема, AST, вычисление, `apply`, экран CLI.
#[test]
fn acceptance_ac04_double_star_3_pow_2_is_9() {
    assert_eq!(evaluate("3**2"), Ok(9), "AC-04: контрактный пример ТЗ");
    assert_eq!(
        tokenize("3**2").unwrap(),
        vec![Token::Number(3), Token::StarStar, Token::Number(2)]
    );
    assert_eq!(
        parse("3**2").unwrap(),
        Expr::Binary {
            left: Box::new(Expr::Number(3)),
            op: BinOp::Pow,
            right: Box::new(Expr::Number(2)),
        }
    );
    assert_eq!(apply(3, BinOp::Pow, 2), Ok(9));

    let (stdout, stderr, code) = run(&["3**2"]);
    assert_eq!(code, 0, "для \"3**2\", stderr: {stderr}");
    assert_eq!(stdout, "9", "экран CLI для \"3**2\"");
    assert_eq!(stderr, "", "экран CLI для \"3**2\"");
}

/// AC-04: таблица базовых случаев возведения в степень через `**`.
#[test]
fn acceptance_ac04_double_star_base_power_cases() {
    for (expression, expected) in [
        ("2**0", 1),
        ("0**5", 0),
        ("1**9", 1),
        ("2**1", 2),
        ("2**2", 4),
        ("2**3", 8),
        ("3**3", 27),
        ("10**3", 1000),
        ("2**62", 4_611_686_018_427_387_904),
    ] {
        assert_eq!(evaluate(expression), Ok(expected), "для {expression:?}");
    }
    // переполнение i64 — ошибка, а не паника и не «обёртка» значения
    assert_eq!(evaluate("2**63"), Err(CalcError::Overflow));
    assert_eq!(evaluate("2**1000"), Err(CalcError::Overflow));
    assert_ne!(CalcError::Overflow.exit_code(), 0);
}

// ---------------------------------------------------------------------------
// AC-05: существующие выражения возвращают прежние результаты
// ---------------------------------------------------------------------------

/// AC-05: таблица legacy-выражений (без `_` и `**`) сохраняет значения.
#[test]
fn acceptance_ac05_legacy_expressions_keep_previous_results() {
    for (expression, expected) in [
        ("1000", 1000),
        ("2 * 5", 10),
        ("10 - 3", 7),
        ("100 / 2", 50),
        ("1 + 2", 3),
        ("2 + 3 * 4", 14),
        ("(2 + 3) * 4", 20),
        ("9 / 4", 2),
        ("7 / 2", 3),
        ("-7 / 2", -3),
        ("10 - 2 - 3", 5),
        ("100 / 5 / 2", 10),
        ("+5 * -2", -10),
        ("(((7)))", 7),
        (" 6 / (2 * 3) ", 1),
        ("7\t+\n8", 15),
        ("9223372036854775807", i64::MAX),
        // операторы предыдущей задачи не «поплыли»
        ("5 % 2", 1),
        ("0 % 7", 0),
        ("7 % -2", 1),
        ("-7 % 2", -1),
        ("2 ^ 3", 8),
        ("0 ^ 0", 1),
        ("2 ^ 3 ^ 2", 512),
        ("1 + 2 * 3 ^ 2 % 5", 4),
    ] {
        assert_eq!(evaluate(expression), Ok(expected), "для {expression:?}");
    }

    // экран CLI для старых выражений тоже не изменился
    for (expression, expected) in [("1000", "1000"), ("2 * 5", "10"), ("1 + 2 * 3", "7")] {
        let (stdout, stderr, code) = run(&[expression]);
        assert_eq!(code, 0, "для {expression:?}, stderr: {stderr}");
        assert_eq!(stdout, expected, "для {expression:?}");
        assert_eq!(stderr, "", "для {expression:?}");
    }
}

/// AC-05: `*` остаётся умножением, а разнесённые звёзды — двумя `*` (старая лексика).
#[test]
fn acceptance_ac05_multiplication_tokens_and_ast_unchanged() {
    assert_eq!(tokenize("1000").unwrap(), vec![Token::Number(1000)]);
    assert_eq!(
        tokenize("2 * 5").unwrap(),
        vec![Token::Number(2), Token::Star, Token::Number(5)]
    );
    assert_eq!(
        tokenize("2 ^ 3").unwrap(),
        vec![Token::Number(2), Token::Caret, Token::Number(3)]
    );
    assert_eq!(
        tokenize("(1 + 2) / 3").unwrap(),
        vec![
            Token::LParen,
            Token::Number(1),
            Token::Plus,
            Token::Number(2),
            Token::RParen,
            Token::Slash,
            Token::Number(3),
        ]
    );
    // звёзды через пробел не склеиваются в `**`
    assert_eq!(
        tokenize("2 * * 3").unwrap(),
        vec![Token::Number(2), Token::Star, Token::Star, Token::Number(3)]
    );
    assert!(matches!(
        evaluate("2 * * 3"),
        Err(CalcError::Syntax(_))
    ));
    // умножение не стало степенью
    assert_eq!(evaluate("2 * 5"), Ok(10));
    assert_ne!(evaluate("2 * 5"), evaluate("2 ** 5"), "`*` и `**` — разные операции");
}

/// AC-05: прежние классы ошибок и коды возврата CLI сохранены.
#[test]
fn acceptance_ac05_legacy_error_classes_and_cli_codes_unchanged() {
    assert_eq!(evaluate(""), Err(CalcError::EmptyExpression));
    assert_eq!(evaluate("   "), Err(CalcError::EmptyExpression));
    assert!(matches!(
        evaluate("1.5"),
        Err(CalcError::InvalidNumber(_))
    ));
    assert!(matches!(evaluate("a"), Err(CalcError::InvalidNumber(_))));
    assert_eq!(evaluate("7 / 0"), Err(CalcError::DivisionByZero));
    assert_eq!(evaluate("5 % 0"), Err(CalcError::RemainderByZero));
    assert_eq!(evaluate("5 ^ -1"), Err(CalcError::NegativeExponent(-1)));
    assert_eq!(evaluate("2 ^ 1000"), Err(CalcError::Overflow));
    assert!(matches!(
        evaluate("(1 + 2"),
        Err(CalcError::Syntax(_))
    ));
    assert!(matches!(evaluate("1 2"), Err(CalcError::Syntax(_))));

    for expression in ["", "1.5", "7 / 0", "5 % 0", "5 ^ -1", "2 ^ 1000", "(1 + 2", "1 2"] {
        let expected = i32::from(expect_failure(expression).exit_code());
        let (stdout, _, code) = run(&[expression]);
        assert_eq!(stdout, "", "для {expression:?}");
        assert_eq!(code, expected, "код CLI для {expression:?}");
    }

    // контракт вызова: ровно один аргумент
    let (stdout, stderr, code) = run(&[]);
    assert_eq!(code, i32::from(USAGE_EXIT_CODE), "stderr: {stderr}");
    assert_eq!(stdout, "");
    assert!(stderr.contains("usage"), "stderr: {stderr}");
    assert_eq!(run(&["1 + 1", "лишний"]).2, i32::from(USAGE_EXIT_CODE));
}

// ---------------------------------------------------------------------------
// AC-06: `_1` → ошибка синтаксиса/парсинга
// ---------------------------------------------------------------------------

/// AC-06: ведущее подчёркивание отвергается лексером/парсером (API и CLI).
#[test]
fn acceptance_ac06_leading_underscore_is_parse_error() {
    for expression in ["_1", "_0", "_1 + 2", "2 * _1", "(_1)", "_1_000", "_", "1 + _ 2"] {
        assert_lexical_or_syntax_error(expression);
    }
    assert_eq!(tokenize("_1").unwrap_err().exit_code(), 3, "ошибка лексера");
}

// ---------------------------------------------------------------------------
// AC-07: `1_` → ошибка синтаксиса/парсинга
// ---------------------------------------------------------------------------

/// AC-07: завершающее подчёркивание отвергается лексером/парсером (API и CLI).
#[test]
fn acceptance_ac07_trailing_underscore_is_parse_error() {
    for expression in ["1_", "12_", "1_000_", "1_ + 2", "(1_)", "2 * 1_", "1__", "1_000 ^ 2_"] {
        assert_lexical_or_syntax_error(expression);
    }
}

// ---------------------------------------------------------------------------
// AC-08: `1__000` → ошибка синтаксиса/парсинга
// ---------------------------------------------------------------------------

/// AC-08: сдвоенное подчёркивание отвергается лексером/парсером (API и CLI).
#[test]
fn acceptance_ac08_double_underscore_is_parse_error() {
    for expression in ["1__000", "00__1", "1__0", "1_0__0", "2 * 1__000", "1__000 + 1", "1___"] {
        assert_lexical_or_syntax_error(expression);
    }
}

/// AC-06/AC-07/AC-08: класс ошибки совпадает с зафиксированным в README (`InvalidNumber`, 3).
#[test]
fn acceptance_ac06_ac07_ac08_underscore_error_class_matches_readme() {
    for (expression, literal) in [("_1", "_1"), ("1_", "1_"), ("1__000", "1__000"), ("00__1", "00__1")] {
        let error = expect_failure(expression);
        assert_eq!(
            error,
            CalcError::InvalidNumber(literal.to_owned()),
            "для {expression:?} класс/текст ошибки не совпадают с README"
        );
        assert_eq!(error.exit_code(), 3, "для {expression:?}");
        let (stdout, stderr, code) = run(&[expression]);
        assert_eq!(stdout, "");
        assert_eq!(code, 3, "код CLI для {expression:?}, stderr: {stderr}");
        assert!(stderr.contains("невалидное число"), "stderr: {stderr}");
        assert!(stderr.contains(literal), "в stderr должен быть весь битый литерал: {stderr}");
    }
}

/// AC-06/AC-07/AC-08: подчёркивание в дробных/экспоненциальных записях не поддерживается (F-06).
#[test]
fn acceptance_ac06_ac07_ac08_underscore_in_unconfirmed_forms_is_error() {
    for expression in ["1_000.5", "0.000_001", "0.5_5", "1e1_0", "1.5_0"] {
        let error = assert_lexical_or_syntax_error(expression);
        assert_ne!(error.exit_code(), 0, "для {expression:?}");
    }
}

// ---------------------------------------------------------------------------
// AC-09: изменение не добавляет UI
// ---------------------------------------------------------------------------

/// AC-09: нет UI-ассетов, UI-модулей и UI-зависимостей; экран CLI не изменился.
///
/// Косвенная (автоматическая) проверка «изменение UI отсутствует»: прямая визуальная
/// оценка экрана невозможна в интеграционном тесте, финальное слово — за обзором diff.
#[test]
fn acceptance_ac09_no_user_interface_is_introduced() {
    // 1) зависимости: ни в одной секции *-dependencies нет UI-библиотек
    let manifest = read_manifest_file("Cargo.toml");
    let lock = read_manifest_file("Cargo.lock");
    let dependency_sections = toml_sections(&manifest, "dependencies");
    assert!(
        !dependency_sections.is_empty(),
        "в Cargo.toml нет ни одной секции зависимостей — проверить формат манифеста"
    );
    for (section, lines) in &dependency_sections {
        for line in lines {
            let key = line.split('=').next().unwrap_or(line).trim().to_owned();
            for marker in UI_DEPENDENCY_MARKERS {
                assert!(
                    !key.contains(marker),
                    "в {section} появилась зависимость, похожая на UI: {key}"
                );
            }
        }
    }
    for marker in UI_DEPENDENCY_MARKERS {
        assert!(
            !lock.contains(&format!("name = \"{marker}\"")),
            "в Cargo.lock появилась UI-зависимость «{marker}»"
        );
    }

    // 2) файлы: нет ассетов интерфейса и модулей с UI-именами
    let mut files = Vec::new();
    collect_repo_files(Path::new(PACKAGE_ROOT), &mut files);
    let assets: Vec<PathBuf> = files
        .iter()
        .filter(|path| {
            path.extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| {
                    FORBIDDEN_UI_EXTENSIONS
                        .iter()
                        .any(|marker| marker.eq_ignore_ascii_case(ext))
                })
        })
        .cloned()
        .collect();
    assert!(assets.is_empty(), "в пакете появились UI-ассеты: {assets:?}");

    let sources: Vec<PathBuf> = files
        .iter()
        .filter(|path| path.starts_with(manifest_path("src")))
        .cloned()
        .collect();
    assert!(!sources.is_empty(), "в src/ нет исходников");
    let ui_sources: Vec<PathBuf> = sources
        .iter()
        .filter(|path| {
            let stem = path.file_stem().and_then(|v| v.to_str()).unwrap_or_default();
            UI_NAME_MARKERS.iter().any(|marker| stem.contains(marker))
        })
        .cloned()
        .collect();
    assert!(
        ui_sources.is_empty(),
        "в src/ появились UI-модули (по имени): {ui_sources:?}"
    );

    // 3) публичный API библиотеки не экспортирует UI-сущностей
    let lib_source = read_manifest_file("src/lib.rs");
    let modules: Vec<String> = lib_source
        .lines()
        .filter_map(|line| line.trim().strip_prefix("pub mod "))
        .map(|rest| rest.trim_end_matches(';').trim().to_owned())
        .collect();
    assert!(!modules.is_empty(), "lib.rs не объявляет модули ядра");
    for module in &modules {
        assert!(
            !UI_NAME_MARKERS.iter().any(|marker| module.contains(marker)),
            "модуль «{module}» похож на UI-слой"
        );
    }

    // 4) экран CLI прежний: один аргумент, одна строка числа в stdout, подсказка — только usage
    let (stdout, stderr, code) = run(&["1 + 2 * 3"]);
    assert_eq!(
        (stdout.as_str(), stderr.as_str(), code),
        ("7", "", 0),
        "контракт CLI-экрана изменился"
    );
    assert_eq!(stdout.lines().count(), 1, "результат — ровно одна строка");
    let (stdout, stderr, code) = run(&["2**10"]);
    assert_eq!(code, 0, "stderr: {stderr}");
    assert!(
        !stdout.is_empty() && stdout.chars().all(|c| c == '-' || c.is_ascii_digit()),
        "в stdout ожидается только целое число, получено {stdout:?}"
    );
    let (_, stderr, code) = run(&[]);
    assert_eq!(code, i32::from(USAGE_EXIT_CODE), "stderr: {stderr}");
    assert!(
        stderr.starts_with("calk: usage: calk"),
        "текст использования изменён: {stderr:?}"
    );
    // новых экранов/подсказок нет: неизвестный флаг трактуется как выражение с ошибкой
    let (stdout, _, code) = run(&["--help"]);
    assert_eq!(stdout, "", "--help не должен выводить результат");
    assert_ne!(code, 0, "--help не должен «успешно» печатать подсказку");
}

// ---------------------------------------------------------------------------
// AC-10: документация описывает поддержку `1_000` и `**`
// ---------------------------------------------------------------------------

/// AC-10: README содержит разделы про подчёркивание и `**`, включая таблицу операторов.
#[test]
fn acceptance_ac10_readme_documents_underscore_literals_and_double_star() {
    let readme = read_manifest_file("README.md");

    // числовые литералы с подчёркиванием
    assert!(
        readme.to_lowercase().contains("подчёркиван"),
        "README не описывает подчёркивание в литералах"
    );
    for marker in ["1_000", "100_000", "12_345_678", "_1", "1_", "1__000"] {
        assert!(readme.contains(marker), "в README нет литерала «{marker}»");
    }

    // оператор `**`
    assert!(readme.contains("`**`"), "в README нет упоминания оператора `**`");
    for marker in ["2**10", "3**2", "синоним"] {
        assert!(readme.contains(marker), "в README нет примера/пояснения «{marker}»");
    }

    // строка `**` в таблице операторов: арность, приоритет, ассоциативность, ошибки
    let row = operator_row(&readme, "**");
    assert!(
        row.iter().any(|cell| plain(cell).contains("арность 2")),
        "для `**` не зафиксирована арность 2: {row:?}"
    );
    assert!(
        row.iter()
            .any(|cell| cell.to_lowercase().contains("правоассоциатив")),
        "для `**` не зафиксирована ассоциативность: {row:?}"
    );
    assert!(
        row.iter().any(|cell| cell.contains('^')),
        "`**` не связан с `^` в таблице операторов: {row:?}"
    );
    let precedence_column = operator_column(&readme, "приоритет");
    let documented = first_number(&row[precedence_column])
        .unwrap_or_else(|| panic!("в строке `**` нет приоритета: {row:?}"));
    assert_eq!(
        documented,
        BinOp::Pow.precedence(),
        "приоритет `**` в README расходится с кодом (BinOp::Pow)"
    );
    assert!(
        documented > first_number(&operator_row(&readme, "*")[precedence_column]).unwrap(),
        "README не фиксирует приоритет `**` выше `*`"
    );
    assert!(
        row.iter().any(|cell| cell.contains("NegativeExponent")),
        "в строке `**` не описана ошибка показателя: {row:?}"
    );
}

/// AC-10: каждый числовой/ошибочный пример из таблиц README совпадает с реализацией.
#[test]
fn acceptance_ac10_readme_examples_match_implementation() {
    let readme = read_manifest_file("README.md");
    let mut checked = 0usize;
    let mut underscore_rows = 0usize;
    let mut double_star_rows = 0usize;

    for cells in table_rows(&readme) {
        if cells.len() < 2 {
            continue;
        }
        let Some(expression) = backticked(&cells[0]) else {
            continue;
        };
        if expression.contains('_') {
            underscore_rows += 1;
        }
        if expression.contains("**") {
            double_star_rows += 1;
        }

        if let Some(value) = backticked(&cells[1]).and_then(|inner| inner.parse::<i64>().ok()) {
            assert_eq!(
                evaluate(&expression),
                Ok(value),
                "пример README | `{expression}` | `{value}` | не сходится"
            );
            checked += 1;
            continue;
        }

        if let Some((variant, code)) = documented_error(&cells[1]) {
            let error = expect_failure(&expression);
            let actual_variant = format!("{error:?}")
                .split('(')
                .next()
                .unwrap_or_default()
                .to_owned();
            assert_eq!(
                actual_variant, variant,
                "пример README | `{expression}` | {} | даёт другую ошибку: {error:?}",
                cells[1]
            );
            if let Some(documented_code) = code {
                assert_eq!(
                    error.exit_code(),
                    documented_code,
                    "код возврата для {expression:?} не совпадает с README"
                );
            }
            checked += 1;
        }
    }

    assert!(
        checked >= 30,
        "README не содержит ожидаемого набора примеров (разобрано строк: {checked})"
    );
    // самодостаточность проверки: затронуты именно новые формы синтаксиса, а не только legacy
    assert!(
        underscore_rows >= 8,
        "в таблицах README разобрано слишком мало строк с подчёркиванием: {underscore_rows}"
    );
    assert!(
        double_star_rows >= 10,
        "в таблицах README разобрано слишком мало строк с `**`: {double_star_rows}"
    );
}

/// AC-10: примеры из секции «Использование» (console-блоки) совпадают с поведением ядра.
#[test]
fn acceptance_ac10_readme_usage_examples_match_api() {
    for (expression, expected) in [
        ("5 % 2", "1"),
        ("2 ^ 3", "8"),
        ("1_000 + 1", "1001"),
        ("2**10", "1024"),
    ] {
        let (stdout, stderr, code) = run(&[expression]);
        assert_eq!(code, 0, "для {expression:?}, stderr: {stderr}");
        assert_eq!(stdout, expected, "пример «cargo run -- \"{expression}\"»");
    }
    for expression in ["7 % 0", "5 ^ -1"] {
        let (stdout, stderr, code) = run(&[expression]);
        assert_eq!(stdout, "", "для {expression:?}");
        assert_ne!(code, 0, "для {expression:?}, stderr: {stderr}");
    }
}

// ---------------------------------------------------------------------------
// AC-11: спорные выражения — только после подтверждения Оператором
// ---------------------------------------------------------------------------

/// AC-11: спорные выражения обрабатываются детерминированно и без паник.
///
/// Значения ниже — СНИМОК черновой конвенции (README, «Открытые вопросы» п. 4 и 9),
/// а НЕ принятое Оператором поведение: менять его можно только после подтверждения.
#[test]
fn acceptance_ac11_disputed_cases_snapshot_is_deterministic_and_panic_free() {
    let snapshots: &[(&str, &str)] = &[
        ("-2**2", "Ok(-4)"),
        ("(-2)**2", "Ok(4)"),
        ("2**-1", "Err(NegativeExponent(-1))"),
        ("0.5**2", "Err(InvalidNumber(\"0.5\"))"),
        ("2**0.5", "Err(InvalidNumber(\"0.5\"))"),
    ];

    for (expression, snapshot) in snapshots {
        let first = std::panic::catch_unwind(|| outcome(expression))
            .unwrap_or_else(|_| panic!("{expression:?} вызвало панику — ядро обязано вернуть ошибку"));
        let second = std::panic::catch_unwind(|| outcome(expression))
            .unwrap_or_else(|_| panic!("{expression:?} вызвало панику — ядро обязано вернуть ошибку"));
        assert_eq!(first, second, "недетерминированный исход для {expression:?}");
        assert_eq!(first, *snapshot, "снимок черновой конвенции для {expression:?}");
    }
}

/// AC-11: спорные случаи отмечены в документации как незакрытые требования.
#[test]
fn acceptance_ac11_disputed_cases_are_marked_as_open_requirements() {
    let readme = read_manifest_file("README.md");
    let open_questions = readme_section(&readme, "Открытые вопросы");

    assert!(
        open_questions.contains("`**`") || open_questions.contains("**"),
        "в «Открытых вопросах» нет пункта про `**`"
    );
    assert!(
        open_questions.contains("AC-11") || open_questions.contains("F-08"),
        "спорные случаи `**` не помечены ссылкой на AC-11/F-08"
    );
    assert!(
        open_questions.contains("незакрыт"),
        "раздел не называет спорные случаи незакрытым требованием"
    );
    // литералы из ТЗ, уже перечисленные в README
    for expression in ["-2**2", "2**-1", "2**0.5"] {
        assert!(
            open_questions.contains(expression),
            "в «Открытых вопросах» нет спорного выражения «{expression}»"
        );
    }
    // остальные случаи ТЗ закрыты категорийной формулировкой (основание/показатель/дробь)
    for keyword in ["основан", "показател", "дробн"] {
        assert!(
            open_questions.to_lowercase().contains(keyword),
            "в «Открытых вопросах» нет формулировки «{keyword}…» для случая AC-11"
        );
    }
    // подчёркивание в дробных/экспоненциальных формах — тоже открытый вопрос (F-06)
    assert!(
        open_questions.contains("подчёркиван") && open_questions.contains("1_000.5"),
        "F-06 (подчёркивание в дробных/экспоненциальных формах) не отмечен как открытый"
    );
}

/// AC-11: наличие спорных случаев не блокирует подтверждённую часть (AC-01…AC-08).
#[test]
fn acceptance_ac11_disputed_cases_do_not_block_confirmed_part() {
    let confirmed: &[(&str, i64)] = &[
        ("1_000", 1000),
        ("100_000", 100000),
        ("2**10", 1024),
        ("3**2", 9),
        ("1000", 1000),
        ("2 * 5", 10),
    ];
    let disputed = ["-2**2", "(-2)**2", "2**-1", "0.5**2", "2**0.5"];

    for (expression, expected) in confirmed {
        assert_eq!(evaluate(expression), Ok(*expected), "до: {expression:?}");
    }
    for expression in disputed {
        let _ = evaluate(expression);
    }
    for (expression, expected) in confirmed {
        assert_eq!(
            evaluate(expression),
            Ok(*expected),
            "после обращения к спорным случаям: {expression:?}"
        );
    }

    // и ошибочные формы подтверждённой части остаются ошибками
    for expression in ["_1", "1_", "1__000"] {
        assert!(evaluate(expression).is_err(), "для {expression:?}");
    }
}
