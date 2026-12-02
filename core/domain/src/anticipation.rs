//! Anticipation: receive expected installments today for a cost.
//!
//! For one installment, `face_value` is its net and
//! `cost = round_half_up(face_value * monthly_bp * days_ahead / 30 / 10000)`, where
//! `days_ahead` counts calendar days from today to the due date. Totals are sums of the
//! per-installment values. The 10-minute validity and idempotency of a simulation belong to
//! the API, not here.

use std::collections::BTreeSet;

use time::Date;

use crate::money::div_round_half_up;
use crate::sale::{Installment, InstallmentId, InstallmentStatus};
use crate::{Bp, Cents, DomainError, Result};

/// How the merchant picks what to anticipate (contract `SimulationRequest.mode`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Selection {
    /// These installments; each must be anticipatable.
    Installments(Vec<InstallmentId>),
    /// Every anticipatable installment due on one of these dates.
    Days(Vec<Date>),
    /// Every anticipatable installment due up to and including this date.
    Until(Date),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimulatedInstallment {
    pub installment_id: InstallmentId,
    pub due_date: Date,
    pub days_ahead: i64,
    pub face_value: Cents,
    pub cost: Cents,
    pub net: Cents,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Simulation {
    pub today: Date,
    pub monthly_rate_bp: Bp,
    pub installment_count: usize,
    pub face_value: Cents,
    pub cost: Cents,
    pub net: Cents,
    pub days_ahead_min: i64,
    pub days_ahead_max: i64,
    /// Ascending by due date.
    pub installments: Vec<SimulatedInstallment>,
}

/// Contract `Anticipation`, without the id and timestamps the API assigns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Anticipation {
    pub credited_on: Date,
    pub installment_count: usize,
    pub face_value: Cents,
    pub cost: Cents,
    pub net: Cents,
    pub monthly_rate_bp: Bp,
}

/// An installment can be anticipated while it is expected and due after today.
pub fn is_anticipatable(installment: &Installment, today: Date) -> bool {
    installment.status == InstallmentStatus::Expected && installment.due_date > today
}

/// Calendar days from `today` to `due_date`.
pub fn days_ahead(today: Date, due_date: Date) -> Result<i64> {
    due_date
        .to_julian_day()
        .checked_sub(today.to_julian_day())
        .map(i64::from)
        .ok_or(DomainError::Overflow)
}

/// `round_half_up(face_value * monthly_bp * days_ahead / 30 / 10000)`.
pub fn cost(face_value: Cents, monthly_rate: Bp, days_ahead: i64) -> Result<Cents> {
    let factor = i128::from(monthly_rate.get())
        .checked_mul(i128::from(days_ahead))
        .ok_or(DomainError::Overflow)?;
    div_round_half_up(i128::from(face_value.get()), factor, 300_000)
}

/// Prices the selected installments. No installment changes status here.
pub fn simulate(
    installments: &[Installment],
    today: Date,
    monthly_rate: Bp,
    selection: &Selection,
) -> Result<Simulation> {
    if let Selection::Installments(ids) = selection {
        for id in ids {
            let found = installments.iter().find(|i| &i.id == id);
            if !found.is_some_and(|i| is_anticipatable(i, today)) {
                return Err(DomainError::NotAnticipatable(id.clone()));
            }
        }
    }
    let picked = |inst: &Installment| match selection {
        Selection::Installments(ids) => ids.contains(&inst.id),
        Selection::Days(dates) => dates.contains(&inst.due_date),
        Selection::Until(until) => inst.due_date <= *until,
    };
    let mut chosen: Vec<&Installment> = installments
        .iter()
        .filter(|i| is_anticipatable(i, today) && picked(i))
        .collect();
    chosen.sort_by_key(|i| i.due_date);

    let items = chosen
        .into_iter()
        .map(|inst| {
            let days = days_ahead(today, inst.due_date)?;
            let cost = cost(inst.net, monthly_rate, days)?;
            if cost >= inst.net {
                return Err(DomainError::CostNotBelowFaceValue(inst.id.clone()));
            }
            Ok(SimulatedInstallment {
                installment_id: inst.id.clone(),
                due_date: inst.due_date,
                days_ahead: days,
                face_value: inst.net,
                cost,
                net: inst.net.checked_sub(cost)?,
            })
        })
        .collect::<Result<Vec<_>>>()?;

    let (Some(first), Some(last)) = (items.first(), items.last()) else {
        return Err(DomainError::EmptySelection);
    };
    Ok(Simulation {
        today,
        monthly_rate_bp: monthly_rate,
        installment_count: items.len(),
        face_value: Cents::sum(items.iter().map(|i| i.face_value))?,
        cost: Cents::sum(items.iter().map(|i| i.cost))?,
        net: Cents::sum(items.iter().map(|i| i.net))?,
        days_ahead_min: first.days_ahead,
        days_ahead_max: last.days_ahead,
        installments: items,
    })
}

/// Confirms a simulation: every installment in it must still be anticipatable with the same
/// face value. All of them are marked anticipated, or none is.
pub fn confirm(installments: &mut [Installment], simulation: &Simulation) -> Result<Anticipation> {
    let ids: BTreeSet<&InstallmentId> = simulation
        .installments
        .iter()
        .map(|s| &s.installment_id)
        .collect();
    for sim in &simulation.installments {
        let current = installments.iter().find(|i| i.id == sim.installment_id);
        let unchanged = current.is_some_and(|i| {
            is_anticipatable(i, simulation.today)
                && i.net == sim.face_value
                && i.due_date == sim.due_date
        });
        if !unchanged {
            return Err(DomainError::SimulationStale(sim.installment_id.clone()));
        }
    }
    for inst in installments.iter_mut().filter(|i| ids.contains(&i.id)) {
        inst.transition(InstallmentStatus::Anticipated)?;
    }
    Ok(Anticipation {
        credited_on: simulation.today,
        installment_count: simulation.installment_count,
        face_value: simulation.face_value,
        cost: simulation.cost,
        net: simulation.net,
        monthly_rate_bp: simulation.monthly_rate_bp,
    })
}
