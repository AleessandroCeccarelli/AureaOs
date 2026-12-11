// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Detection confidence
// Copyright (C) 2026 Alessandro Ceccarelli

/// Confidence in the evidence supporting a security finding.
///
/// Confidence is deliberately independent from severity: a low-confidence
/// event can describe a high-impact risk without authorizing broad containment.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
#[repr(u8)]
pub enum DetectionConfidence {
    /// A single weak or uncorroborated signal.
    Low = 1,
    /// Several compatible signals, not yet independently corroborated.
    Moderate = 2,
    /// Strong evidence from a trusted source or multiple correlated signals.
    High = 3,
    /// A deterministic verification, such as a confirmed malware signature.
    Confirmed = 4,
}
