use std::fmt;

use time::Date;

use crate::rates::PaymentMethod;
use crate::sale::{InstallmentId, InstallmentStatus};

pub type Result<T> = std::result::Result<T, DomainError>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DomainError {
    /// A checked operation on cents, rates or dates overflowed.
    Overflow,
    /// A sale amount must be at least 1 cent.
    NonPositiveAmount,
    /// Rounding applies only to amounts and rates that are not negative.
    NegativeAmount,
    /// Credit takes 1 to 12 installments; debit and pix take exactly 1.
    InvalidInstallmentCount { method: PaymentMethod, count: u32 },
    /// The `pix` brand goes only with the `pix` payment method, and vice versa.
    BrandMethodMismatch,
    /// Card products need a brand group to pick the rate.
    BrandGroupRequired,
    /// Rates are 1 to 2000 bp (contract `RateSet`).
    RateOutOfRange(u32),
    /// Two versions of one rate table cannot start on the same day.
    DuplicateEffectiveFrom(Date),
    /// No version of the table was in force on this date.
    NoVersionInForce(Date),
    /// `from` is after `to`.
    InvalidRange { from: Date, to: Date },
    /// The anticipation selection matched no installment.
    EmptySelection,
    /// The installment does not exist or cannot be anticipated (not expected, or due today or earlier).
    NotAnticipatable(InstallmentId),
    /// The anticipation cost would take the whole installment (high rate, far due date).
    CostNotBelowFaceValue(InstallmentId),
    /// An installment changed since the simulation; simulate again.
    SimulationStale(InstallmentId),
    /// The installment cannot move from its current status to the requested one.
    InvalidStatusTransition {
        from: InstallmentStatus,
        to: InstallmentStatus,
    },
    /// Ledger amount has the wrong sign for its kind (settlements and credits are positive, fees negative).
    WrongSign,
    /// Ledger entries are append-only and in date order.
    LedgerOutOfOrder { last: Date, posted_on: Date },
}

impl fmt::Display for DomainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Overflow => write!(f, "arithmetic overflow"),
            Self::NonPositiveAmount => write!(f, "amount must be at least 1 cent"),
            Self::NegativeAmount => write!(f, "amount and rate must not be negative"),
            Self::InvalidInstallmentCount { method, count } => {
                write!(f, "{count} installments is not valid for {method:?}")
            }
            Self::BrandMethodMismatch => write!(f, "brand does not match the payment method"),
            Self::BrandGroupRequired => write!(f, "brand group is required for card products"),
            Self::RateOutOfRange(bp) => write!(f, "rate {bp} bp is outside 1..=2000"),
            Self::DuplicateEffectiveFrom(d) => write!(f, "a version already starts on {d}"),
            Self::NoVersionInForce(d) => write!(f, "no rate table version in force on {d}"),
            Self::InvalidRange { from, to } => write!(f, "range start {from} is after end {to}"),
            Self::EmptySelection => write!(f, "no installment matches the selection"),
            Self::NotAnticipatable(id) => write!(f, "installment {id} cannot be anticipated"),
            Self::CostNotBelowFaceValue(id) => {
                write!(
                    f,
                    "anticipating installment {id} would cost its whole value"
                )
            }
            Self::SimulationStale(id) => write!(f, "installment {id} changed since the simulation"),
            Self::InvalidStatusTransition { from, to } => {
                write!(f, "installment cannot go from {from:?} to {to:?}")
            }
            Self::WrongSign => write!(f, "ledger amount has the wrong sign for its kind"),
            Self::LedgerOutOfOrder { last, posted_on } => {
                write!(f, "entry on {posted_on} is before the last entry on {last}")
            }
        }
    }
}

impl std::error::Error for DomainError {}
