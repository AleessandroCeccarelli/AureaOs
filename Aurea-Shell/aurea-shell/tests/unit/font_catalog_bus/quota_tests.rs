// SPDX-License-Identifier: GPL-3.0-or-later
// AureaOS — Aurea Shell

use std::time::{Duration, Instant};

use crate::runtime::font_catalog_bus::quota::{FontCatalogQuota, QuotaError};

#[test]
fn list_and_open_requests_have_independent_window_limits() {
    let now = Instant::now();
    let mut quota = FontCatalogQuota::new();

    for _ in 0..120 {
        quota.allow_list(":1.42", now).unwrap();
    }
    assert_eq!(quota.allow_list(":1.42", now), Err(QuotaError::RateLimited));

    for _ in 0..2048 {
        quota.allow_open(":1.42", now).unwrap();
    }
    assert_eq!(quota.allow_open(":1.42", now), Err(QuotaError::RateLimited));
}

#[test]
fn quota_window_resets_after_sixty_seconds() {
    let now = Instant::now();
    let mut quota = FontCatalogQuota::new();

    for _ in 0..120 {
        quota.allow_list(":1.7", now).unwrap();
    }
    quota
        .allow_list(":1.7", now + Duration::from_secs(60))
        .unwrap();
}

#[test]
fn sender_registry_is_bounded_and_can_release_disconnected_names() {
    let now = Instant::now();
    let mut quota = FontCatalogQuota::new();

    for index in 0..256 {
        quota.allow_list(&format!(":1.{index}"), now).unwrap();
    }
    assert_eq!(quota.len(), 256);
    assert_eq!(
        quota.allow_list(":1.256", now),
        Err(QuotaError::SenderLimit)
    );

    quota.remove_sender(":1.3");
    quota.allow_list(":1.256", now).unwrap();
    assert_eq!(quota.len(), 256);
}
