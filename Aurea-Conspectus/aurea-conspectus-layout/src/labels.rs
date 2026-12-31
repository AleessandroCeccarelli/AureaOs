// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

/// The words the layout writes into a page where it cannot draw something.
/// They are given by the application from its localization catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Labels {
    pub image: String,
    pub chart: String,
    pub drawing: String,
}
