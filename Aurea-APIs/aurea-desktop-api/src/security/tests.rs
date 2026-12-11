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
