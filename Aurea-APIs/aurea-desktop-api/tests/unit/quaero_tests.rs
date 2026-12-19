// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

fn request(query: &str) -> QuaeroQueryRequest {
    QuaeroQueryRequest {
        session_id: QuaeroSessionId::new("session-1").unwrap(),
        query_id: QuaeroQueryId::new("query-1").unwrap(),
        query: query.into(),
        entry_point: QuaeroEntryPoint::DockPanel,
        max_results: 20,
        allow_ai_reasoning: true,
    }
}

#[test]
fn query_accepts_bounded_search_from_any_surface() {
    assert!(request("documenti AureaOS").validate().is_ok());
}

#[test]
fn query_rejects_empty_control_and_oversized_input() {
    assert_eq!(
        request("  ").validate(),
        Err(QuaeroContractError::EmptyQuery)
    );
    assert_eq!(
        request("bad\nquery").validate(),
        Err(QuaeroContractError::InvalidQuery)
    );
    assert_eq!(
        request(&"x".repeat(MAX_QUAERO_QUERY_BYTES + 1)).validate(),
        Err(QuaeroContractError::QueryTooLong)
    );
}

#[test]
fn query_rejects_unbounded_result_count() {
    let mut query = request("terminal");
    query.max_results = MAX_QUAERO_RESULTS + 1;
    assert_eq!(
        query.validate(),
        Err(QuaeroContractError::InvalidResultLimit)
    );
}

#[test]
fn file_result_requires_selection_and_content_authorization() {
    let result = QuaeroSearchResult {
        result_id: "file-1".into(),
        title: "Relazione".into(),
        summary: Some("Documento trovato".into()),
        provenance: QuaeroProvenance {
            source: QuaeroSourceKind::Files,
            source_label: "File Intelligence".into(),
            source_id: "opaque-file-ref".into(),
            location_label: None,
        },
        requires_user_selection: false,
        requires_content_authorization: false,
    };
    assert_eq!(
        result.validate(),
        Err(QuaeroContractError::FileAuthorizationRequired)
    );
}

#[test]
fn file_result_is_valid_when_authorization_is_explicit() {
    let mut result = QuaeroSearchResult {
        result_id: "file-1".into(),
        title: "Relazione".into(),
        summary: None,
        provenance: QuaeroProvenance {
            source: QuaeroSourceKind::Files,
            source_label: "File Intelligence".into(),
            source_id: "opaque-file-ref".into(),
            location_label: None,
        },
        requires_user_selection: true,
        requires_content_authorization: true,
    };
    assert!(result.validate().is_ok());
    result.title.clear();
    assert_eq!(result.validate(), Err(QuaeroContractError::InvalidResult));
}
