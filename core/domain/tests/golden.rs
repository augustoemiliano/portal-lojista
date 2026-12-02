//! Golden numbers from `docs/api/openapi.yaml` examples and `prototype/index.html`
//! (today = 2026-11-25).
#![allow(clippy::unwrap_used)]

mod common;

use common::{date, padrao, padrao_20260301};
use domain::anticipation::{self, Selection};
use domain::ledger::{EntryKind, Ledger};
use domain::rates::{Brand, BrandGroup, PaymentMethod, Product, Settlement};
use domain::sale::{Installment, InstallmentId, InstallmentStatus, NewSale, Sale};
use domain::schedule::{DayStatus, receivables};
use domain::{Bp, Cents, DomainError};
use time::Date;

fn c(cents: i64) -> Cents {
    Cents::new(cents)
}

fn sale(id: &str, on: Date, brand: Brand, method: PaymentMethod, n: u32, gross: i64) -> Sale {
    let new = NewSale {
        id: id.into(),
        sale_date: on,
        brand,
        payment_method: method,
        installment_count: n,
        gross: c(gross),
    };
    Sale::create(new, &padrao()).unwrap()
}

fn today() -> Date {
    date(2026, 11, 25)
}

/// (gross, fee, net, due_date) of each installment.
fn parts(s: &Sale) -> Vec<(i64, i64, i64, Date)> {
    s.installments
        .iter()
        .map(|i| (i.gross.get(), i.fee.get(), i.net.get(), i.due_date))
        .collect()
}

#[test]
fn visa_credit_3x_420_00() {
    let s = sale(
        "sal_20261125_1432",
        today(),
        Brand::Visa,
        PaymentMethod::Credit,
        3,
        42000,
    );
    assert_eq!(s.product, Product::Credit2To6);
    assert_eq!(s.fee_bp, Bp::new(370));
    assert_eq!((s.fee, s.net), (c(1554), c(40446)));
    assert_eq!(s.rate_table_version_id, "rtv_padrao_20260901");
    assert!(!s.remainder_in_first_installment());
    // Every 30 days, as in the contract example `SaleToday3x`; the 2nd base date,
    // 2027-01-24, is a Sunday and moves to Monday.
    assert_eq!(
        parts(&s),
        vec![
            (14000, 518, 13482, date(2026, 12, 25)),
            (14000, 518, 13482, date(2027, 1, 25)),
            (14000, 518, 13482, date(2027, 2, 23)),
        ]
    );
}

#[test]
fn pix_89_90_lands_the_same_day() {
    let s = sale(
        "sal_20261125_1310",
        today(),
        Brand::Pix,
        PaymentMethod::Pix,
        1,
        8990,
    );
    assert_eq!((s.fee_bp, s.fee, s.net), (Bp::new(100), c(90), c(8900)));
    assert_eq!(parts(&s), vec![(8990, 90, 8900, today())]);
}

#[test]
fn mastercard_debit_156_00_lands_next_day() {
    let s = sale(
        "sal_20261125_1147",
        today(),
        Brand::Mastercard,
        PaymentMethod::Debit,
        1,
        15600,
    );
    assert_eq!((s.fee_bp, s.fee, s.net), (Bp::new(149), c(232), c(15368)));
    assert_eq!(parts(&s), vec![(15600, 232, 15368, date(2026, 11, 26))]);
}

/// The debit installments of the contract examples (`ReceivablesWeek`, `Ledger`): the next
/// business day, so a Friday sale lands on Monday.
#[test]
fn debit_examples_land_on_the_next_business_day() {
    let rows = [
        (
            "sal_20261120_17760",
            date(2026, 11, 20),
            Brand::Elo,
            17760,
            date(2026, 11, 23),
            300,
        ),
        (
            "sal_20261123_23760",
            date(2026, 11, 23),
            Brand::Visa,
            23760,
            date(2026, 11, 24),
            354,
        ),
        (
            "sal_20261124_23350",
            date(2026, 11, 24),
            Brand::Visa,
            23350,
            date(2026, 11, 25),
            348,
        ),
        (
            "sal_20261125_1147",
            today(),
            Brand::Mastercard,
            15600,
            date(2026, 11, 26),
            232,
        ),
    ];
    for (id, sold, brand, gross, due, fee) in rows {
        let s = sale(id, sold, brand, PaymentMethod::Debit, 1, gross);
        assert_eq!(parts(&s), vec![(gross, fee, gross - fee, due)], "{id}");
    }
}

#[test]
fn elo_credit_one_shot_310_00() {
    let s = sale(
        "sal_20261125_1005",
        today(),
        Brand::Elo,
        PaymentMethod::Credit,
        1,
        31000,
    );
    assert_eq!((s.fee_bp, s.fee, s.net), (Bp::new(309), c(958), c(30042)));
    assert_eq!(parts(&s), vec![(31000, 958, 30042, date(2026, 12, 25))]);
}

#[test]
fn visa_credit_6x_864_10_leftover_on_first_installment() {
    let s = sale(
        "sal_20261125_0921",
        today(),
        Brand::Visa,
        PaymentMethod::Credit,
        6,
        86410,
    );
    assert_eq!((s.fee_bp, s.fee, s.net), (Bp::new(370), c(3197), c(83213)));
    assert!(s.remainder_in_first_installment());
    let p = parts(&s);
    assert_eq!((p[0].0, p[0].1, p[0].2), (14405, 532, 13873));
    for rest in &p[1..] {
        assert_eq!((rest.0, rest.1, rest.2), (14401, 533, 13868));
    }
}

#[test]
fn old_sale_keeps_the_version_in_force_on_its_date() {
    // Contract example `SaleOldTable12x`: 4,40% from the previous version, not today's 4,20%.
    let s = sale(
        "sal_20260530_553200",
        date(2026, 5, 30),
        Brand::Mastercard,
        PaymentMethod::Credit,
        12,
        553200,
    );
    assert_eq!(s.rate_table_version_id, "rtv_padrao_20260301");
    assert_eq!(
        (s.fee_bp, s.fee, s.net),
        (Bp::new(440), c(24341), c(528859))
    );
    assert!(s.remainder_in_first_installment());
    let p = parts(&s);
    assert_eq!((p[0].0, p[0].1, p[0].2), (46100, 2022, 44078));
    for rest in &p[1..] {
        assert_eq!((rest.0, rest.1, rest.2), (46100, 2029, 44071));
    }
    // Due dates of the contract example, every 30 days from the sale; #4, #7 and #11 fall on
    // a weekend and move to Monday. Installment 6 is the one in `AnticipatableInstallments`.
    let due: Vec<Date> = p.iter().map(|x| x.3).collect();
    assert_eq!(
        due,
        vec![
            date(2026, 6, 29),
            date(2026, 7, 29),
            date(2026, 8, 28),
            date(2026, 9, 28),
            date(2026, 10, 27),
            date(2026, 11, 26),
            date(2026, 12, 28),
            date(2027, 1, 25),
            date(2027, 2, 24),
            date(2027, 3, 26),
            date(2027, 4, 26),
            date(2027, 5, 25),
        ]
    );
}

#[test]
fn calculator_500_00_credit_2_to_6_visa_mastercard() {
    let table = padrao();
    let q = table
        .version_at(today())
        .unwrap()
        .quote(
            c(50000),
            Product::Credit2To6,
            Some(BrandGroup::VisaMastercard),
        )
        .unwrap();
    assert_eq!(
        (q.pricing.fee_bp, q.pricing.fee, q.pricing.net),
        (Bp::new(370), c(1850), c(48150))
    );
    assert_eq!(q.settlement, Settlement::InstallmentEvery30Days);
    assert_eq!(q.rate_table_version_id, "rtv_padrao_20260901");
}

#[test]
fn version_rules() {
    let mut table = padrao();
    assert_eq!(
        table.version_at(date(2026, 8, 31)).unwrap().id,
        "rtv_padrao_20260301"
    );
    assert_eq!(
        table.version_at(date(2026, 9, 1)).unwrap().id,
        "rtv_padrao_20260901"
    );
    assert_eq!(
        table.version_at(date(2026, 2, 28)),
        Err(DomainError::NoVersionInForce(date(2026, 2, 28)))
    );
    assert_eq!(
        table.effective_to("rtv_padrao_20260301"),
        Some(date(2026, 8, 31))
    );
    assert_eq!(table.effective_to("rtv_padrao_20260901"), None);
    assert_eq!(table.versions()[1].rates.anticipation_monthly, Bp::new(199));

    let mut same_day = padrao_20260301();
    same_day.id = "rtv_other".into();
    assert_eq!(
        table.add_version(same_day),
        Err(DomainError::DuplicateEffectiveFrom(date(2026, 3, 1)))
    );
}

fn expected(sale_id: &str, number: u32, due: Date, net: i64) -> Installment {
    Installment {
        id: InstallmentId {
            sale_id: sale_id.into(),
            number,
        },
        installment_count: number,
        due_date: due,
        status: InstallmentStatus::Expected,
        gross: c(net),
        fee: Cents::ZERO,
        net: c(net),
    }
}

/// The installments behind the contract example `SimulationUntilFriday`, plus some that
/// must stay out of it.
fn book() -> Vec<Installment> {
    let thu = date(2026, 11, 26);
    let fri = date(2026, 11, 27);
    let mut received = expected("sal_received", 1, thu, 50000);
    received.status = InstallmentStatus::Received;
    vec![
        expected("sal_20261027_99680", 1, thu, 96799),
        expected("sal_20260530_553200", 6, thu, 44071),
        expected("sal_20261027_52520", 1, thu, 51002),
        expected("sal_20260927_81000", 2, thu, 38920),
        expected("sal_20260829_126000", 3, fri, 40362),
        expected("sal_20260928_318000", 2, fri, 61246),
        expected("sal_20261028_35010", 1, fri, 33998),
        expected("sal_20261028_93600", 1, fri, 44975),
        expected("sal_due_today", 1, today(), 10000),
        expected("sal_next_week", 1, date(2026, 11, 30), 30800),
        received,
    ]
}

#[test]
fn simulation_until_friday() {
    let sim = anticipation::simulate(
        &book(),
        today(),
        Bp::new(199),
        &Selection::Until(date(2026, 11, 27)),
    )
    .unwrap();
    assert_eq!(sim.installment_count, 8);
    assert_eq!(
        (sim.face_value, sim.cost, sim.net),
        (c(411373), c(393), c(410980))
    );
    assert_eq!((sim.days_ahead_min, sim.days_ahead_max), (1, 2));
    let costs: Vec<(i64, i64, i64)> = sim
        .installments
        .iter()
        .map(|i| (i.days_ahead, i.cost.get(), i.net.get()))
        .collect();
    assert_eq!(
        costs,
        vec![
            (1, 64, 96735),
            (1, 29, 44042),
            (1, 34, 50968),
            (1, 26, 38894),
            (2, 54, 40308),
            (2, 81, 61165),
            (2, 45, 33953),
            (2, 60, 44915),
        ]
    );
}

#[test]
fn simulation_by_days_and_by_installments() {
    let book = book();
    let by_day = anticipation::simulate(
        &book,
        today(),
        Bp::new(199),
        &Selection::Days(vec![date(2026, 11, 30)]),
    )
    .unwrap();
    assert_eq!((by_day.installment_count, by_day.days_ahead_min), (1, 5));

    let id = |s: &str, n| InstallmentId {
        sale_id: s.into(),
        number: n,
    };
    let picked = Selection::Installments(vec![
        id("sal_20261027_99680", 1),
        id("sal_20260928_318000", 2),
    ]);
    let sim = anticipation::simulate(&book, today(), Bp::new(199), &picked).unwrap();
    assert_eq!((sim.face_value, sim.cost), (c(96799 + 61246), c(64 + 81)));

    for blocked in ["sal_due_today", "sal_received", "sal_missing"] {
        let bad = Selection::Installments(vec![id(blocked, 1)]);
        assert_eq!(
            anticipation::simulate(&book, today(), Bp::new(199), &bad),
            Err(DomainError::NotAnticipatable(id(blocked, 1)))
        );
    }
    assert_eq!(
        anticipation::simulate(
            &book,
            today(),
            Bp::new(199),
            &Selection::Days(vec![date(2026, 12, 25)])
        ),
        Err(DomainError::EmptySelection)
    );
}

#[test]
fn anticipation_history_costs() {
    // `AnticipationHistory` keeps only totals: 3 installments, R$ 1.240,00 face, cost 9,87
    // on 12/11 and 5 installments, R$ 2.315,50, cost 23,04 on 28/10. With the formula they
    // match a weighted 12 and 15 days ahead at 1,99% a month.
    assert_eq!(anticipation::cost(c(124000), Bp::new(199), 12), Ok(c(987)));
    assert_eq!(anticipation::cost(c(231550), Bp::new(199), 15), Ok(c(2304)));
}

#[test]
fn anticipation_cost_cannot_take_the_whole_installment() {
    // 20% a month (the contract maximum) for 150 days is 100% of the face value.
    let far = vec![expected("sal_far", 1, date(2027, 4, 24), 10000)];
    assert_eq!(
        anticipation::simulate(
            &far,
            today(),
            Bp::new(2000),
            &Selection::Until(date(2027, 12, 31))
        ),
        Err(DomainError::CostNotBelowFaceValue(far[0].id.clone()))
    );
}

#[test]
fn confirm_marks_installments_and_posts_to_the_ledger() {
    let mut book = book();
    let sim = anticipation::simulate(
        &book,
        today(),
        Bp::new(199),
        &Selection::Until(date(2026, 11, 27)),
    )
    .unwrap();
    let done = anticipation::confirm(&mut book, &sim).unwrap();
    assert_eq!(
        (done.credited_on, done.face_value, done.cost, done.net),
        (today(), c(411373), c(393), c(410980))
    );

    let anticipated = book
        .iter()
        .filter(|i| i.status == InstallmentStatus::Anticipated)
        .count();
    assert_eq!(anticipated, 8);

    let mut ledger = Ledger::new();
    ledger.post_anticipation(&done).unwrap();
    let kinds: Vec<(EntryKind, i64, i64)> = ledger
        .entries()
        .iter()
        .map(|e| (e.kind, e.amount.get(), e.balance_after.get()))
        .collect();
    assert_eq!(
        kinds,
        vec![
            (EntryKind::AnticipationCredit, 411373, 411373),
            (EntryKind::AnticipationFee, -393, 410980),
        ]
    );

    // Confirming the same simulation again: the installments are no longer expected.
    assert_eq!(
        anticipation::confirm(&mut book, &sim),
        Err(DomainError::SimulationStale(
            sim.installments[0].installment_id.clone()
        ))
    );
}

#[test]
fn ledger_running_balance_from_the_csv_example() {
    let mut ledger = Ledger::new();
    let on = date(2026, 11, 23);
    for amount in [41216, 28842, 17460] {
        ledger
            .post(on, EntryKind::InstallmentSettlement, c(amount))
            .unwrap();
    }
    let balances: Vec<i64> = ledger
        .entries()
        .iter()
        .map(|e| e.balance_after.get())
        .collect();
    assert_eq!(balances, vec![41216, 70058, 87518]);
    assert_eq!(ledger.balance(), c(87518));

    assert_eq!(
        ledger.post(on, EntryKind::AnticipationFee, c(10)),
        Err(DomainError::WrongSign)
    );
    assert_eq!(
        ledger.post(date(2026, 11, 22), EntryKind::InstallmentSettlement, c(10)),
        Err(DomainError::LedgerOutOfOrder {
            last: on,
            posted_on: date(2026, 11, 22)
        })
    );
    assert_eq!(ledger.balance(), c(87518));
}

#[test]
fn receivables_week_by_day() {
    let mut book = book();
    book[10].due_date = date(2026, 11, 24); // the received one, yesterday
    let week = receivables(&book, date(2026, 11, 23), date(2026, 11, 27), today(), None).unwrap();
    let days: Vec<(Date, DayStatus, i64, usize)> = week
        .days
        .iter()
        .map(|d| (d.date, d.status, d.total_net.get(), d.installments.len()))
        .collect();
    assert_eq!(
        days,
        vec![
            (date(2026, 11, 24), DayStatus::Received, 50000, 1),
            (date(2026, 11, 25), DayStatus::Today, 10000, 1),
            (date(2026, 11, 26), DayStatus::Expected, 230792, 4),
            (date(2026, 11, 27), DayStatus::Expected, 180581, 4),
        ]
    );
    assert_eq!(week.total_net, c(50000 + 10000 + 230792 + 180581));

    let only_received = receivables(
        &book,
        date(2026, 11, 23),
        date(2026, 11, 27),
        today(),
        Some(InstallmentStatus::Received),
    )
    .unwrap();
    assert_eq!(
        (only_received.days.len(), only_received.total_net),
        (1, c(50000))
    );

    assert_eq!(
        receivables(&book, date(2026, 11, 27), date(2026, 11, 23), today(), None),
        Err(DomainError::InvalidRange {
            from: date(2026, 11, 27),
            to: date(2026, 11, 23)
        })
    );
}

/// Every credit installment of the contract example `ReceivablesWeek`, rebuilt from its sale:
/// same due date (sale date + 30 × n), gross, fee and net.
#[test]
fn receivables_week_example_matches_the_core() {
    type Row = (
        &'static str,
        (i32, u8, u8),
        Brand,
        u32,
        i64,
        u32,
        (i32, u8, u8),
        (i64, i64, i64),
    );
    let rows: [Row; 16] = [
        (
            "sal_20260924_128400",
            (2026, 9, 24),
            Brand::Visa,
            3,
            128400,
            2,
            (2026, 11, 23),
            (42800, 1584, 41216),
        ),
        (
            "sal_20261024_59900",
            (2026, 10, 24),
            Brand::Mastercard,
            2,
            59900,
            1,
            (2026, 11, 23),
            (29950, 1108, 28842),
        ),
        (
            "sal_20260626_153000",
            (2026, 6, 26),
            Brand::Mastercard,
            6,
            153000,
            5,
            (2026, 11, 23),
            (25500, 995, 24505),
        ),
        (
            "sal_20260826_329000",
            (2026, 8, 26),
            Brand::Mastercard,
            10,
            329000,
            3,
            (2026, 11, 24),
            (32900, 1448, 31452),
        ),
        (
            "sal_20261025_44280",
            (2026, 10, 25),
            Brand::Visa,
            1,
            44280,
            1,
            (2026, 11, 24),
            (44280, 1280, 43000),
        ),
        (
            "sal_20260926_216600",
            (2026, 9, 26),
            Brand::Mastercard,
            4,
            216600,
            2,
            (2026, 11, 25),
            (54150, 2004, 52146),
        ),
        (
            "sal_20260728_242100",
            (2026, 7, 28),
            Brand::Visa,
            6,
            242100,
            4,
            (2026, 11, 25),
            (40350, 1574, 38776),
        ),
        (
            "sal_20261026_85800",
            (2026, 10, 26),
            Brand::Elo,
            3,
            85800,
            1,
            (2026, 11, 25),
            (28600, 1114, 27486),
        ),
        (
            "sal_20261027_99680",
            (2026, 10, 27),
            Brand::Visa,
            1,
            99680,
            1,
            (2026, 11, 26),
            (99680, 2881, 96799),
        ),
        (
            "sal_20260530_553200",
            (2026, 5, 30),
            Brand::Mastercard,
            12,
            553200,
            6,
            (2026, 11, 26),
            (46100, 2029, 44071),
        ),
        (
            "sal_20261027_52520",
            (2026, 10, 27),
            Brand::Mastercard,
            1,
            52520,
            1,
            (2026, 11, 26),
            (52520, 1518, 51002),
        ),
        (
            "sal_20260927_81000",
            (2026, 9, 27),
            Brand::Elo,
            2,
            81000,
            2,
            (2026, 11, 26),
            (40500, 1580, 38920),
        ),
        (
            "sal_20260829_126000",
            (2026, 8, 29),
            Brand::Visa,
            3,
            126000,
            3,
            (2026, 11, 27),
            (42000, 1638, 40362),
        ),
        (
            "sal_20260928_318000",
            (2026, 9, 28),
            Brand::Mastercard,
            5,
            318000,
            2,
            (2026, 11, 27),
            (63600, 2354, 61246),
        ),
        (
            "sal_20261028_35010",
            (2026, 10, 28),
            Brand::Visa,
            1,
            35010,
            1,
            (2026, 11, 27),
            (35010, 1012, 33998),
        ),
        (
            "sal_20261028_93600",
            (2026, 10, 28),
            Brand::Hipercard,
            2,
            93600,
            1,
            (2026, 11, 27),
            (46800, 1825, 44975),
        ),
    ];
    for (id, (y, m, d), brand, count, sale_gross, number, (dy, dm, dd), money) in rows {
        let s = sale(
            id,
            date(y, m, d),
            brand,
            PaymentMethod::Credit,
            count,
            sale_gross,
        );
        let inst = &s.installments[number as usize - 1];
        assert_eq!(inst.due_date, date(dy, dm, dd), "{id} #{number} due date");
        assert_eq!(
            (inst.gross.get(), inst.fee.get(), inst.net.get()),
            money,
            "{id} #{number} money"
        );
    }
}
