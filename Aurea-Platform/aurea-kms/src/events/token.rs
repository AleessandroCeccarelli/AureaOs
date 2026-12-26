// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Opaque identities for individual asynchronous KMS submissions.

use std::{fmt, num::NonZeroU64};

/// Exact identity written to atomic `user_data` and echoed by the DRM event.
///
/// The value is intentionally opaque outside this crate's KMS boundary.
/// It is not a CRTC ID, frame counter, output generation or framebuffer ID.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct KmsSubmissionToken(NonZeroU64);

impl KmsSubmissionToken {
    /// Returns the exact 64-bit value to place in the DRM atomic `user_data`.
    pub const fn raw(self) -> u64 {
        self.0.get()
    }

    /// Reconstructs a token from a kernel event's `user_data`.
    ///
    /// Zero is reserved and never issued by AureaOS.
    pub const fn from_kernel_user_data(value: u64) -> Option<Self> {
        match NonZeroU64::new(value) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }
}

impl fmt::Debug for KmsSubmissionToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("KmsSubmissionToken")
            .field(&self.raw())
            .finish()
    }
}

/// Allocates nonzero submission tokens without ever wrapping or reusing one.
#[derive(Debug)]
pub struct KmsSubmissionTokenAllocator {
    next: Option<NonZeroU64>,
}

impl Default for KmsSubmissionTokenAllocator {
    fn default() -> Self {
        Self::new()
    }
}

impl KmsSubmissionTokenAllocator {
    /// Creates an allocator whose first token is one.
    pub const fn new() -> Self {
        Self {
            next: NonZeroU64::new(1),
        }
    }

    /// Issues the next token.
    ///
    /// Once the complete nonzero 64-bit space is exhausted, allocation fails
    /// permanently. The allocator never wraps to zero or aliases an old token.
    pub fn allocate(&mut self) -> Result<KmsSubmissionToken, KmsSubmissionTokenExhausted> {
        let current = self.next.ok_or(KmsSubmissionTokenExhausted)?;
        self.next = current.get().checked_add(1).and_then(NonZeroU64::new);
        Ok(KmsSubmissionToken(current))
    }

    /// Returns whether no further token can be issued.
    pub const fn is_exhausted(&self) -> bool {
        self.next.is_none()
    }
}

/// The nonzero 64-bit submission-token space has been exhausted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KmsSubmissionTokenExhausted;

impl fmt::Display for KmsSubmissionTokenExhausted {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("KMS submission token space exhausted")
    }
}

impl std::error::Error for KmsSubmissionTokenExhausted {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allocator_starts_at_one_and_issues_distinct_tokens() {
        let mut allocator = KmsSubmissionTokenAllocator::new();
        let first = allocator.allocate().unwrap();
        let second = allocator.allocate().unwrap();

        assert_eq!(first.raw(), 1);
        assert_eq!(second.raw(), 2);
        assert_ne!(first, second);
        assert!(!allocator.is_exhausted());
    }

    #[test]
    fn kernel_user_data_round_trips_without_losing_bits() {
        let value = u64::MAX;
        let token = KmsSubmissionToken::from_kernel_user_data(value).unwrap();
        assert_eq!(token.raw(), value);
    }

    #[test]
    fn zero_is_not_a_valid_submission_token() {
        assert_eq!(KmsSubmissionToken::from_kernel_user_data(0), None);
    }

    #[test]
    fn allocator_issues_maximum_value_once_then_fails_closed() {
        let mut allocator = KmsSubmissionTokenAllocator {
            next: NonZeroU64::new(u64::MAX),
        };

        let last = allocator.allocate().unwrap();
        assert_eq!(last.raw(), u64::MAX);
        assert!(allocator.is_exhausted());
        assert_eq!(allocator.allocate(), Err(KmsSubmissionTokenExhausted));
        assert_eq!(allocator.allocate(), Err(KmsSubmissionTokenExhausted));
    }
}
