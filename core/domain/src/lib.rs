//! Pure calculation rules of the Portal do Lojista core.
//!
//! No IO, no async, no database: every function takes values and returns values, so the
//! money rules can be tested in isolation. Names follow `docs/api/openapi.yaml`.
//!
//! - Money is [`Cents`] (`i64`), rates are [`Bp`] (basis points). No floats anywhere.
//! - Every sum or product is checked; an overflow is a [`DomainError`], never a panic.

pub mod anticipation;
pub mod calendar;
mod error;
pub mod ledger;
mod money;
pub mod rates;
pub mod sale;
pub mod schedule;
pub mod summary;

pub use error::{DomainError, Result};
pub use money::{Bp, Cents};
