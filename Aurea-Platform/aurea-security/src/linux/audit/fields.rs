// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Audit allowlisted field parser
// Copyright (C) 2026 Alessandro Ceccarelli

//! Conservative extraction of bounded numeric fields from Audit records.
//!
//! Values remain audit-reported claims. They are not authenticated process
//! identity and must be corroborated before becoming a trusted subject.

use super::correlator::{AuditRecord, AuditRecordKind};

/// Numeric fields safely extracted from an Audit record.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct AuditNumericFields {
    pid: Option<u32>,
    parent_pid: Option<u32>,
    uid: Option<u32>,
    effective_uid: Option<u32>,
    gid: Option<u32>,
    effective_gid: Option<u32>,
    audit_uid: Option<u32>,
    syscall: Option<u32>,
}

impl AuditNumericFields {
    pub const fn pid(self) -> Option<u32> {
        self.pid
    }
    pub const fn parent_pid(self) -> Option<u32> {
        self.parent_pid
    }
    pub const fn uid(self) -> Option<u32> {
        self.uid
    }
    pub const fn effective_uid(self) -> Option<u32> {
        self.effective_uid
    }
    pub const fn gid(self) -> Option<u32> {
        self.gid
    }
    pub const fn effective_gid(self) -> Option<u32> {
        self.effective_gid
    }
    pub const fn audit_uid(self) -> Option<u32> {
        self.audit_uid
    }
    pub const fn syscall(self) -> Option<u32> {
        self.syscall
    }

    /// Merge fields from sibling SYSCALL records only when overlapping values
    /// agree. Missing values may be filled by another record.
    pub fn merge_consistent(self, other: Self) -> Result<Self, AuditFieldParseError> {
        fn merge_value(
            left: Option<u32>,
            right: Option<u32>,
        ) -> Result<Option<u32>, AuditFieldParseError> {
            match (left, right) {
                (Some(a), Some(b)) if a != b => Err(AuditFieldParseError::ConflictingField),
                (Some(value), _) | (_, Some(value)) => Ok(Some(value)),
                (None, None) => Ok(None),
            }
        }

        Ok(Self {
            pid: merge_value(self.pid, other.pid)?,
            parent_pid: merge_value(self.parent_pid, other.parent_pid)?,
            uid: merge_value(self.uid, other.uid)?,
            effective_uid: merge_value(self.effective_uid, other.effective_uid)?,
            gid: merge_value(self.gid, other.gid)?,
            effective_gid: merge_value(self.effective_gid, other.effective_gid)?,
            audit_uid: merge_value(self.audit_uid, other.audit_uid)?,
            syscall: merge_value(self.syscall, other.syscall)?,
        })
    }
}

/// Parse only a fixed allowlist of unsigned decimal fields.
///
/// Unknown fields, quoted strings, paths, command arguments, and hex-encoded
/// payloads are ignored. Duplicate allowlisted fields or malformed numeric
/// values reject the record instead of choosing one arbitrarily.
pub fn parse_numeric_fields(
    record: &AuditRecord,
) -> Result<AuditNumericFields, AuditFieldParseError> {
    if record.kind() != AuditRecordKind::Syscall {
        return Ok(AuditNumericFields::default());
    }

    let text =
        std::str::from_utf8(record.payload()).map_err(|_| AuditFieldParseError::InvalidUtf8)?;
    let mut fields = AuditNumericFields::default();
    let mut seen = 0u8;

    let tokens = tokenize_record(text)?;
    for token in tokens.into_iter().skip(1) {
        let Some((name, value)) = token.split_once('=') else {
            continue;
        };
        let (bit, target) = match name {
            "pid" => (1 << 0, &mut fields.pid),
            "ppid" => (1 << 1, &mut fields.parent_pid),
            "uid" => (1 << 2, &mut fields.uid),
            "euid" => (1 << 3, &mut fields.effective_uid),
            "gid" => (1 << 4, &mut fields.gid),
            "egid" => (1 << 5, &mut fields.effective_gid),
            "auid" => (1 << 6, &mut fields.audit_uid),
            "syscall" => (1 << 7, &mut fields.syscall),
            _ => continue,
        };
        if seen & bit != 0 {
            return Err(AuditFieldParseError::DuplicateField);
        }
        seen |= bit;
        if name == "auid" && value == "unset" {
            continue;
        }
        if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(AuditFieldParseError::InvalidNumericValue);
        }
        *target = Some(
            value
                .parse::<u32>()
                .map_err(|_| AuditFieldParseError::NumericValueOutOfRange)?,
        );
    }

    Ok(fields)
}

/// Split record fields without treating whitespace inside quoted values as
/// field boundaries. Backslash escapes are honored only while quoted.
fn tokenize_record(text: &str) -> Result<Vec<&str>, AuditFieldParseError> {
    let bytes = text.as_bytes();
    let mut tokens = Vec::new();
    let mut start = None;
    let mut quoted = false;
    let mut escaped = false;

    for (index, byte) in bytes.iter().copied().enumerate() {
        if quoted {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                quoted = false;
            }
            continue;
        }

        if byte == b'"' {
            quoted = true;
            if start.is_none() {
                start = Some(index);
            }
        } else if byte.is_ascii_whitespace() {
            if let Some(token_start) = start.take() {
                tokens.push(&text[token_start..index]);
            }
        } else if start.is_none() {
            start = Some(index);
        }
    }

    if quoted || escaped {
        return Err(AuditFieldParseError::MalformedQuoting);
    }
    if let Some(token_start) = start {
        tokens.push(&text[token_start..]);
    }
    Ok(tokens)
}

/// Errors while extracting allowlisted Audit numeric fields.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AuditFieldParseError {
    InvalidUtf8,
    DuplicateField,
    InvalidNumericValue,
    NumericValueOutOfRange,
    MalformedQuoting,
    ConflictingField,
}

impl std::fmt::Display for AuditFieldParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "invalid allowlisted Linux Audit field: {self:?}")
    }
}

impl std::error::Error for AuditFieldParseError {}
