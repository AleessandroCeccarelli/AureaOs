// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

mod error;
mod manager;
mod plan;

pub(crate) use error::DisplayOwnerReconciliationError;
pub(crate) use manager::DisplayOwnerReconciliationManager;
pub(crate) use plan::DisplayOwnerReconciliationPlan;
