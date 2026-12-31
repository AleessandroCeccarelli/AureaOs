// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop composition
// Copyright (C) 2026 Alessandro Ceccarelli

//! Display transport observation and connector correlation boundaries.

mod correlation;
mod observation;
mod manager;

pub(crate) use correlation::{
    collect_drm_typec_connector_joins, extend_drm_typec_joins_to_usb4,
    DisplayDrmTypecConnectorJoin, DisplayDrmTypecConnectorJoinState,
    DisplayDrmUsb4PortJoin, DisplayTypecUsb4PortJoinState,
};
pub(crate) use observation::DisplayTransportTopologyObservation;
pub(crate) use manager::{
    DisplayTransportTopologyBatch, DisplayTransportTopologyManager,
    DisplayTransportTopologyManagerError,
};
