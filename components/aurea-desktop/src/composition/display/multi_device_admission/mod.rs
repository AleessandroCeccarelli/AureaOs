// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

mod error;
mod executor;
mod manager;
mod outcome;
mod plan;

pub(crate) use error::DisplayMultiDeviceAdmissionError;
pub(crate) use executor::DisplayMultiDeviceAdmissionExecutor;
pub(crate) use manager::{DisplayGpuAdmissionPlanError, DisplayMultiDeviceAdmissionManager};
pub(crate) use outcome::DisplayMultiDeviceAdmissionOutcome;
pub(crate) use plan::DisplayDeviceAdmissionPlan;
