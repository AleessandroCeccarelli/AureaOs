// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Audit event subject resolution
// Copyright (C) 2026 Alessandro Ceccarelli

//! Corroborates process claims across sibling Audit SYSCALL records.

use aurea_desktop_api::security::SubjectIdentity;

use super::{AuditEvent, AuditNumericFields, AuditRecordKind, parse_numeric_fields};
use crate::{LinuxProcessIdentityResolver, ProcessIdentityError};

/// Resolve the process associated with an Audit event, if one is reported.
///
/// Only SYSCALL records contribute identity fields. Conflicting claims across
/// sibling records are rejected. The returned identity is constructed from
/// procfs, never copied from the Audit payload.
pub fn resolve_event_subject(
    event: &AuditEvent,
    resolver: &LinuxProcessIdentityResolver,
) -> Result<Option<SubjectIdentity>, AuditSubjectError> {
    if event.is_incomplete() {
        return Err(AuditSubjectError::IncompleteEvent);
    }

    let mut fields = AuditNumericFields::default();
    let mut found_syscall = false;

    for record in event.records() {
        if record.kind() != AuditRecordKind::Syscall {
            continue;
        }
        let record_fields = parse_numeric_fields(record)?;
        fields = fields.merge_consistent(record_fields)?;
        found_syscall = true;
    }

    if !found_syscall {
        return Ok(None);
    }

    resolver
        .resolve_audit_subject(fields)
        .map_err(AuditSubjectError::ProcessIdentity)
}

/// Failure to corroborate a process subject from a Linux Audit event.
#[derive(Debug)]
pub enum AuditSubjectError {
    IncompleteEvent,
    Fields(super::AuditFieldParseError),
    ProcessIdentity(ProcessIdentityError),
}

impl std::fmt::Display for AuditSubjectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::IncompleteEvent => f.write_str(
                "Audit event is incomplete; process identity cannot be promoted from partial records",
            ),
            Self::Fields(error) => write!(f, "invalid Audit subject fields: {error}"),
            Self::ProcessIdentity(error) => {
                write!(f, "Audit subject could not be corroborated: {error}")
            }
        }
    }
}

impl std::error::Error for AuditSubjectError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::IncompleteEvent => None,
            Self::Fields(error) => Some(error),
            Self::ProcessIdentity(error) => Some(error),
        }
    }
}

impl From<super::AuditFieldParseError> for AuditSubjectError {
    fn from(error: super::AuditFieldParseError) -> Self {
        Self::Fields(error)
    }
}
