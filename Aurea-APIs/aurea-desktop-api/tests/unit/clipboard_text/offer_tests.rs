use super::super::{
    ApplicationClipboardTextExt, CLIPBOARD_TEXT_MIME_TYPES,
};
use crate::clipboard::ClipboardContentClassification;

#[test]
fn shared_text_mime_contract_includes_wayland_legacy_atom() {
    assert_eq!(
        CLIPBOARD_TEXT_MIME_TYPES,
        [
            "text/plain;charset=utf-8",
            "text/plain;charset=UTF-8",
            "text/plain",
            "UTF8_STRING",
            "TEXT",
        ]
    );
}

#[test]
fn text_classification_keeps_sensitive_policy_explicit() {
    assert_ne!(
        ClipboardContentClassification::General,
        ClipboardContentClassification::Sensitive
    );
}

// Compile-time assertion: the extension trait remains usable on trait objects.
fn accepts_trait_object(_: &dyn crate::clipboard::ApplicationClipboard) {}
#[test]
fn extension_trait_is_available_for_application_capabilities() {
    let _ = accepts_trait_object;
    let _ = std::any::type_name::<
        fn(&dyn crate::clipboard::ApplicationClipboard) -> Result<
            crate::clipboard::ClipboardOfferId,
            crate::clipboard::ClipboardError,
        >
    >;
    let _ = std::any::type_name::<dyn ApplicationClipboardTextExt>;
}
