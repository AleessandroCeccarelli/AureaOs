// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinated ownership transfer for resources belonging to published routes.

mod commit;
mod error;
mod group_commit;
mod group_recovery;
mod group_staging;
mod group_transaction;
mod preflight;
mod recovery;
mod staging;
mod transaction;

pub use commit::{
    DisplayPublishedResourceCommitError, DisplayPublishedResourceCommitFailure,
    commit as commit_published_resources,
};
pub use error::DisplayPublishedResourcePreflightError;
pub use group_commit::{
    DisplayPublishedScanoutGroupCommitError, DisplayPublishedScanoutGroupCommitFailure,
    commit as commit_published_scanout_groups,
};
pub use group_recovery::{
    DisplayPublishedScanoutGroupRecovery, DisplayPublishedScanoutGroupRecoveryError,
};
pub use group_staging::{
    DisplayPublishedScanoutGroupStaging, DisplayPublishedScanoutGroupStagingError,
    DisplayPublishedScanoutGroupStagingFailure, DisplayStagedPublishedScanoutGroup,
};
pub use group_transaction::DisplayPublishedScanoutGroupTransactionError;
pub use preflight::{DisplayPublishedResourcePreflight, DisplayPublishedResourceRoute};
pub use recovery::{DisplayPublishedResourceRecovery, DisplayPublishedResourceRecoveryError};
pub use staging::{
    DisplayPublishedResourceStaging, DisplayPublishedResourceStagingError,
    DisplayPublishedResourceStagingFailure, DisplayStagedPublishedRoute,
};

pub use transaction::DisplayPublishedResourceTransactionError;
