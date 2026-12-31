// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

mod error;
mod manager;
mod plan;

pub(crate) use error::DisplayMultiDeviceAdmissionError;
pub(crate) use manager::DisplayMultiDeviceAdmissionManager;
pub(crate) use plan::DisplayDeviceAdmissionPlan;
