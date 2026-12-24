// SPDX-License-Identifier: GPL-3.0-or-later
//! Service identity, contracts, registration and observable state.

mod id;
mod lifecycle;
mod registration;
mod state;

pub use id::ServiceId;
pub use lifecycle::ServiceLifecycle;
pub use registration::ServiceRegistration;
pub use state::ServiceState;
