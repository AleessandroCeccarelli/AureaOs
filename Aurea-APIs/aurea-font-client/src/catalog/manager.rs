// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Font Catalog Client
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared D-Bus manager implementing the transport-neutral catalog provider.

use std::{
    sync::{Arc, Mutex, PoisonError, atomic::{AtomicBool, Ordering}, mpsc::{self, Receiver}},
};

use aurea_desktop_api::fonts::{
    FontCatalogChange, FontCatalogError, FontCatalogGeneration, FontCatalogPage,
    FontCatalogProvider, FontFaceData, FontFaceDescriptor, FontFaceId, FontEmojiSupport, FontStyle,
    FontVariationAxis,
};
use zbus::{blocking::Connection, zvariant::OwnedFd as ZbusOwnedFd};

use super::descriptor::read_sealed_face;
use super::{BUS_NAME, INTERFACE, OBJECT_PATH, map_error, start_listener};

/// One shareable client instance for every font consumer in an application.
pub struct FontCatalogClient {
    manager: Arc<FontCatalogManager>,
}

impl FontCatalogClient {
    /// Connects to the AureaOS user-session service.
    pub fn session() -> Result<Self, FontCatalogError> {
        Self::with_connection(Connection::session().map_err(|_| FontCatalogError::NotAvailable)?, BusTarget::Session)
    }

    /// Connects to a supplied D-Bus address, primarily for isolated sessions.
    pub fn on_address(address: &str) -> Result<Self, FontCatalogError> {
        let connection = zbus::blocking::connection::Builder::address(address)
            .map_err(|_| FontCatalogError::NotAvailable)?
            .build()
            .map_err(|_| FontCatalogError::NotAvailable)?;
        Self::with_connection(connection, BusTarget::Address(address.to_owned()))
    }

    fn with_connection(connection: Connection, target: BusTarget) -> Result<Self, FontCatalogError> {
        Ok(Self {
            manager: Arc::new(FontCatalogManager {
                connection: Mutex::new(connection),
                target,
                listener_started: AtomicBool::new(false),
            }),
        })
    }

    /// Starts one invalidation stream. The receiver first obtains the current
    /// generation, then receives strictly newer service generations.
    pub fn subscribe_changes(&self) -> Receiver<FontCatalogChange> {
        if self.manager.listener_started.swap(true, Ordering::AcqRel) {
            let (_sender, receiver) = mpsc::sync_channel(0);
            return receiver;
        }
        start_listener(self.manager.clone())
    }
}

impl FontCatalogProvider for FontCatalogClient {
    fn primary_face(&self) -> Result<(FontCatalogGeneration, FontFaceId), FontCatalogError> {
        let connection = self.manager.connection.lock().unwrap_or_else(PoisonError::into_inner);
        let message = connection.call_method(
            Some(BUS_NAME), OBJECT_PATH, Some(INTERFACE), "PrimaryFace", &(),
        ).map_err(|error| map_error(&error))?;
        let (generation, face_id): (u64, u64) = message.body().deserialize().map_err(|_| FontCatalogError::NotAvailable)?;
        if generation == 0 || face_id == 0 {
            return Err(FontCatalogError::NotAvailable);
        }
        Ok((FontCatalogGeneration(generation), FontFaceId(face_id)))
    }

    fn list_faces(
        &self,
        generation: Option<FontCatalogGeneration>,
        cursor: Option<&str>,
        page_size: u16,
    ) -> Result<FontCatalogPage, FontCatalogError> {
        if !(1..=64).contains(&page_size)
            || generation.is_some_and(|value| value.0 == 0)
            || cursor.is_some_and(|value| value.len() > 32)
        {
            return Err(FontCatalogError::InvalidRequest);
        }
        let connection = self.manager.connection.lock().unwrap_or_else(PoisonError::into_inner);
        let message = connection.call_method(
            Some(BUS_NAME),
            OBJECT_PATH,
            Some(INTERFACE),
            "ListFaces",
            &(generation.map_or(0, |value| value.0), cursor.unwrap_or(""), page_size),
        ).map_err(|error| map_error(&error))?;
        let (generation, faces, next_cursor, done): (
            u64,
            Vec<(u64, String, String, u16, u32, u32, u32, Vec<(String, i32, i32, i32)>, String, String)>,
            String,
            bool,
        ) = message.body().deserialize().map_err(|_| FontCatalogError::NotAvailable)?;
        if generation == 0 || next_cursor.len() > 32 {
            return Err(FontCatalogError::InvalidRequest);
        }
        if faces.len() > usize::from(page_size) {
            return Err(FontCatalogError::ResourceLimit);
        }
        let faces = faces.into_iter().map(|face| {
            let emoji_support = match face.4 {
                0 => FontEmojiSupport::Unspecified,
                1 => FontEmojiSupport::Monochrome,
                2 => FontEmojiSupport::Color,
                _ => return Err(FontCatalogError::InvalidRequest),
            };
            let style = match face.5 {
                0 => FontStyle::Normal,
                1 => FontStyle::Italic,
                2 => FontStyle::Oblique,
                _ => return Err(FontCatalogError::InvalidRequest),
            };
            if face.1.is_empty() || face.1.len() > 256 || face.2.len() > 256
                || face.7.len() > 64 || face.8.len() > 2048 || face.9.len() > 256
            {
                return Err(FontCatalogError::InvalidRequest);
            }
            let variation_axes = face.7.into_iter().map(|axis| {
                let bytes = axis.0.as_bytes();
                if bytes.len() != 4 {
                    return Err(FontCatalogError::InvalidRequest);
                }
                let mut tag = [0; 4];
                tag.copy_from_slice(bytes);
                Ok(FontVariationAxis {
                    tag,
                    minimum: axis.1,
                    default: axis.2,
                    maximum: axis.3,
                })
            }).collect::<Result<Vec<_>, _>>()?;
            Ok(FontFaceDescriptor {
                id: FontFaceId(face.0),
                family: face.1,
                style_name: face.2,
                weight: face.3,
                emoji_support,
                style,
                face_index: face.6,
                variation_axes,
                upstream_url: (!face.8.is_empty()).then_some(face.8),
                license_id: (!face.9.is_empty()).then_some(face.9),
            })
        }).collect::<Result<Vec<_>, FontCatalogError>>()?;
        Ok(FontCatalogPage {
            generation: FontCatalogGeneration(generation),
            faces,
            next_cursor: (!next_cursor.is_empty()).then_some(next_cursor),
            done,
        })
    }

    fn open_face(
        &self,
        generation: FontCatalogGeneration,
        face_id: FontFaceId,
    ) -> Result<FontFaceData, FontCatalogError> {
        let connection = self.manager.connection.lock().unwrap_or_else(PoisonError::into_inner);
        let message = connection.call_method(
            Some(BUS_NAME),
            OBJECT_PATH,
            Some(INTERFACE),
            "OpenFace",
            &(generation.0, face_id.0),
        ).map_err(|error| map_error(&error))?;
        let (descriptor, byte_length, face_index): (ZbusOwnedFd, u64, u32) =
            message.body().deserialize().map_err(|_| FontCatalogError::NotAvailable)?;
        let descriptor: std::os::fd::OwnedFd = descriptor.into();
        let bytes = read_sealed_face(descriptor, byte_length)?;
        Ok(FontFaceData {
            generation,
            face_id,
            face_index,
            bytes: Arc::from(bytes),
        })
    }

    fn subscribe(&self) -> Receiver<FontCatalogChange> {
        self.subscribe_changes()
    }
}

/// Internal shared connection owner. It serializes calls on one D-Bus
/// connection while the independent signal listener uses its own connection.
pub(crate) struct FontCatalogManager {
    pub(crate) connection: Mutex<Connection>,
    pub(crate) target: BusTarget,
    listener_started: AtomicBool,
}

#[derive(Clone)]
pub(crate) enum BusTarget {
    Session,
    Address(String),
}

