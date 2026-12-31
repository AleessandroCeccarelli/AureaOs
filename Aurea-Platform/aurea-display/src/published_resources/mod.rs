// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinated ownership transfer for resources belonging to published routes.

mod commit;
mod error;
mod preflight;
mod recovery;
mod staging;
mod transaction;

pub use commit::{
    DisplayPublishedResourceCommitError, DisplayPublishedResourceCommitFailure,
    commit as commit_published_resources,
};
pub use error::DisplayPublishedResourcePreflightError;
pub use preflight::{DisplayPublishedResourcePreflight, DisplayPublishedResourceRoute};
pub use recovery::{DisplayPublishedResourceRecovery, DisplayPublishedResourceRecoveryError};
pub use staging::{
    DisplayPublishedResourceStaging, DisplayPublishedResourceStagingError,
    DisplayPublishedResourceStagingFailure, DisplayStagedPublishedRoute,
};

pub use transaction::DisplayPublishedResourceTransactionError;
