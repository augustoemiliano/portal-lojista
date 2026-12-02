# ADR 0001: Core in Rust, own ledger in PostgreSQL

- Status: accepted
- Date: 2026-11-30

## Context

The prototype (`prototype/index.html`) is approved. The next step is a real backend that
the portal and the back office call through the contract in `docs/api/openapi.yaml`.
The core handles money: sale fees, installment schedules, anticipation costs and a
statement with a running balance. Rounding mistakes or a lost write here are bugs the
merchant sees in their own money.

This is a portfolio project kept by one person, so the stack has to be small enough to
own end to end.

## Decision

1. **Core in Rust** with **Axum** (HTTP), **sqlx** (compile-time checked SQL, parameterized
   queries only) and **PostgreSQL**.
2. **Own ledger in Postgres, double-entry style.** Every money movement is one
   transaction with balanced postings (sum of debits = sum of credits), stored as integer
   cents. Postings are append-only: a correction is a new reversing entry, never an
   update. The statement's running balance is read from these postings.
3. **Hyperswitch and Blnk stay out for now.** They solve payment orchestration and ledger
   at a scale this MVP does not have yet. We revisit them in a later MVP, when there is a
   real acquirer integration or volume that justifies running them.
4. **Repository layout:** `core/` for the backend, `web/` for the front end, `docs/` for the
   contract and ADRs, `prototype/` stays as the behavioural reference.
5. **One PR per goal.** The first PR is the API contract only; code comes in the next ones.

## Consequences

- The portal never calculates: fees, nets, dates, balances and anticipation costs all
  come from the core, so there is one place to test the money rules.
- Integer cents and basis points everywhere remove float rounding; the rounding rule is
  written once in the contract.
- We own the ledger code and its tests. That is more work than adopting Blnk, but keeps
  the moving parts to one service and one database.
- Rate table versions are immutable once in force and every sale stores the version it
  used, so a table change only affects new sales.
