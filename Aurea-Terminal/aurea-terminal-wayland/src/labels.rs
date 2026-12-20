// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal
// Copyright (C) 2026 Alessandro Ceccarelli

//! Localized wording of the Terminal, resolved from the shared Human
//! Interfaces catalog for the session language. No wording lives here.

use aurea_human_interfaces::localization::{Locale, TerminalText};

/// The UI language of this process, read once from the environment.
/// Unit tests always use US English so assertions do not depend on the host.
fn locale() -> Locale {
    #[cfg(test)]
    {
        Locale::EnglishUnitedStates
    }
    #[cfg(not(test))]
    {
        static LOCALE: std::sync::OnceLock<Locale> = std::sync::OnceLock::new();
        *LOCALE.get_or_init(Locale::from_environment)
    }
}

/// Text for `id` in the session language.
pub(crate) fn text(id: TerminalText) -> &'static str {
    id.resolve(locale())
}
