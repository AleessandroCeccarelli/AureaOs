// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-kms
// Copyright (C) 2026 Alessandro Ceccarelli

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
