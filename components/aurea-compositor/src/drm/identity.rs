// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Converts validated DRM observations into desktop physical-identity evidence.

use aurea_desktop_api::display::DisplayIdentityEvidence;

use super::{
    connector_identity::DrmConnectorIdentity, edid::EdidInfo, output::DrmOutputDescriptor,
};

/// Builds conservative physical-monitor evidence from a discovered DRM output.
///
/// Both validated EDID and a resolved sysfs connector path are required.
/// Runtime output IDs are deliberately excluded: they are not persistent
/// physical identities. Outputs without a usable unit serial remain valid
/// evidence, but the desktop resolver will require manual review.
pub fn identity_evidence_for_output(
    output: &DrmOutputDescriptor,
) -> Option<DisplayIdentityEvidence> {
    evidence_from_observation(output.edid()?, output.physical_identity()?)
}

fn evidence_from_observation(
    edid: &EdidInfo,
    connector: &DrmConnectorIdentity,
) -> Option<DisplayIdentityEvidence> {
    let serial = edid
        .serial_number()
        .map(str::to_owned)
        .or_else(|| (edid.numeric_serial() != 0).then(|| edid.numeric_serial().to_string()));

    let connector_path = format!(
        "{}#{}",
        connector.gpu_sysfs_path().display(),
        connector.connector_name()
    );

    DisplayIdentityEvidence::new(
        connector_path,
        edid.manufacturer(),
        edid.product_code(),
        serial,
    )
}

