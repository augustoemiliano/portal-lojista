//! Fixtures from the contract examples (`MyRates`): table "Padrão" with two versions.
#![allow(dead_code, clippy::expect_used)]

use domain::Bp;
use domain::rates::{BrandPair, RateSet, RateTable, RateTableVersion};
use time::{Date, Month};

pub fn date(year: i32, month: u8, day: u8) -> Date {
    let month = Month::try_from(month).expect("valid month");
    Date::from_calendar_date(year, month, day).expect("valid date")
}

fn pair(visa_mastercard: u32, elo_hipercard: u32) -> BrandPair {
    BrandPair {
        visa_mastercard: Bp::new(visa_mastercard),
        elo_hipercard: Bp::new(elo_hipercard),
    }
}

/// `rtv_padrao_20260301`: in force 2026-03-01 to 2026-08-31.
pub fn padrao_20260301() -> RateTableVersion {
    RateTableVersion {
        id: "rtv_padrao_20260301".into(),
        effective_from: date(2026, 3, 1),
        rates: RateSet {
            debit: pair(169, 189),
            credit_one_shot: pair(309, 329),
            credit_2_to_6: pair(390, 410),
            credit_7_to_12: pair(440, 460),
            pix: Bp::new(120),
            anticipation_monthly: Bp::new(199),
        },
    }
}

/// `rtv_padrao_20260901`: in force since 2026-09-01.
pub fn padrao_20260901() -> RateTableVersion {
    RateTableVersion {
        id: "rtv_padrao_20260901".into(),
        effective_from: date(2026, 9, 1),
        rates: RateSet {
            debit: pair(149, 169),
            credit_one_shot: pair(289, 309),
            credit_2_to_6: pair(370, 390),
            credit_7_to_12: pair(420, 440),
            pix: Bp::new(100),
            anticipation_monthly: Bp::new(199),
        },
    }
}

pub fn padrao() -> RateTable {
    let mut table = RateTable::new("rt_padrao", "Padrão");
    table.add_version(padrao_20260901()).expect("valid version");
    table.add_version(padrao_20260301()).expect("valid version");
    table
}
