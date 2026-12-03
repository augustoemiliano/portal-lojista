//! Receivables schedule: installments grouped by due date, with totals.

use std::collections::BTreeMap;

use time::Date;

use crate::sale::{Installment, InstallmentStatus};
use crate::{Cents, DomainError, Result};

/// Contract `DayStatus`: a day before today is `received`, today is `today`, after is `expected`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DayStatus {
    Received,
    Today,
    Expected,
}

/// The status of a calendar day relative to today.
pub fn day_status(date: Date, today: Date) -> DayStatus {
    match date.cmp(&today) {
        std::cmp::Ordering::Less => DayStatus::Received,
        std::cmp::Ordering::Equal => DayStatus::Today,
        std::cmp::Ordering::Greater => DayStatus::Expected,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceivableDay<'a> {
    pub date: Date,
    pub status: DayStatus,
    pub total_net: Cents,
    pub installments: Vec<&'a Installment>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Receivables<'a> {
    pub from: Date,
    pub to: Date,
    pub total_net: Cents,
    /// Ascending by date; days with nothing to show are omitted.
    pub days: Vec<ReceivableDay<'a>>,
}

/// Groups the installments due in `from..=to` by day, optionally only one status.
/// Totals count only what the filter returns.
pub fn receivables(
    installments: &[Installment],
    from: Date,
    to: Date,
    today: Date,
    status: Option<InstallmentStatus>,
) -> Result<Receivables<'_>> {
    if from > to {
        return Err(DomainError::InvalidRange { from, to });
    }
    let mut by_day: BTreeMap<Date, Vec<&Installment>> = BTreeMap::new();
    for inst in installments {
        let in_window = (from..=to).contains(&inst.due_date);
        if in_window && status.is_none_or(|s| s == inst.status) {
            by_day.entry(inst.due_date).or_default().push(inst);
        }
    }
    let days = by_day
        .into_iter()
        .map(|(date, installments)| {
            Ok(ReceivableDay {
                date,
                status: day_status(date, today),
                total_net: Cents::sum(installments.iter().map(|i| i.net))?,
                installments,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Receivables {
        from,
        to,
        total_net: Cents::sum(days.iter().map(|d| d.total_net))?,
        days,
    })
}
