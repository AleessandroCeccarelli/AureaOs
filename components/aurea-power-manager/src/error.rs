// SPDX-License-Identifier: GPL-3.0-or-later
//! Typed failures shared by the service core and transport adapters.
pub type Result<T> = std::result::Result<T, PowerManagerError>;
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PowerManagerError {
    InvalidCaller,
    UnknownRequest,
    RequestNotPending,
    RequestExpired,
    ConfirmationDenied,
    AnotherTransitionInProgress,
    BackendUnavailable,
    PlatformConnectionUnavailable,
    BackendRejected,
}
impl std::fmt::Display for PowerManagerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let message = match self {
            Self::InvalidCaller => "caller identity is invalid",
            Self::UnknownRequest => "power request does not exist",
            Self::RequestNotPending => "power request is no longer pending",
            Self::RequestExpired => "power request has expired",
            Self::ConfirmationDenied => "Shell confirmation is not authorized",
            Self::AnotherTransitionInProgress => "another power transition is in progress",
            Self::BackendUnavailable => "power backend is unavailable",
            Self::PlatformConnectionUnavailable => "system power service connection is unavailable",
            Self::BackendRejected => "power backend rejected the transition",
        };
        f.write_str(message)
    }
}
impl std::error::Error for PowerManagerError {}
