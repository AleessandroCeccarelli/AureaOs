// SPDX-License-Identifier: GPL-3.0-or-later
use super::{AiBackendAvailability, AiBackendState, AiExecutionMode, AiRuntimeStatus};

fn status(
    active_mode: AiExecutionMode,
    online: AiBackendState,
    local: AiBackendState,
) -> AiRuntimeStatus {
    AiRuntimeStatus {
        active_mode,
        online_chatgpt: AiBackendAvailability {
            state: online,
            model_label: None,
        },
        local_model: AiBackendAvailability {
            state: local,
            model_label: Some("Aurea Local".into()),
        },
    }
}

#[test]
fn local_backend_remains_available_without_network() {
    let runtime = status(
        AiExecutionMode::LocalModel,
        AiBackendState::Unavailable,
        AiBackendState::Ready,
    );
    assert!(runtime.has_available_backend());
    assert!(runtime.is_local_ready());
    assert!(!runtime.is_online_ready());
}

#[test]
fn online_backend_can_be_ready_without_local_model() {
    let runtime = status(
        AiExecutionMode::OnlineChatGpt,
        AiBackendState::Ready,
        AiBackendState::ModelNotInstalled,
    );
    assert!(runtime.has_available_backend());
    assert!(runtime.is_online_ready());
    assert!(!runtime.is_local_ready());
}

#[test]
fn unavailable_mode_does_not_hide_backend_readiness() {
    let runtime = status(
        AiExecutionMode::Unavailable,
        AiBackendState::Unavailable,
        AiBackendState::LoadingModel,
    );
    assert!(!runtime.has_available_backend());
}
