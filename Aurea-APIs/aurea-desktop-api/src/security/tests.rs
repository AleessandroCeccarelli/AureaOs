// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — security contract tests
// Copyright (C) 2026 Alessandro Ceccarelli

use super::{EncryptionContext, KeyPurpose, KeyScope};

fn context() -> EncryptionContext {
    EncryptionContext::new(
        "it.aureaos.clipboard",
        KeyScope::UserProfile("profile-1".to_owned()),
        b"history-entry-42".to_vec(),
        KeyPurpose::ClipboardHistory,
        1,
    )
    .expect("valid encryption context")
}

#[test]
fn associated_data_encoding_is_deterministic() {
    assert_eq!(context().associated_data(), context().associated_data());
}

#[test]
fn associated_data_binds_service_identity() {
    let changed = EncryptionContext::new(
        "it.aureaos.storage",
        KeyScope::UserProfile("profile-1".to_owned()),
        b"history-entry-42".to_vec(),
        KeyPurpose::ClipboardHistory,
        1,
    )
    .expect("valid context");
    assert_ne!(context().associated_data(), changed.associated_data());
}

#[test]
fn associated_data_binds_user_scope() {
    let changed = EncryptionContext::new(
        "it.aureaos.clipboard",
        KeyScope::UserProfile("profile-2".to_owned()),
        b"history-entry-42".to_vec(),
        KeyPurpose::ClipboardHistory,
        1,
    )
    .expect("valid context");
    assert_ne!(context().associated_data(), changed.associated_data());
}

#[test]
fn associated_data_binds_record_identity() {
    let changed = EncryptionContext::new(
        "it.aureaos.clipboard",
        KeyScope::UserProfile("profile-1".to_owned()),
        b"history-entry-43".to_vec(),
        KeyPurpose::ClipboardHistory,
        1,
    )
    .expect("valid context");
    assert_ne!(context().associated_data(), changed.associated_data());
}

#[test]
fn associated_data_binds_key_purpose_and_schema_version() {
    let changed_purpose = EncryptionContext::new(
        "it.aureaos.clipboard",
        KeyScope::UserProfile("profile-1".to_owned()),
        b"history-entry-42".to_vec(),
        KeyPurpose::ApplicationData,
        1,
    )
    .expect("valid context");
    let changed_version = EncryptionContext::new(
        "it.aureaos.clipboard",
        KeyScope::UserProfile("profile-1".to_owned()),
        b"history-entry-42".to_vec(),
        KeyPurpose::ClipboardHistory,
        2,
    )
    .expect("valid context");

    assert_ne!(
        context().associated_data(),
        changed_purpose.associated_data()
    );
    assert_ne!(
        context().associated_data(),
        changed_version.associated_data()
    );
}

#[test]
fn invalid_contexts_are_rejected() {
    assert!(
        EncryptionContext::new(
            " ",
            KeyScope::UserProfile("profile-1".to_owned()),
            b"record".to_vec(),
            KeyPurpose::ApplicationData,
            1,
        )
        .is_err()
    );
    assert!(
        EncryptionContext::new(
            "it.aureaos.example",
            KeyScope::UserProfile("profile-1".to_owned()),
            Vec::new(),
            KeyPurpose::ApplicationData,
            1,
        )
        .is_err()
    );
    assert!(
        EncryptionContext::new(
            "it.aureaos.example",
            KeyScope::UserProfile("profile-1".to_owned()),
            b"record".to_vec(),
            KeyPurpose::ApplicationData,
            0,
        )
        .is_err()
    );
}

#[test]
fn scan_resource_budget_rejects_zero_required_limits() {
    use super::ScanResourceBudget;

    assert!(ScanResourceBudget::new(0, 1, 1, 1, 1, 0, 1).is_err());
    assert!(ScanResourceBudget::new(1, 0, 1, 1, 1, 0, 1).is_err());
    assert!(ScanResourceBudget::new(1, 1, 0, 1, 1, 0, 1).is_err());
    assert!(ScanResourceBudget::new(1, 1, 1, 0, 1, 0, 1).is_err());
    assert!(ScanResourceBudget::new(1, 1, 1, 1, 0, 0, 1).is_err());
    assert!(ScanResourceBudget::new(1, 1, 1, 1, 1, 0, 0).is_err());
}

#[test]
fn scan_resource_budget_preserves_policy_limits() {
    use super::ScanResourceBudget;

    let budget = ScanResourceBudget::new(
        250,
        1_000,
        8 * 1024 * 1024,
        16 * 1024 * 1024,
        4 * 1024 * 1024,
        3,
        1,
    )
    .expect("valid bounded scan budget");

    assert_eq!(budget.cpu_time_limit_ms(), 250);
    assert_eq!(budget.wall_time_limit_ms(), 1_000);
    assert_eq!(budget.memory_limit_bytes(), 8 * 1024 * 1024);
    assert_eq!(budget.io_limit_bytes(), 16 * 1024 * 1024);
    assert_eq!(budget.file_size_limit_bytes(), 4 * 1024 * 1024);
    assert_eq!(budget.archive_depth_limit(), 3);
    assert_eq!(budget.concurrency_limit(), 1);
}

#[test]
fn threat_intelligence_source_ids_are_bounded_and_canonical() {
    use super::{MAX_THREAT_INTEL_SOURCE_ID_BYTES, ThreatIntelMetadataError, ThreatIntelSourceId};

    assert_eq!(
        ThreatIntelSourceId::new("clamav.talos")
            .expect("valid source")
            .as_str(),
        "clamav.talos"
    );
    assert_eq!(
        ThreatIntelSourceId::new("").unwrap_err(),
        ThreatIntelMetadataError::InvalidSourceId
    );
    assert_eq!(
        ThreatIntelSourceId::new("../untrusted").unwrap_err(),
        ThreatIntelMetadataError::InvalidSourceId
    );
    assert_eq!(
        ThreatIntelSourceId::new("has space").unwrap_err(),
        ThreatIntelMetadataError::InvalidSourceId
    );
    assert_eq!(
        ThreatIntelSourceId::new("a".repeat(MAX_THREAT_INTEL_SOURCE_ID_BYTES + 1)).unwrap_err(),
        ThreatIntelMetadataError::InvalidSourceId
    );
}

#[test]
fn threat_intelligence_generation_validates_version_and_expiry() {
    use super::{ThreatIntelGeneration, ThreatIntelMetadataError, ThreatIntelSourceId};

    let source = ThreatIntelSourceId::new("clamav.talos").expect("valid source");
    assert_eq!(
        ThreatIntelGeneration::new(source.clone(), 0, 100, 200, [7; 32], 12).unwrap_err(),
        ThreatIntelMetadataError::InvalidVersion
    );
    assert_eq!(
        ThreatIntelGeneration::new(source.clone(), 1, 200, 200, [7; 32], 12).unwrap_err(),
        ThreatIntelMetadataError::InvalidValidityWindow
    );
    assert_eq!(
        ThreatIntelGeneration::new(source.clone(), 1, 201, 200, [7; 32], 12).unwrap_err(),
        ThreatIntelMetadataError::InvalidValidityWindow
    );

    let generation =
        ThreatIntelGeneration::new(source, 42, 100, 200, [7; 32], 12).expect("valid generation");
    assert_eq!(generation.version(), 42);
    assert_eq!(generation.entry_count(), 12);
    assert_eq!(generation.content_digest_sha256(), &[7; 32]);
    assert!(!generation.is_valid_at(99));
    assert!(generation.is_valid_at(100));
    assert!(generation.is_valid_at(199));
    assert!(!generation.is_valid_at(200));
}

#[test]
fn threat_intelligence_indicator_ids_are_bounded_and_canonical() {
    use super::{
        MAX_THREAT_INTEL_INDICATOR_ID_BYTES, ThreatIntelIndicatorId, ThreatIntelLookupError,
    };

    assert_eq!(
        ThreatIntelIndicatorId::new("clamav:sha256:1234")
            .expect("valid indicator")
            .as_str(),
        "clamav:sha256:1234"
    );
    assert_eq!(
        ThreatIntelIndicatorId::new("../bad").unwrap_err(),
        ThreatIntelLookupError::InvalidIndicatorId
    );
    assert_eq!(
        ThreatIntelIndicatorId::new("bad id").unwrap_err(),
        ThreatIntelLookupError::InvalidIndicatorId
    );
    assert_eq!(
        ThreatIntelIndicatorId::new("x".repeat(MAX_THREAT_INTEL_INDICATOR_ID_BYTES + 1))
            .unwrap_err(),
        ThreatIntelLookupError::InvalidIndicatorId
    );
}

#[test]
fn threat_intelligence_lookup_states_keep_no_match_distinct_from_unavailable() {
    use super::{ThreatIntelGeneration, ThreatIntelLookupResult, ThreatIntelSourceId};

    let source = ThreatIntelSourceId::new("clamav.talos").expect("valid source");
    let generation =
        ThreatIntelGeneration::new(source, 7, 100, 200, [9; 32], 25).expect("valid generation");
    let no_match = ThreatIntelLookupResult::NoMatch {
        generation: generation.clone(),
    };
    let stale = ThreatIntelLookupResult::Stale {
        generation: generation.clone(),
    };

    assert_ne!(no_match, ThreatIntelLookupResult::Unavailable);
    assert_ne!(no_match, stale);
    assert_eq!(no_match, ThreatIntelLookupResult::NoMatch { generation });
}

#[test]
fn threat_intelligence_match_retains_source_and_indicator_provenance() {
    use super::{ThreatIntelIndicatorId, ThreatIntelMatch, ThreatIntelSourceId};

    let source = ThreatIntelSourceId::new("clamav.talos").expect("valid source");
    let indicator = ThreatIntelIndicatorId::new("sig:123").expect("valid indicator");
    let matched = ThreatIntelMatch::new(source.clone(), indicator.clone());

    assert_eq!(matched.source(), &source);
    assert_eq!(matched.indicator_id(), &indicator);
}

#[test]
fn threat_generation_staging_does_not_replace_active_generation() {
    use super::{ThreatIntelGeneration, ThreatIntelGenerationSet, ThreatIntelSourceId};

    let source = ThreatIntelSourceId::new("clamav.talos").expect("valid source");
    let first =
        ThreatIntelGeneration::new(source.clone(), 1, 100, 500, [1; 32], 10).expect("generation");
    let second =
        ThreatIntelGeneration::new(source.clone(), 2, 200, 600, [2; 32], 20).expect("generation");
    let mut set = ThreatIntelGenerationSet::new(source);

    set.stage(first.clone(), 150)
        .expect("stage first generation");
    set.activate_staged(150).expect("activate first generation");
    set.stage(second.clone(), 250)
        .expect("stage second generation");

    assert_eq!(set.active(), Some(&first));
    assert_eq!(set.previous(), None);
    assert_eq!(set.staged(), Some(&second));

    set.activate_staged(250)
        .expect("activate second generation");
    assert_eq!(set.active(), Some(&second));
    assert_eq!(set.previous(), Some(&first));
    assert_eq!(set.staged(), None);
}

#[test]
fn threat_generation_rejects_source_mismatch_and_version_rollback() {
    use super::{
        ThreatIntelGeneration, ThreatIntelGenerationError, ThreatIntelGenerationSet,
        ThreatIntelSourceId,
    };

    let source = ThreatIntelSourceId::new("clamav.talos").expect("valid source");
    let other_source = ThreatIntelSourceId::new("other.feed").expect("valid source");
    let mut set = ThreatIntelGenerationSet::new(source.clone());
    let wrong_source =
        ThreatIntelGeneration::new(other_source, 1, 100, 500, [1; 32], 10).expect("generation");
    assert_eq!(
        set.stage(wrong_source, 150).unwrap_err(),
        ThreatIntelGenerationError::SourceMismatch
    );

    let first =
        ThreatIntelGeneration::new(source.clone(), 2, 100, 500, [2; 32], 10).expect("generation");
    set.stage(first, 150).expect("stage first generation");
    set.activate_staged(150).expect("activate first generation");
    let rollback =
        ThreatIntelGeneration::new(source, 1, 100, 500, [1; 32], 10).expect("generation");
    assert_eq!(
        set.stage(rollback, 150).unwrap_err(),
        ThreatIntelGenerationError::VersionNotNewer
    );
}

#[test]
fn threat_generation_rejects_expired_or_not_yet_valid_candidates() {
    use super::{
        ThreatIntelGeneration, ThreatIntelGenerationError, ThreatIntelGenerationSet,
        ThreatIntelSourceId,
    };

    let source = ThreatIntelSourceId::new("clamav.talos").expect("valid source");
    let mut set = ThreatIntelGenerationSet::new(source.clone());
    let future =
        ThreatIntelGeneration::new(source.clone(), 1, 200, 300, [1; 32], 10).expect("generation");
    assert_eq!(
        set.stage(future, 150).unwrap_err(),
        ThreatIntelGenerationError::CandidateNotCurrentlyValid
    );

    let expired = ThreatIntelGeneration::new(source, 1, 100, 200, [1; 32], 10).expect("generation");
    assert_eq!(
        set.stage(expired, 200).unwrap_err(),
        ThreatIntelGenerationError::CandidateNotCurrentlyValid
    );
}

#[test]
fn threat_generation_rechecks_expiry_before_activation() {
    use super::{
        ThreatIntelGeneration, ThreatIntelGenerationError, ThreatIntelGenerationSet,
        ThreatIntelSourceId,
    };

    let source = ThreatIntelSourceId::new("clamav.talos").expect("valid source");
    let candidate =
        ThreatIntelGeneration::new(source.clone(), 1, 100, 200, [1; 32], 10).expect("generation");
    let mut set = ThreatIntelGenerationSet::new(source);
    set.stage(candidate, 150).expect("stage valid generation");

    assert_eq!(
        set.activate_staged(200).unwrap_err(),
        ThreatIntelGenerationError::StagedGenerationNoLongerValid
    );
    assert!(set.active().is_none());
    assert!(set.staged().is_some());
}

#[test]
fn threat_generation_rejects_replacement_until_staged_candidate_is_resolved() {
    use super::{
        ThreatIntelGeneration, ThreatIntelGenerationError, ThreatIntelGenerationSet,
        ThreatIntelSourceId,
    };

    let source = ThreatIntelSourceId::new("clamav.talos").expect("valid source");
    let first =
        ThreatIntelGeneration::new(source.clone(), 1, 100, 500, [1; 32], 10).expect("generation");
    let second =
        ThreatIntelGeneration::new(source.clone(), 2, 100, 500, [2; 32], 10).expect("generation");
    let mut set = ThreatIntelGenerationSet::new(source);
    set.stage(first, 150).expect("stage first generation");

    assert_eq!(
        set.stage(second, 150).unwrap_err(),
        ThreatIntelGenerationError::StagedGenerationAlreadyExists
    );
    set.discard_staged().expect("discard staged generation");
    assert!(set.staged().is_none());
    assert!(set.discard_staged().is_err());
}

#[test]
fn threat_generation_freshness_reports_each_slot_independently() {
    use super::{
        ThreatIntelGeneration, ThreatIntelGenerationSet, ThreatIntelGenerationState,
        ThreatIntelSourceId,
    };

    let source = ThreatIntelSourceId::new("clamav.talos").expect("valid source");
    let first =
        ThreatIntelGeneration::new(source.clone(), 1, 100, 200, [1; 32], 10).expect("generation");
    let second =
        ThreatIntelGeneration::new(source.clone(), 2, 150, 300, [2; 32], 10).expect("generation");
    let mut set = ThreatIntelGenerationSet::new(source);
    set.stage(first, 150).expect("stage first generation");
    set.activate_staged(150).expect("activate first generation");
    set.stage(second, 160).expect("stage second generation");

    let freshness = set.freshness_at(200);
    assert_eq!(freshness.active, ThreatIntelGenerationState::Expired);
    assert_eq!(freshness.previous, ThreatIntelGenerationState::Absent);
    assert_eq!(freshness.staged, ThreatIntelGenerationState::Current);
}
