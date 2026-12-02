//! Invariants of the money rules, checked with random inputs.
#![allow(clippy::unwrap_used, clippy::arithmetic_side_effects)]

mod common;

use common::{date, padrao};
use domain::anticipation::{self, Selection};
use domain::ledger::{EntryKind, Ledger};
use domain::rates::{Brand, PaymentMethod, RateTable};
use domain::sale::{NewSale, Sale};
use domain::{Bp, Cents};
use proptest::prelude::*;
use time::{Date, Duration, Weekday};

/// The contract's quote limit: 1 cent to R$ 1.000.000,00.
const MAX_GROSS: i64 = 100_000_000;

fn any_sale() -> impl Strategy<Value = NewSale> {
    let method = prop_oneof![
        (Just(PaymentMethod::Credit), 1u32..=12),
        (Just(PaymentMethod::Debit), Just(1u32)),
        (Just(PaymentMethod::Pix), Just(1u32)),
    ];
    let card = prop_oneof![
        Just(Brand::Visa),
        Just(Brand::Mastercard),
        Just(Brand::Elo),
        Just(Brand::Hipercard)
    ];
    (method, card, 1..=MAX_GROSS, 0i64..365).prop_map(|((m, n), card, gross, offset)| NewSale {
        id: "sal".into(),
        sale_date: date(2026, 3, 1) + Duration::days(offset),
        brand: if m == PaymentMethod::Pix {
            Brand::Pix
        } else {
            card
        },
        payment_method: m,
        installment_count: n,
        gross: Cents::new(gross),
    })
}

fn sum(values: impl Iterator<Item = Cents>) -> i64 {
    values.map(Cents::get).sum()
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn installments_add_up_to_the_sale(new in any_sale()) {
        let s = Sale::create(new, &padrao()).unwrap();
        prop_assert_eq!(s.net.get(), s.gross.get() - s.fee.get());
        prop_assert_eq!(sum(s.installments.iter().map(|i| i.gross)), s.gross.get());
        prop_assert_eq!(sum(s.installments.iter().map(|i| i.net)), s.net.get());
        prop_assert_eq!(sum(s.installments.iter().map(|i| i.fee)), s.fee.get());
        for i in &s.installments {
            prop_assert_eq!(i.net.get(), i.gross.get() - i.fee.get());
        }
        // Leftover cents only on the 1st installment.
        let rest = &s.installments[1..];
        prop_assert!(rest.iter().all(|i| i.gross == rest[0].gross && i.net == rest[0].net));
    }

    #[test]
    fn debit_lands_on_the_next_weekday(offset in 0i64..3650, gross in 1..=MAX_GROSS) {
        let sale_date = date(2026, 3, 1) + Duration::days(offset);
        let new = NewSale {
            id: "sal".into(),
            sale_date,
            brand: Brand::Visa,
            payment_method: PaymentMethod::Debit,
            installment_count: 1,
            gross: Cents::new(gross),
        };
        let due = Sale::create(new, &padrao()).unwrap().installments[0].due_date;
        let weekend = |d: Date| matches!(d.weekday(), Weekday::Saturday | Weekday::Sunday);
        prop_assert!(!weekend(due));
        prop_assert!(due > sale_date);
        // At most 3 days (Friday -> Monday), and every day skipped is a weekend day.
        let max = if sale_date.weekday() == Weekday::Friday { 3 } else { 2 };
        prop_assert!(due <= sale_date + Duration::days(max));
        let mut day = sale_date + Duration::days(1);
        while day < due {
            prop_assert!(weekend(day));
            day += Duration::days(1);
        }
    }

    #[test]
    fn credit_lands_on_a_weekday_counted_from_the_sale(
        offset in 0i64..3650,
        count in 1u32..=12,
        gross in 1..=MAX_GROSS,
    ) {
        let sale_date = date(2026, 3, 1) + Duration::days(offset);
        let new = NewSale {
            id: "sal".into(),
            sale_date,
            brand: Brand::Elo,
            payment_method: PaymentMethod::Credit,
            installment_count: count,
            gross: Cents::new(gross),
        };
        let weekend = |d: Date| matches!(d.weekday(), Weekday::Saturday | Weekday::Sunday);
        for inst in Sale::create(new, &padrao()).unwrap().installments {
            // The base counts from the sale date, never from a shifted earlier installment.
            let base = sale_date + Duration::days(30 * i64::from(inst.id.number));
            prop_assert!(!weekend(inst.due_date));
            prop_assert!(inst.due_date >= base);
            prop_assert!(inst.due_date <= base + Duration::days(2));
            // Only weekend days are skipped; a weekday base is kept as is.
            let mut day = base;
            while day < inst.due_date {
                prop_assert!(weekend(day));
                day += Duration::days(1);
            }
        }
    }

    #[test]
    fn ledger_balance_is_the_sum_of_entries(amounts in prop::collection::vec(1i64..=MAX_GROSS, 0..50)) {
        let mut ledger = Ledger::new();
        let on = date(2026, 11, 25);
        let mut expected = 0i64;
        for (k, a) in amounts.iter().enumerate() {
            let (kind, amount) = if k % 3 == 2 {
                (EntryKind::AnticipationFee, -a)
            } else {
                (EntryKind::InstallmentSettlement, *a)
            };
            ledger.post(on, kind, Cents::new(amount)).unwrap();
            expected += amount;
            prop_assert_eq!(ledger.balance().get(), expected);
        }
        prop_assert_eq!(ledger.balance().get(), sum(ledger.entries().iter().map(|e| e.amount)));
    }

    #[test]
    fn anticipation_net_is_face_value_minus_cost(
        // 12x sales put installments up to 360 days ahead; 600 bp * 400 days stays under
        // 30 months of rate, so the cost never takes the whole installment.
        items in prop::collection::vec((1i64..=MAX_GROSS, 1i64..=400), 1..30),
        bp in 1u32..=600,
    ) {
        let today = date(2026, 11, 25);
        let book: Vec<_> = items
            .iter()
            .enumerate()
            .map(|(k, (net, ahead))| domain::sale::Installment {
                id: domain::sale::InstallmentId { sale_id: format!("s{k}"), number: 1 },
                installment_count: 1,
                due_date: today + Duration::days(*ahead),
                status: domain::sale::InstallmentStatus::Expected,
                gross: Cents::new(*net),
                fee: Cents::ZERO,
                net: Cents::new(*net),
            })
            .collect();
        let until = today + Duration::days(400);
        let sim = anticipation::simulate(&book, today, Bp::new(bp), &Selection::Until(until)).unwrap();
        prop_assert_eq!(sim.installment_count, book.len());
        for i in &sim.installments {
            prop_assert_eq!(i.net.get(), i.face_value.get() - i.cost.get());
            prop_assert!(i.cost >= Cents::ZERO && i.cost <= i.face_value);
        }
        prop_assert_eq!(sim.net.get(), sim.face_value.get() - sim.cost.get());
        prop_assert_eq!(sim.face_value.get(), sum(sim.installments.iter().map(|i| i.face_value)));
        prop_assert_eq!(sim.cost.get(), sum(sim.installments.iter().map(|i| i.cost)));
    }

    #[test]
    fn version_selection_is_monotonic_in_date(
        starts in prop::collection::btree_set(0i64..1000, 1..10),
        a in 0i64..1200,
        b in 0i64..1200,
    ) {
        let base = date(2025, 1, 1);
        let template = padrao().versions()[0].clone();
        let mut table = RateTable::new("rt", "t");
        for s in &starts {
            let mut v = template.clone();
            v.id = format!("v{s}");
            v.effective_from = base + Duration::days(*s);
            table.add_version(v).unwrap();
        }
        let (early, late): (Date, Date) = (base + Duration::days(a.min(b)), base + Duration::days(a.max(b)));
        match (table.version_at(early), table.version_at(late)) {
            (Ok(e), Ok(l)) => {
                prop_assert!(e.effective_from <= l.effective_from);
                prop_assert!(e.effective_from <= early && l.effective_from <= late);
            }
            // Before the first version nothing is in force; once one is, it stays so.
            (Err(_), _) => prop_assert!(early < table.versions()[0].effective_from),
            (Ok(_), Err(_)) => prop_assert!(false, "a later date lost its version"),
        }
    }
}
