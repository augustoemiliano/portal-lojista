//! A sale and its installments.

use std::fmt;

use time::{Date, Duration};

use crate::calendar::{business_day_on_or_after, next_business_day};
use crate::rates::{Brand, PaymentMethod, Pricing, Product, RateTable};
use crate::{Bp, Cents, DomainError, Result};

/// Days between credit installments (contract `Settlement`: `in_30_days`,
/// `installment_every_30_days`).
pub const CREDIT_INTERVAL_DAYS: i64 = 30;

/// An installment is identified by its sale and its number (1-based).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct InstallmentId {
    pub sale_id: String,
    pub number: u32,
}

impl fmt::Display for InstallmentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}#{}", self.sale_id, self.number)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InstallmentStatus {
    Expected,
    Received,
    Anticipated,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installment {
    pub id: InstallmentId,
    pub installment_count: u32,
    pub due_date: Date,
    pub status: InstallmentStatus,
    pub gross: Cents,
    /// `gross - net` of this installment.
    pub fee: Cents,
    pub net: Cents,
}

impl Installment {
    /// Marks an expected installment as paid on its due date.
    pub fn receive(&mut self) -> Result<()> {
        self.transition(InstallmentStatus::Received)
    }

    pub(crate) fn transition(&mut self, to: InstallmentStatus) -> Result<()> {
        if self.status != InstallmentStatus::Expected {
            return Err(DomainError::InvalidStatusTransition {
                from: self.status,
                to,
            });
        }
        self.status = to;
        Ok(())
    }
}

/// What the terminal reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSale {
    pub id: String,
    pub sale_date: Date,
    pub brand: Brand,
    pub payment_method: PaymentMethod,
    pub installment_count: u32,
    pub gross: Cents,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sale {
    pub id: String,
    pub sale_date: Date,
    pub brand: Brand,
    pub payment_method: PaymentMethod,
    pub product: Product,
    pub installment_count: u32,
    pub gross: Cents,
    pub fee_bp: Bp,
    pub fee: Cents,
    pub net: Cents,
    /// The version in force on `sale_date`. A later table change never rewrites the sale.
    pub rate_table_version_id: String,
    pub installments: Vec<Installment>,
}

impl Sale {
    /// Prices the sale with the table version in force on its date and splits it into
    /// installments.
    ///
    /// The fee is computed once per sale (`round_half_up(gross * bp / 10000)`); gross and
    /// net are split evenly with the leftover cents on the 1st installment, and each
    /// installment's fee is its gross minus its net.
    pub fn create(new: NewSale, table: &RateTable) -> Result<Self> {
        let product = Product::for_sale(new.brand, new.payment_method, new.installment_count)?;
        let version = table.version_at(new.sale_date)?;
        let pricing = Pricing::of(new.gross, version.rates.fee_bp(product, new.brand.group())?)?;

        let count = new.installment_count;
        let gross_parts = split(new.gross, count)?;
        let net_parts = split(pricing.net, count)?;
        let installments = (1..=count)
            .zip(gross_parts.into_iter().zip(net_parts))
            .map(|(number, (gross, net))| {
                Ok(Installment {
                    id: InstallmentId {
                        sale_id: new.id.clone(),
                        number,
                    },
                    installment_count: count,
                    due_date: due_date(new.sale_date, new.payment_method, number)?,
                    status: InstallmentStatus::Expected,
                    gross,
                    fee: gross.checked_sub(net)?,
                    net,
                })
            })
            .collect::<Result<Vec<_>>>()?;

        Ok(Self {
            id: new.id,
            sale_date: new.sale_date,
            brand: new.brand,
            payment_method: new.payment_method,
            product,
            installment_count: count,
            gross: new.gross,
            fee_bp: pricing.fee_bp,
            fee: pricing.fee,
            net: pricing.net,
            rate_table_version_id: version.id.clone(),
            installments,
        })
    }

    /// True when the split was not exact and the 1st installment carries the leftover cents.
    pub fn remainder_in_first_installment(&self) -> bool {
        match (self.installments.first(), self.installments.get(1)) {
            (Some(first), Some(second)) => first.gross != second.gross || first.net != second.net,
            _ => false,
        }
    }
}

/// Splits `total` into `count` equal parts, the leftover cents on the first one.
fn split(total: Cents, count: u32) -> Result<Vec<Cents>> {
    let n = i64::from(count);
    let base = total.get().checked_div(n).ok_or(DomainError::Overflow)?;
    let rest = total.get().checked_rem(n).ok_or(DomainError::Overflow)?;
    let first = base.checked_add(rest).ok_or(DomainError::Overflow)?;
    let len = usize::try_from(count).map_err(|_| DomainError::Overflow)?;
    let mut parts = vec![Cents::new(base); len];
    if let Some(p) = parts.first_mut() {
        *p = Cents::new(first);
    }
    Ok(parts)
}

/// Pix lands on the sale date, debit on the next business day. Credit installment `n` is
/// based on `sale_date + 30 × n` calendar days and lands on that day, or on the next
/// business day when it is not one. Each base counts from the sale date, never from an
/// earlier installment's shifted date.
fn due_date(sale_date: Date, method: PaymentMethod, number: u32) -> Result<Date> {
    match method {
        PaymentMethod::Pix => Ok(sale_date),
        PaymentMethod::Debit => next_business_day(sale_date),
        PaymentMethod::Credit => business_day_on_or_after(credit_base_date(sale_date, number)?),
    }
}

/// `sale_date + 30 × number` calendar days, before any business-day shift.
pub fn credit_base_date(sale_date: Date, number: u32) -> Result<Date> {
    let days = CREDIT_INTERVAL_DAYS
        .checked_mul(i64::from(number))
        .ok_or(DomainError::Overflow)?;
    sale_date
        .checked_add(Duration::days(days))
        .ok_or(DomainError::Overflow)
}

/// Contract `SaleDetail.status`, from the statuses of the sale's installments.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SaleStatus {
    /// Nothing paid or anticipated yet.
    Expected,
    /// Some installments paid or anticipated, some still expected.
    PartiallyReceived,
    /// Every installment paid on its due date.
    Received,
    /// Nothing left expected and at least one installment was anticipated.
    Anticipated,
}

pub fn sale_status(installments: &[InstallmentStatus]) -> SaleStatus {
    let any = |s| installments.contains(&s);
    match (
        any(InstallmentStatus::Expected),
        any(InstallmentStatus::Received),
        any(InstallmentStatus::Anticipated),
    ) {
        (true, false, false) | (false, false, false) => SaleStatus::Expected,
        (true, _, _) => SaleStatus::PartiallyReceived,
        (false, _, true) => SaleStatus::Anticipated,
        (false, true, false) => SaleStatus::Received,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_puts_leftover_on_the_first_part() {
        assert_eq!(
            split(Cents::new(10), 3),
            Ok(vec![Cents::new(4), Cents::new(3), Cents::new(3)])
        );
        assert_eq!(split(Cents::new(9), 3), Ok(vec![Cents::new(3); 3]));
        assert_eq!(split(Cents::new(9), 0), Err(DomainError::Overflow));
    }

    #[test]
    fn only_expected_installments_change_status() {
        let mut inst = Installment {
            id: InstallmentId {
                sale_id: "s".into(),
                number: 1,
            },
            installment_count: 1,
            due_date: Date::MIN,
            status: InstallmentStatus::Expected,
            gross: Cents::new(100),
            fee: Cents::new(1),
            net: Cents::new(99),
        };
        assert_eq!(inst.receive(), Ok(()));
        assert_eq!(
            inst.receive(),
            Err(DomainError::InvalidStatusTransition {
                from: InstallmentStatus::Received,
                to: InstallmentStatus::Received,
            })
        );
    }

    #[test]
    fn sale_status_follows_its_installments() {
        use InstallmentStatus::{Anticipated as A, Expected as E, Received as R};
        assert_eq!(sale_status(&[E, E]), SaleStatus::Expected);
        assert_eq!(sale_status(&[R, E]), SaleStatus::PartiallyReceived);
        assert_eq!(sale_status(&[A, E]), SaleStatus::PartiallyReceived);
        assert_eq!(sale_status(&[R, R]), SaleStatus::Received);
        assert_eq!(sale_status(&[R, A]), SaleStatus::Anticipated);
        assert_eq!(sale_status(&[A]), SaleStatus::Anticipated);
    }
}
