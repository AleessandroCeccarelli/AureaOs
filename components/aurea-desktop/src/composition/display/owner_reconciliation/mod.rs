// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

mod error;
mod executor;
mod manager;
mod outcome;
mod plan;
mod recovery;

pub(crate) use error::DisplayOwnerReconciliationError;
pub(crate) use executor::DisplayOwnerReconciliationExecutor;
pub(crate) use manager::DisplayOwnerReconciliationManager;
pub(crate) use outcome::DisplayOwnerReconciliationOutcome;
pub(crate) use plan::DisplayOwnerReconciliationPlan;
pub(crate) use recovery::DisplayOwnerReconciliationRecovery;
