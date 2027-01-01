// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Display transport observation and connector correlation boundaries.

mod correlation;
mod manager;
mod observation;

pub(crate) use correlation::{
    DisplayDrmTypecConnectorJoin, DisplayDrmTypecConnectorJoinState, DisplayDrmUsb4PortJoin,
    DisplayTypecUsb4PortJoinState, collect_drm_typec_connector_joins,
    extend_drm_typec_joins_to_usb4,
};
pub(crate) use manager::{DisplayTransportTopologyManager, DisplayTransportTopologyManagerError};
pub(crate) use observation::DisplayTransportTopologyObservation;
