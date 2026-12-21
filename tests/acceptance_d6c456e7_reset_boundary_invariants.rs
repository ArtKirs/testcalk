//! Интеграционные тесты KAS-D6C456E7 («Сброс в `calk`») — граничные значения,
//! инвариантность ошибок в сессии и стресс-циклы сброса, часть 7.
//!
//! Трассировка к секции «Критерии приёмки» задачи (нумерация по порядку пунктов):
//!
//! | Критерий | Статус                                                                            | Покрытие |
//! | -------- | ------------------------------------------------------------------------------------ | --------- |
//! | C1       | [уточнить у Оператора] — цели/поведение `reset` не подтверждены                       | HITL#1: интеграционному тесту не подлежит, имитация запрещена |
//! | C2       | [уточнить у Оператора] — сценарий и затрагиваемые данные не согласованы               | негативная граница в `acceptance_d6c456e7_reset_unconfirmed_surface.rs` |
//! | C3       | [уточнить у Оператора] — ожидаемые ошибки сброса не заданы                            | здесь — только негативная граница (`acceptance_c3_session_errors_stay_within_confirmed_contract`: сессионный путь не изобретает новых ошибок) + статическая граница в `acceptance_d6c456e7_reset_unconfirmed_surface.rs` |
//! | C4       | [уточнить у Оператора] — проверяемые AC будут сформулированы после уточнения          | HITL#1, тестируется после принятия AC |
//! | C5       | «статус черновика не является AC; реализация не допускается до HITL#1»                | здесь — три новые границы + четыре файла ранее |
//!
//! Существующее покрытие KAS-D6C456E7 (не дублируется):
//! * `tests/acceptance_d6c456e7_reset_pending.rs` — маркировка черновика в README, отсутствие
//!   CLI-интерфейса, ограниченность точек входа, неизменность подтверждённого ядра;
//! * `tests/acceptance_d6c456e7_reset_draft_boundaries.rs` — локальность сброса, сходимость
//!   примера README, «сбросовые» слова как legacy-ошибки, снимки `evaluate`/`tokenize`;
//! * `tests/acceptance_d6c456e7_reset_surface_guards.rs` — bool-статус, синонимы-точки входа,
//!   маркировка тестов в README, экраны CLI;
//! * `tests/acceptance_d6c456e7_reset_unconfirmed_surface.rs` — контракт ошибок (состав/коды),
//!   in-memory область, stdin/env-триггеры, маркировка кода;
//! * `tests/acceptance_d6c456e7_reset_api_freeze.rs` — заморозка публичной поверхности,
//!   изоляция сессий в потоках;
//! * `tests/acceptance_d6c456e7_reset_invariants_and_freeze.rs` — инварианты смешанной серии,
//!   поверхность типа, зависимости;
//! * `tests/reset.rs` — черновой поведенческий контракт (фиксация ПРЕДПОЛОЖЕНИЯ до HITL#1).
//!
//! Что добавляет этот файл (закрытые пробелы, все — через публичный API crate):
//! 1. `acceptance_c5_session_reset_contract_holds_on_i64_boundary_values` — черновой контракт
//!    сброса на предельных значениях: `i64::MAX`/`i64::MIN` попадают в историю, ошибки границ
//!    (`Overflow`, литерал вне диапазона) не оставляют частичного состояния, сброс очищает
//!    предельную историю без следов (единственный черновой сценарий ранее проверялся на
//!    малых числах);
//! 2. `acceptance_c3_session_errors_stay_within_confirmed_contract` — негативная граница C3:
//!    все 7 подтверждённых классов ошибок достижимы через СЕССИЮ (`Calculator::evaluate`) с
//!    теми же классами/кодами 2–8, что у ядра; ошибка не создаёт сбрасываемого объекта,
//!    `reset` остаётся `bool`-статусом; «ошибка про сброс» не изобретена;
//! 3. `acceptance_c5_full_public_api_snapshot_stable_across_reset_cycles` — снимок ВСЕХ слоёв
//!    публичного API (`tokenize` → `parse` → AST → `eval`, `apply`-матрица по всем `BinOp`
//!    на границах `i64`) побайтово устойчив к сериям черновых сбросов (ранее снимок был только
//!    по `evaluate`/`tokenize`);
//! 4. `acceptance_c5_accumulate_reset_cycles_leave_no_traces` — 64 цикла «накопление → сброс →
//!    повторный сброс» через внешний crate: статус строго `true/false`, сброшенная сессия
//!    во всех циклах равна `default` (скрытый накопитель — счётчик аудита/полигон утечки —
//!    нарушил бы равенство уже в первом цикле).
//!
//! Пункты C1 и C4 тестами НЕ покрыты сознательно: их содержание — решение Оператора на
//! HITL#1; любая проверка поведения сброса до этого решения была бы имитацией критерия
//! приёмки (запрет C5).
//!
//! Примечание окружения: в песочнице пайплайна отсутствуют линковщик (`cc`, `gcc`, `clang`)
//! и musl-std, а в сессии намерения TestAgent недоступно исполнение команд — запуск
//! `cargo test` выполняется в окружении с линковщиком (см. `README.md`, «Примечание
//! окружения»). Это ограничение среды, а не дефект кода.

use calk::{apply, eval, evaluate, parse, tokenize, BinOp, CalcError, Calculator};

// ---------------------------------------------------------------------------
// C5: черновой контракт сброса на предельных значениях i64
// ---------------------------------------------------------------------------

/// C5: предельные значения `i64` проходят через сессию и сброс так же, как обычные:
/// границы попадают в историю, граничные ошибки (`Overflow`, литерал вне диапазона,
/// отрицание `i64::MIN`) не изменяют состояние, сброс очищает предельную историю без
/// следов, повторный сброс — no-op. Ядро на границах не затронуто.
#[test]
fn acceptance_c5_session_reset_contract_holds_on_i64_boundary_values() {
    let mut calculator = Calculator::new();

    // 1) Границы диапазона — обычные успешные значения сессии (включая запись с `_`).
    assert_eq!(
        calculator.evaluate("9_223_372_036_854_775_807"),
        Ok(i64::MAX),
        "предельный литерал с подчёркиваниями входит в сессию"
    );
    assert_eq!(calculator.evaluate("9223372036854775807"), Ok(i64::MAX));
    assert_eq!(calculator.evaluate("0 - 9223372036854775807 - 1"), Ok(i64::MIN));
    assert_eq!(calculator.last_result(), Some(i64::MIN));
    assert_eq!(
        calculator.history(),
        &[i64::MAX, i64::MAX, i64::MIN][..],
        "предельные значения записаны в историю хронологически"
    );

    // 2) Граничные ошибки состояние не меняют (инвариант C3 на экстремальных данных).
    assert_eq!(
        calculator.evaluate("9223372036854775807 + 1"),
        Err(CalcError::Overflow)
    );
    assert_eq!(
        calculator.evaluate("-9223372036854775808"),
        Err(CalcError::InvalidNumber("9223372036854775808".to_owned())),
        "литерал вне i64 — прежний InvalidNumber, без частичного состояния"
    );
    assert_eq!(
        calculator.evaluate("-(0 - 9223372036854775807 - 1)"),
        Err(CalcError::Overflow),
        "отрицание i64::MIN — Overflow как в ядре"
    );
    assert_eq!(
        calculator.history(),
        &[i64::MAX, i64::MAX, i64::MIN][..],
        "граничные ошибки изменили историю"
    );
    assert_eq!(calculator.last_result(), Some(i64::MIN));

    // 3) Предельное состояние сбрасывается целиком: статус true, затем no-op false.
    assert!(calculator.reset(), "непустая предельная сессия — true");
    assert!(calculator.is_empty());
    assert_eq!(calculator.last_result(), None);
    assert_eq!(calculator.history(), &[][..]);
    assert_eq!(calculator, Calculator::default(), "сброс предельной сессии оставил следы");
    assert!(!calculator.reset(), "повторный сброс — no-op");

    // 4) Сессия пригодна после сброса; подтверждённое ядро на границах не изменилось.
    assert_eq!(calculator.evaluate("2 ^ 62"), Ok(4_611_686_018_427_387_904));
    assert_eq!(
        calculator.history(),
        &[4_611_686_018_427_387_904][..],
        "история после сброса начинается заново"
    );
    assert_eq!(evaluate("2 ^ 62"), Ok(4_611_686_018_427_387_904));
    assert_eq!(evaluate("9223372036854775807 + 1"), Err(CalcError::Overflow));
}

// ---------------------------------------------------------------------------
// C3 (негативная граница): сессионный путь не изобретает ошибок сброса
// ---------------------------------------------------------------------------

/// C3: ожидаемые ошибки сброса ТЗ не заданы — значит сессия обязана порождать ровно
/// подтверждённые классы ядра с подтверждёнными кодами 2–8, а ошибка вычисления не создаёт
/// «сбрасываемого объекта»: сессия с ошибками эквивалентна свежей, `reset` остаётся
/// `bool`-статусом `false` и не возвращает ошибку. Появление нового класса, нулевого или
/// повторяющегося кода на сессионном пути = реализация неподтверждённой части C3 до HITL#1.
#[test]
fn acceptance_c3_session_errors_stay_within_confirmed_contract() {
    let cases: &[(&str, u8)] = &[
        ("", 2),
        ("1.5", 3),
        ("0 %", 4),
        ("6 / 0", 5),
        ("7 % 0", 6),
        ("5 ^ -1", 7),
        ("2 ^ 1000", 8),
    ];

    let mut observed_codes = Vec::new();
    for (expression, expected_code) in cases {
        let mut calculator = Calculator::new();
        let error = calculator
            .evaluate(expression)
            .expect_err("для {expression:?} ожидался подтверждённый класс ошибки");

        // Класс — из подтверждённой таблицы, тот же, что у свободного API.
        match *expression {
            "" => assert_eq!(error, CalcError::EmptyExpression, "для {expression:?}"),
            "1.5" => assert_eq!(
                error,
                CalcError::InvalidNumber("1.5".to_owned()),
                "для {expression:?}"
            ),
            "0 %" => assert!(
                matches!(error, CalcError::Syntax(_)),
                "для {expression:?} ожидался Syntax, получено {error:?}"
            ),
            "6 / 0" => assert_eq!(error, CalcError::DivisionByZero, "для {expression:?}"),
            "7 % 0" => assert_eq!(error, CalcError::RemainderByZero, "для {expression:?}"),
            "5 ^ -1" => assert_eq!(error, CalcError::NegativeExponent(-1), "для {expression:?}"),
            _ => assert_eq!(error, CalcError::Overflow, "для {expression:?}"),
        }
        assert_eq!(error.exit_code(), *expected_code, "код для {expression:?}");
        assert_ne!(error.exit_code(), 0, "нулевой код для {expression:?}");

        // Тот же исход у свободного API — сессия не исказила контракт ядра.
        assert_eq!(evaluate(expression).expect_err("ожидалась ошибка"), error);

        // Ошибка не создаёт состояния: сессия эквивалентна свежей, сброс — no-op false.
        assert!(calculator.is_empty(), "для {expression:?}");
        assert_eq!(calculator, Calculator::default(), "для {expression:?}");
        assert!(
            !calculator.reset(),
            "{expression:?}: ошибка не породила сбрасываемый объект — статус false"
        );
        observed_codes.push(*expected_code);
    }

    // Коды подтверждённого набора различны и покрывают ровно 2–8 (ничего не добавлено).
    let mut unique = observed_codes.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(observed_codes, unique, "коды ошибок на сессионном пути не уникальны");
    assert_eq!(observed_codes, vec![2u8, 3, 4, 5, 6, 7, 8]);

    // Смешанный случай: успех после ошибок создаёт объект — сброс возвращает true и чистит.
    let mut calculator = Calculator::new();
    assert!(calculator.evaluate("7 % 0").is_err());
    assert!(calculator.evaluate("5 ^ -1").is_err());
    assert_eq!(calculator.evaluate("40 + 2"), Ok(42));
    assert!(calculator.reset(), "успех создал состояние — true");
    assert!(calculator.is_empty());
    assert_eq!(calculator, Calculator::default());
}

// ---------------------------------------------------------------------------
// C5: снимок всех слоёв публичного API устойчив к сериям черновых сбросов
// ---------------------------------------------------------------------------

const SNAPSHOT_EXPRESSIONS: &[&str] = &[
    "5 % 2",
    "2 ^ 3",
    "1_000 + 1",
    "2**10",
    "-2 ^ 2",
    "7 % -2",
    "(1 + 2) * 3 ^ 2",
    "6 / 4",
    "0 ^ 0",
    "2 ^ 62",
    "9223372036854775807",
    "9223372036854775808",
    "5 ^ -1",
    "0 %",
    "1__000",
    "(1 + 2",
    "",
    "   ",
];

/// Стабильный снимок исхода выражения на ВСЕХ слоях публичного API:
/// лексер (`tokenize`), дерево (`parse`), вычисление дерева (`eval`), свободный сервис
/// (`evaluate`). Сравнение — через Debug-представления, без доступа к внутренностям.
fn full_api_outcome(expression: &str) -> String {
    let tokens = tokenize(expression);
    let tree = parse(expression);
    let from_tree = match tree.as_ref() {
        Ok(parsed) => format!("{:?}", eval(parsed)),
        Err(error) => format!("Err({error:?})"),
    };
    let free = evaluate(expression);
    format!(
        "{expression:?} | tokens {tokens:?} | ast {tree:?} | eval {from_tree} | evaluate {free:?}"
    )
}

/// Матрица `apply` по всем подтверждённым `BinOp` на граничных операндах (`i64::MIN/MAX`,
/// нулевой делитель, показатель за пределами цикла) — заморозка точечной семантики
/// операторов вокруг черновых сбросов.
fn apply_matrix() -> Vec<String> {
    const OPERATORS: &[BinOp] = &[
        BinOp::Add,
        BinOp::Sub,
        BinOp::Mul,
        BinOp::Div,
        BinOp::Rem,
        BinOp::Pow,
    ];
    const OPERANDS: &[(i64, i64)] = &[
        (i64::MAX, 1),
        (i64::MIN, -1),
        (0, 0),
        (7, 2),
        (-7, -2),
        (2, 63),
    ];

    let mut rows = Vec::new();
    for operator in OPERATORS {
        for (left, right) in OPERANDS {
            let outcome = apply(*left, *operator, *right);
            rows.push(format!("{left} {operator:?} {right} => {outcome:?}"));
        }
    }
    rows
}

/// C5: после серий черновых сбросов (непустые/пустые сессии, сессии только с ошибками)
/// снимки публичного ядра — `tokenize`/`parse`/AST/`eval`/`evaluate` и матрица `apply` —
/// побайтово равны снимкам «до». Черновик KAS-D6C456E7 не вносит скрытых побочных эффектов
/// ни в один слой API (дополняет C5-8, где снимок был только по `evaluate`/`tokenize`).
#[test]
fn acceptance_c5_full_public_api_snapshot_stable_across_reset_cycles() {
    let before: Vec<String> = SNAPSHOT_EXPRESSIONS
        .iter()
        .map(|expression| full_api_outcome(expression))
        .collect();
    let matrix_before = apply_matrix();

    // Нагружаем черновой сброс: рабочие циклы + сессия только с ошибками.
    let mut busy = Calculator::new();
    let mut only_errors = Calculator::new();
    for round in 0..8 {
        assert_eq!(busy.evaluate("2 ^ 10"), Ok(1024), "цикл {round}");
        assert_eq!(busy.evaluate("9223372036854775807"), Ok(i64::MAX), "цикл {round}");
        assert!(busy.reset(), "цикл {round}: непустая сессия — true");
        assert!(!busy.reset(), "цикл {round}: повторный сброс — no-op");
        assert!(only_errors.evaluate("7 % 0").is_err(), "цикл {round}");
        assert!(
            !only_errors.reset(),
            "цикл {round}: ошибки не создают объект сброса"
        );
    }

    let after: Vec<String> = SNAPSHOT_EXPRESSIONS
        .iter()
        .map(|expression| full_api_outcome(expression))
        .collect();
    assert_eq!(
        before, after,
        "исходы публичного API разошлись после черновых сбросов — в ядре появились побочные \
         эффекты неподтверждённой реализации"
    );
    assert_eq!(
        matrix_before,
        apply_matrix(),
        "семантика операторов (apply) изменилась после черновых сбросов"
    );
}

// ---------------------------------------------------------------------------
// C5: длинные циклы «накопление → сброс» не оставляют накопленных следов
// ---------------------------------------------------------------------------

/// C5: 64 цикла через публичный API внешнего крата: в каждом цикле история строго
/// `[8, round % 7]`, статус сброса строго `true`, повторный — `false`, сброшенная сессия
/// равна `Calculator::default()` (скрытый накопитель — счётчик сбросов/аудит-поле — сломал
/// бы равенство), ядро после всех циклов отвечает как до. Закрепляет «аудит/журнал не
/// реализованы» (README, «Что сознательно не сделано до решения Оператора») поведенчески.
#[test]
fn acceptance_c5_accumulate_reset_cycles_leave_no_traces() {
    let mut calculator = Calculator::new();
    let empty = Calculator::new();

    for round in 0..64i64 {
        assert_eq!(calculator.evaluate("2 ^ 3"), Ok(8), "цикл {round}");
        assert_eq!(
            calculator.evaluate(&format!("{round} % 7")),
            Ok(round % 7),
            "цикл {round}"
        );
        assert_eq!(
            calculator.history(),
            &[8, round % 7][..],
            "цикл {round}: история не ограничена состоянием предыдущих циклов"
        );

        assert!(calculator.reset(), "цикл {round}: непустая сессия — true");
        assert!(calculator.is_empty(), "цикл {round}");
        assert_eq!(
            calculator, empty,
            "цикл {round}: сброшенная сессия отличается от свежей — появились скрытые следы"
        );
        assert!(!calculator.reset(), "цикл {round}: повторный сброс — false");
        assert_eq!(calculator, empty, "цикл {round}");
    }

    // Подтверждённое ядро после 64 циклов черновых сбросов неизменно.
    assert_eq!(evaluate("1_000 + 1"), Ok(1001));
    assert_eq!(evaluate("2**10"), Ok(1024));
    assert_eq!(evaluate("7 % 0"), Err(CalcError::RemainderByZero));
}
