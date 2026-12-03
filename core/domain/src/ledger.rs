//! Statement entries with a running balance. Append-only, in date order.

use time::Date;

use crate::anticipation::Anticipation;
use crate::{Cents, DomainError, Result};

/// Contract `LedgerEntry.kind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EntryKind {
    /// An installment paid on its due date (positive).
    InstallmentSettlement,
    /// The face value of an anticipation (positive).
    AnticipationCredit,
    /// The cost of an anticipation (negative).
    AnticipationFee,
}

impl EntryKind {
    const fn accepts(self, amount: Cents) -> bool {
        match self {
            Self::InstallmentSettlement | Self::AnticipationCredit => amount.get() > 0,
            Self::AnticipationFee => amount.get() < 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LedgerEntry {
    pub posted_on: Date,
    pub kind: EntryKind,
    /// Signed cents; negative is money out.
    pub amount: Cents,
    /// Balance right after this entry.
    pub balance_after: Cents,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ledger {
    entries: Vec<LedgerEntry>,
}

impl Ledger {
    pub fn new() -> Self {
        Self::default()
    }

    /// Continues a statement from its last posted entry (read back from storage).
    /// `entries()` then starts with `last`; new postings follow it.
    pub fn resume(last: LedgerEntry) -> Self {
        Self {
            entries: vec![last],
        }
    }

    pub fn entries(&self) -> &[LedgerEntry] {
        &self.entries
    }

    pub fn balance(&self) -> Cents {
        self.entries.last().map_or(Cents::ZERO, |e| e.balance_after)
    }

    /// Appends one entry.
    pub fn post(&mut self, posted_on: Date, kind: EntryKind, amount: Cents) -> Result<()> {
        let entry = next_entry(self.entries.last(), posted_on, kind, amount)?;
        self.entries.push(entry);
        Ok(())
    }

    /// Posts an anticipation: its face value as a credit and its cost as a fee (no fee
    /// entry when the cost rounds to zero). Both entries are posted, or neither.
    pub fn post_anticipation(&mut self, anticipation: &Anticipation) -> Result<()> {
        let on = anticipation.credited_on;
        let credit = next_entry(
            self.entries.last(),
            on,
            EntryKind::AnticipationCredit,
            anticipation.face_value,
        )?;
        let fee = if anticipation.cost == Cents::ZERO {
            None
        } else {
            let amount = anticipation.cost.checked_neg()?;
            Some(next_entry(
                Some(&credit),
                on,
                EntryKind::AnticipationFee,
                amount,
            )?)
        };
        self.entries.push(credit);
        self.entries.extend(fee);
        Ok(())
    }
}

fn next_entry(
    previous: Option<&LedgerEntry>,
    posted_on: Date,
    kind: EntryKind,
    amount: Cents,
) -> Result<LedgerEntry> {
    if !kind.accepts(amount) {
        return Err(DomainError::WrongSign);
    }
    if let Some(last) = previous.filter(|l| posted_on < l.posted_on) {
        return Err(DomainError::LedgerOutOfOrder {
            last: last.posted_on,
            posted_on,
        });
    }
    let balance = previous.map_or(Cents::ZERO, |e| e.balance_after);
    Ok(LedgerEntry {
        posted_on,
        kind,
        amount,
        balance_after: balance.checked_add(amount)?,
    })
}
