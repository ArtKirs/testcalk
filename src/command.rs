//! Реестр CLI-команд: аргументы процесса → [`Command`] → результат `i64`.
//!
//! Application-слой между экраном (`src/main.rs`) и арифметикой ядра (`parse`/`eval`).
//! Режимы вызова:
//!
//! * `calk "<выражение>"` — базовый режим, ровно один аргумент ([`Command::Expression`]);
//! * `calk pow <a> <b>` — команда возведения в степень ([`Command::Pow`]); операнды принимаются
//!   и отдельными аргументами (`calk pow 2 10`), и одной строкой (`calk "pow 2 10"`).
//!
//! Контракт ошибок (совпадает с `README.md`):
//!
//! * неверное количество операндов — [`CalcError::Usage`] (код возврата
//!   [`USAGE_EXIT_CODE`](crate::USAGE_EXIT_CODE), текст начинается с `usage:`);
//! * нецелочисленный операнд или число вне `i64` — [`CalcError::InvalidNumber`] (3);
//! * отрицательный показатель — [`CalcError::NegativeExponent`] (7);
//! * результат вне `i64` — [`CalcError::Overflow`] (8).
//!
//! Семантика `pow` зеркальна оператору `^`/`**`: она идёт через ту же
//! [`pow`](crate::pow), поэтому поведение существующих выражений не меняется — кроме
//! документированного граничного случая ТЗ: огромный показатель при основаниях `0`, `1`, `-1`
//! даёт точное значение вместо `Overflow` (`README.md`, «Открытые вопросы», п. 10).

use crate::error::CalcError;
use crate::eval::pow;

/// Имя команды возведения в степень.
pub const POW_COMMAND: &str = "pow";

/// Количество операндов, которое принимает команда [`POW_COMMAND`].
pub const POW_ARITY: usize = 2;

/// Подсказка использования для команды [`POW_COMMAND`].
pub const POW_USAGE: &str = "calk pow <a> <b>";

/// Подсказка использования базового режима (выражение одним аргументом).
pub const EXPRESSION_USAGE: &str = "calk \"<выражение>\"";

/// Все зарегистрированные имена команд CLI (базовый режим выражения команды не имеет).
pub const COMMANDS: &[&str] = &[POW_COMMAND];

/// Разобранная команда CLI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// `calk "<выражение>"` — вычислить арифметическое выражение.
    Expression {
        /// Исходная строка выражения (без изменений — её разбирает `parse`).
        input: String,
    },
    /// `calk pow <a> <b>` — возвести `base` в степень `exponent`.
    Pow {
        /// Основание (`i64`, знак допустим, в том числе `i64::MIN`).
        base: i64,
        /// Показатель степени (`i64`); отрицательный принимается парсером и становится
        /// ошибкой [`CalcError::NegativeExponent`] на вычислении — как у оператора `^`.
        exponent: i64,
    },
}

impl Command {
    /// Разбирает аргументы процесса в команду.
    ///
    /// Ошибки — [`CalcError::Usage`] (неверная арность) и [`CalcError::InvalidNumber`]
    /// (операнд не является целым `i64`).
    ///
    /// ```
    /// use calk::Command;
    ///
    /// assert_eq!(
    ///     Command::from_args(["pow", "2", "10"]).unwrap(),
    ///     Command::Pow { base: 2, exponent: 10 },
    /// );
    /// assert!(Command::from_args(["pow", "2"]).is_err(), "нужно ровно два операнда");
    /// ```
    pub fn from_args<I, S>(arguments: I) -> Result<Self, CalcError>
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let words: Vec<String> = arguments.into_iter().map(Into::into).collect();
        let Some((head, rest)) = words.split_first() else {
            return Err(usage(EXPRESSION_USAGE));
        };

        // `calk pow 2 10` — команда и операнды отдельными аргументами.
        if head == POW_COMMAND {
            return Self::pow_command(rest);
        }

        if rest.is_empty() {
            // `calk "pow 2 10"` — вся команда передана одной строкой.
            if let Some(operands) = pow_line_operands(head) {
                return Self::pow_command(&operands);
            }
            // Базовый режим: единственный аргумент — выражение.
            return Ok(Self::Expression { input: head.clone() });
        }

        // Лишний аргумент — вызов с выражением принимает ровно один.
        Err(usage(format!(
            "{EXPRESSION_USAGE} (лишний аргумент: {})",
            rest[0]
        )))
    }

    /// Собирает [`Command::Pow`] из операндов: ровно [`POW_ARITY`] целых числа.
    fn pow_command(operands: &[String]) -> Result<Self, CalcError> {
        if operands.len() != POW_ARITY {
            return Err(usage(format!(
                "{POW_USAGE} (нужно {POW_ARITY} целых операнда, получено {})",
                operands.len()
            )));
        }
        Ok(Self::Pow {
            base: parse_operand(&operands[0])?,
            exponent: parse_operand(&operands[1])?,
        })
    }

    /// Имя команды: `pow` для команды степени, `calk` для режима выражения (вызов без имени).
    pub const fn name(&self) -> &'static str {
        match self {
            Command::Expression { .. } => "calk",
            Command::Pow { .. } => POW_COMMAND,
        }
    }

    /// Количество операндов команды.
    pub const fn arity(&self) -> usize {
        match self {
            Command::Expression { .. } => 1,
            Command::Pow { .. } => POW_ARITY,
        }
    }

    /// Выполняет команду: целое `i64` либо [`CalcError`] (без паник).
    pub fn execute(&self) -> Result<i64, CalcError> {
        match self {
            Command::Expression { input } => crate::evaluate(input),
            Command::Pow { base, exponent } => pow(*base, *exponent),
        }
    }

    /// True, если аргументы образуют вызов команды [`POW_COMMAND`] (в любой из двух форм).
    pub fn is_pow<I, S>(arguments: I) -> bool
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let words: Vec<String> = arguments.into_iter().map(Into::into).collect();
        match words.as_slice() {
            [head] => pow_line_operands(head).is_some(),
            [head, ..] => head == POW_COMMAND,
            [] => false,
        }
    }
}

/// Разбирает аргументы процесса и сразу выполняет команду — сервис «аргументы → результат».
///
/// Используется `main.rs`; ошибка уже содержит класс и [`CalcError::exit_code`].
///
/// ```
/// use calk::CalcError;
///
/// assert_eq!(calk::dispatch(["pow", "2", "10"]), Ok(1024));
/// assert_eq!(calk::dispatch(["pow", "2", "63"]), Err(CalcError::Overflow));
/// assert_eq!(calk::dispatch(["1 + 2"]), Ok(3));
/// ```
pub fn dispatch<I, S>(arguments: I) -> Result<i64, CalcError>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    Command::from_args(arguments)?.execute()
}

/// Операнд команды — целое `i64`: необязательный знак, цифры с одиночным `_` между группами
/// (`1_000`, `-9223372036854775808`). Нечисловые строки, дробные записи и числа вне `i64`
/// дают [`CalcError::InvalidNumber`] (ошибку разбора).
pub fn parse_operand(text: &str) -> Result<i64, CalcError> {
    let candidate = text.trim();
    let normalized = normalize_integer(candidate)
        .ok_or_else(|| CalcError::InvalidNumber(candidate.to_owned()))?;
    normalized.parse::<i64>()
        .map_err(|_| CalcError::InvalidNumber(candidate.to_owned()))
}

/// Приводит целую запись к каноническому виду для `i64::from_str`: срезает разрешённые
/// подчёркивания, оставляя знак. Форма — `знак? цифра+ ('_' цифра+)*`, как в лексере `calk`;
/// ведущее, завершающее и сдвоенное подчёркивание невалидны.
fn normalize_integer(text: &str) -> Option<String> {
    let (sign, digits) = if let Some(rest) = text.strip_prefix('-') {
        ("-", rest)
    } else if let Some(rest) = text.strip_prefix('+') {
        ("+", rest)
    } else {
        ("", text)
    };

    if digits.is_empty()
        || !digits
            .split('_')
            .all(|group| !group.is_empty() && group.chars().all(|ch| ch.is_ascii_digit()))
    {
        return None;
    }

    Some(format!("{sign}{}", digits.replace('_', "")))
}

/// Операнды строковой формы вызова: `pow 2 10` → `["2", "10"]`; `None`, если строка —
/// не команда `pow` (например, арифметическое выражение).
fn pow_line_operands(line: &str) -> Option<Vec<String>> {
    let mut words = line.split_whitespace();
    (words.next()? == POW_COMMAND).then(|| words.map(str::to_owned).collect())
}

/// Ошибка использования CLI с готовой подсказкой (код [`crate::USAGE_EXIT_CODE`]).
fn usage(hint: impl Into<String>) -> CalcError {
    CalcError::Usage(hint.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{apply, BinOp, USAGE_EXIT_CODE};

    /// Вспомогательный разбор команды из строки-командной строки.
    fn dispatch_line(line: &str) -> Result<i64, CalcError> {
        dispatch(line.split_whitespace())
    }

    /// Реестр знает команду `pow` (критерий: «команда `pow` доступна в CLI»).
    #[test]
    fn registry_documents_pow_command() {
        assert_eq!(COMMANDS, &[POW_COMMAND][..]);
        assert_eq!(POW_ARITY, 2);
        assert!(POW_USAGE.contains(POW_COMMAND), "подсказка: {POW_USAGE}");
        assert!(Command::is_pow(["pow", "2", "10"]));
        assert!(Command::is_pow(["pow 2 10"]), "строковая форма вызова");
        assert!(!Command::is_pow(["2 ^ 10"]), "выражение — не команда");
        assert!(!Command::is_pow(Vec::<String>::new()), "пустой вызов — не команда");
    }

    /// Успешное вычисление: `pow 2 10` → `1024` (пример из ТЗ) в обеих формах вызова.
    #[test]
    fn pow_command_computes_documented_result() {
        assert_eq!(
            Command::from_args(["pow", "2", "10"]),
            Ok(Command::Pow {
                base: 2,
                exponent: 10
            })
        );
        assert_eq!(dispatch(["pow", "2", "10"]), Ok(1024));
        assert_eq!(dispatch_line("pow 2 10"), Ok(1024));
        assert_eq!(dispatch_line("  pow   3   2 "), Ok(9), "пробелы игнорируются");
        assert_eq!(dispatch(["pow", "-2", "3"]), Ok(-8), "отрицательное основание");
        assert_eq!(dispatch(["pow", "0", "5"]), Ok(0));
        assert_eq!(dispatch(["pow", "10", "18"]), Ok(1_000_000_000_000_000_000));
    }

    /// Переполнение `i64` — ошибка [`CalcError::Overflow`] с ненулевым кодом, без паники.
    #[test]
    fn pow_command_reports_overflow() {
        for arguments in [["pow", "2", "63"], ["pow", "2", "1000"], ["pow", "10", "19"]] {
            let error = dispatch(arguments).expect_err("ожидалось переполнение");
            assert_eq!(error, CalcError::Overflow, "для {arguments:?}");
            assert_ne!(error.exit_code(), 0, "для {arguments:?}");
            assert_eq!(error.exit_code(), 8, "для {arguments:?}");
        }

        // `(-2)^63 == i64::MIN` — предельное значение представимо, `(-2)^64` — уже переполнение.
        assert_eq!(dispatch(["pow", "-2", "63"]), Ok(i64::MIN));
        assert_eq!(dispatch(["pow", "-2", "64"]), Err(CalcError::Overflow));
        assert_eq!(dispatch_line("pow -2 63"), Ok(i64::MIN));
    }

    /// Неверное количество операндов — ошибка использования (код `USAGE_EXIT_CODE`).
    #[test]
    fn pow_command_arity_violation_is_usage_error() {
        for arguments in [
            &["pow"][..],
            &["pow", "2"][..],
            &["pow", "2", "10", "16"][..],
            &["pow 2"][..],
            &["pow 2 10 16"][..],
        ] {
            let error = dispatch(arguments.iter().copied())
                .expect_err("ожидалась ошибка использования");
            assert!(
                matches!(error, CalcError::Usage(_)),
                "для {arguments:?} получено {error:?}"
            );
            assert_eq!(
                error.exit_code(),
                USAGE_EXIT_CODE,
                "для {arguments:?}, текст: {error}"
            );
            assert_ne!(error.exit_code(), 0, "для {arguments:?}");
            assert!(
                error.to_string().starts_with("usage: calk pow"),
                "подсказка должна называть команду: {error}"
            );
        }
    }

    /// Нечисловые операнды и числа вне `i64` — ошибка разбора (`InvalidNumber`, 3).
    #[test]
    fn pow_command_rejects_invalid_operands() {
        for arguments in [
            ["pow", "a", "2"],
            ["pow", "2", "b"],
            ["pow", "1.5", "2"],
            ["pow", "2", "0.5"],
            ["pow", "", "2"],
            ["pow", "9223372036854775808", "1"],
            ["pow", "2", "99999999999999999999"],
            ["pow", "_1", "2"],
            ["pow", "1_", "2"],
            ["pow", "1__000", "2"],
            ["pow", "2", "3 4"],
        ] {
            let error = dispatch(arguments).expect_err("ожидалась ошибка разбора");
            assert!(
                matches!(error, CalcError::InvalidNumber(_)),
                "для {arguments:?} получено {error:?}"
            );
            assert_eq!(error.exit_code(), 3, "для {arguments:?}");
        }
    }

    /// Правила разбора операнда: знак, подчёркивание между группами цифр, диапазон `i64`.
    #[test]
    fn operand_parsing_rules() {
        assert_eq!(parse_operand("10"), Ok(10));
        assert_eq!(parse_operand(" 7 "), Ok(7), "обрамляющие пробелы допустимы");
        assert_eq!(parse_operand("+3"), Ok(3));
        assert_eq!(parse_operand("-2"), Ok(-2));
        assert_eq!(parse_operand("1_000"), Ok(1000), "подчёркивание как в литералах `calk`");
        assert_eq!(parse_operand("9223372036854775807"), Ok(i64::MAX));
        assert_eq!(parse_operand("-9223372036854775808"), Ok(i64::MIN));

        for text in ["", "1.5", "abc", "0x10", "1e3", "-", "--1", "9223372036854775808"] {
            assert_eq!(
                parse_operand(text).unwrap_err(),
                CalcError::InvalidNumber(text.to_owned()),
                "для {text:?}"
            );
        }
    }

    /// Отрицательный показатель — та же ошибка, что у оператора `^` (код 7).
    #[test]
    fn pow_command_negative_exponent_matches_operator() {
        for arguments in [["pow", "5", "-1"], ["pow", "0", "-3"]] {
            let error = dispatch(arguments).expect_err("ожидалась ошибка показателя");
            let exponent: i64 = arguments[2].parse().expect("операнд — число");
            assert_eq!(error, CalcError::NegativeExponent(exponent), "для {arguments:?}");
            assert_eq!(error.exit_code(), 7, "для {arguments:?}");
        }
    }

    /// `pow` совпадает с оператором `^` на всём подтверждённом диапазоне.
    #[test]
    fn pow_command_matches_power_operator() {
        for base in -12i64..=12 {
            for exponent in 0i64..=8 {
                let arguments = [
                    POW_COMMAND.to_owned(),
                    base.to_string(),
                    exponent.to_string(),
                ];
                assert_eq!(
                    dispatch(arguments.clone()),
                    apply(base, BinOp::Pow, exponent),
                    "для pow {base} {exponent}"
                );
            }
        }

        // Крупные показатели (в том числе за границей `u32::MAX`) — команда и оператор идут
        // через одно ядро [`pow`], поэтому результаты совпадают и там, и там.
        for base in [-60i64, -2, -1, 0, 1, 2, 10, i64::MAX, i64::MIN] {
            for exponent in [62i64, 63, 64, i64::from(u32::MAX), i64::from(u32::MAX) + 1] {
                let arguments = [
                    POW_COMMAND.to_owned(),
                    base.to_string(),
                    exponent.to_string(),
                ];
                assert_eq!(
                    dispatch(arguments),
                    apply(base, BinOp::Pow, exponent),
                    "для pow {base} {exponent}"
                );
            }
        }
    }

    /// Огромный показатель: без зависания и без ложного переполнения (граничный случай ТЗ).
    /// Основания `0`, `1`, `-1` печатают точное значение (код `0`), остальные — `Overflow` (8).
    #[test]
    fn pow_command_huge_exponent_has_no_false_overflow_or_hang() {
        assert_eq!(dispatch_line("pow 0 4294967295"), Ok(0));
        assert_eq!(dispatch_line("pow 0 4294967296"), Ok(0), "итог 0 — не переполнение");
        assert_eq!(dispatch_line("pow 1 9223372036854775807"), Ok(1));
        assert_eq!(dispatch_line("pow -1 9223372036854775807"), Ok(-1), "нечётный");
        assert_eq!(dispatch_line("pow -1 9223372036854775806"), Ok(1), "чётный");

        // |base| >= 2 при показателе > 63 результат заведомо вне i64 — штатный Overflow (8).
        for arguments in [
            ["pow", "2", "4294967296"],
            ["pow", "2", "9223372036854775807"],
            ["pow", "-2", "9223372036854775807"],
            ["pow", "10", "9223372036854775807"],
        ] {
            let error = dispatch(arguments).expect_err("ожидалось переполнение");
            assert_eq!(error, CalcError::Overflow, "для {arguments:?}");
            assert_eq!(error.exit_code(), 8, "для {arguments:?}");
        }
    }

    /// Базовый режим (выражение) не изменился: арность, тексты и классы ошибок прежние.
    #[test]
    fn expression_invocation_behaviour_is_preserved() {
        assert_eq!(
            Command::from_args(["2 ^ 10"]),
            Ok(Command::Expression {
                input: "2 ^ 10".to_owned()
            })
        );
        assert_eq!(dispatch(["2 ^ 10"]), Ok(1024));
        assert_eq!(dispatch(["5 % 2"]), Ok(1));
        assert!(
            matches!(dispatch(["1 2"]), Err(CalcError::Syntax(_))),
            "старый синтаксический класс сохранён"
        );

        assert_eq!(
            dispatch(Vec::<String>::new()).unwrap_err(),
            CalcError::Usage(EXPRESSION_USAGE.to_owned())
        );
        assert_eq!(
            dispatch(["1 + 1", "лишняя"]).unwrap_err(),
            CalcError::Usage(format!("{EXPRESSION_USAGE} (лишний аргумент: лишняя)"))
        );
        assert_eq!(dispatch([""]).err(), Some(CalcError::EmptyExpression));
        // аргумент, похожий на команду, но ею не являющийся, остаётся выражением
        assert_eq!(
            Command::from_args(["pow2 3"]),
            Ok(Command::Expression {
                input: "pow2 3".to_owned()
            })
        );
        assert!(dispatch(["--help"]).is_err(), "флагов у calk нет");
    }

    /// Интроспекция реестра: имя и арность команд.
    #[test]
    fn command_name_and_arity() {
        let pow = Command::Pow { base: 2, exponent: 10 };
        assert_eq!(pow.name(), POW_COMMAND);
        assert_eq!(pow.arity(), POW_ARITY);
        let expression = Command::Expression { input: "1 + 1".to_owned() };
        assert_eq!(expression.name(), "calk");
        assert_eq!(expression.arity(), 1);
    }
}
