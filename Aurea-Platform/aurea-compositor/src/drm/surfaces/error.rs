// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Errors from DRM output configuration and transitional surface ownership.

use std::{error::Error, fmt};

use drm::control::crtc;
use crate::output::OutputId;

/// Failures encountered while assigning CRTCs and creating DRM surfaces.
#[derive(Debug)]
pub enum DrmSurfaceManagerError {
    Discovery(String),
    MissingNativeConfiguration(OutputId),
    MissingSurface(OutputId),
    ConnectorQuery { output_id: OutputId, message: String },
    EncoderQuery { output_id: OutputId, encoder_id: u32, message: String },
    NoCompatibleCrtc(OutputId),
    DuplicateCrtc(crtc::Handle),
    SurfaceCreation { output_id: OutputId, message: String },
    SurfaceAlreadyManaged(OutputId),
}

impl fmt::Display for DrmSurfaceManagerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Discovery(message) => write!(f, "DRM output discovery failed: {message}"),
            Self::MissingNativeConfiguration(id) => write!(f, "DRM output {id} has no native connector/mode configuration"),
            Self::MissingSurface(id) => write!(f, "DRM output {id} has no managed native KMS surface"),
            Self::ConnectorQuery { output_id, message } => write!(f, "Failed to query connector for output {output_id}: {message}"),
            Self::EncoderQuery { output_id, encoder_id, message } => write!(f, "Failed to query encoder {encoder_id} for output {output_id}: {message}"),
            Self::NoCompatibleCrtc(id) => write!(f, "No unused compatible CRTC is available for output {id}"),
            Self::DuplicateCrtc(crtc) => write!(f, "CRTC {crtc:?} was assigned more than once"),
            Self::SurfaceCreation { output_id, message } => write!(f, "Failed to create DRM surface for output {output_id}: {message}"),
            Self::SurfaceAlreadyManaged(id) => write!(f, "DRM output {id} already has a managed native KMS surface"),
        }
    }
}

impl Error for DrmSurfaceManagerError {}
