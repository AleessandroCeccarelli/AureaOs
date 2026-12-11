// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Security severity
// Copyright (C) 2026 Alessandro Ceccarelli

/// Potential impact if the reported security condition is real.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
#[repr(u8)]
pub enum SecuritySeverity {
    Informational = 0,
    Low = 1,
    Medium = 2,
    High = 3,
    Critical = 4,
}
