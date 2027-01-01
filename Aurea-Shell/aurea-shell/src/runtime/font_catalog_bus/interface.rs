// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2026 Alessandro Ceccarelli

//! Authenticated D-Bus methods for the session-owned font catalog.

use std::{
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use aurea_desktop_api::{
    application::{
        ApplicationCapability, CapabilityRequest, PermissionBroker, PermissionDecision,
        PermissionScope,
    },
    fonts::{FontCatalogError, FontCatalogGeneration, FontCatalogProvider, FontFaceId},
};
use aurea_security::{LinuxSessionBusCallerResolver, ResolvedSessionBusCaller};
use zbus::{fdo, message::Header, zvariant};

use crate::runtime::font_catalog::FontDescriptorPreparer;

use super::quota::{FontCatalogQuota, QuotaError};

const PREPARATION_TIMEOUT: Duration = Duration::from_secs(5);

pub(crate) struct FontCatalogInterface {
    provider: Arc<dyn FontCatalogProvider>,
    preparer: Arc<FontDescriptorPreparer>,
    resolver: Arc<LinuxSessionBusCallerResolver>,
    broker: Arc<dyn PermissionBroker>,
    quota: Mutex<FontCatalogQuota>,
}

impl FontCatalogInterface {
    pub(crate) fn new(
        provider: Arc<dyn FontCatalogProvider>,
        preparer: Arc<FontDescriptorPreparer>,
        resolver: Arc<LinuxSessionBusCallerResolver>,
        broker: Arc<dyn PermissionBroker>,
    ) -> Self {
        Self {
            provider,
            preparer,
            resolver,
            broker,
            quota: Mutex::new(FontCatalogQuota::new()),
        }
    }

    fn authenticate(
        &self,
        header: &Header<'_>,
    ) -> fdo::Result<(String, ResolvedSessionBusCaller)> {
        let sender = header
            .sender()
            .map(|value| value.as_str().to_owned())
            .ok_or_else(|| fdo::Error::AccessDenied("missing D-Bus sender".to_owned()))?;
        if !is_unique_sender(&sender) {
            return Err(fdo::Error::AccessDenied("invalid D-Bus sender".to_owned()));
        }
        let caller = self
            .resolver
            .resolve_with_peer(&sender)
            .map_err(|_| fdo::Error::AccessDenied("caller identity could not be verified".to_owned()))?;
        caller.ensure_process_alive()
            .map_err(|_| fdo::Error::AccessDenied("caller process is no longer alive".to_owned()))?;
        Ok((sender, caller))
    }

    fn authorize_catalog_read(&self, caller: &ResolvedSessionBusCaller) -> fdo::Result<()> {
        let application = caller.application();
        let request = CapabilityRequest {
            capability: ApplicationCapability::FontCatalogRead,
            scope: PermissionScope::Session,
            purpose: "Read the AureaOS system font catalog and font resources".to_owned(),
        };
        match self
            .broker
            .request_capability(application, request)
            .map_err(|_| fdo::Error::Failed("permission broker unavailable".to_owned()))?
        {
            PermissionDecision::Granted => {}
            PermissionDecision::Denied | PermissionDecision::RequiresUserConsent => {
                return Err(fdo::Error::AccessDenied("font catalog access denied".to_owned()));
            }
        }
        if !self
            .broker
            .has_active_grant(application, ApplicationCapability::FontCatalogRead)
            .map_err(|_| fdo::Error::Failed("permission grant state unavailable".to_owned()))?
        {
            return Err(fdo::Error::AccessDenied("font catalog capability is not currently granted".to_owned()));
        }
        caller.ensure_process_alive()
            .map_err(|_| fdo::Error::AccessDenied("caller process is no longer alive".to_owned()))
    }

    fn allow_list(&self, sender: &str) -> fdo::Result<()> {
        self.quota
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .allow_list(sender, std::time::Instant::now())
            .map_err(quota_error)
    }

    fn allow_open(&self, sender: &str) -> fdo::Result<()> {
        self.quota
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .allow_open(sender, std::time::Instant::now())
            .map_err(quota_error)
    }
}

#[zbus::interface(name = "org.aureaos.Desktop1.FontCatalog1")]
impl FontCatalogInterface {
    /// Returns the canonical interface face for the current catalog generation.
    fn primary_face(&self, #[zbus(header)] header: Header<'_>) -> fdo::Result<(u64, u64)> {
        let (sender, caller) = self.authenticate(&header)?;
        self.allow_list(&sender)?;
        self.authorize_catalog_read(&caller)?;
        self.provider.primary_face().map(|(generation, face)| (generation.0, face.0)).map_err(catalog_error)
    }

    #[zbus(signal)]
    async fn catalog_changed(
        emitter: &zbus::object_server::SignalEmitter<'_>,
        generation: u64,
        change_kind: &str,
    ) -> zbus::Result<()>;
    /// Returns one generation-consistent page of at most 64 font faces.
    fn list_faces(
        &self,
        requested_generation: u64,
        cursor: String,
        page_size: u16,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<(
        u64,
        Vec<(u64, String, String, u16, u32, u32, u32, Vec<(String, i32, i32, i32)>, String, String)>,
        String,
        bool,
    )> {
        let (sender, caller) = self.authenticate(&header)?;
        self.allow_list(&sender)?;
        self.authorize_catalog_read(&caller)?;
        let generation = (requested_generation != 0)
            .then_some(FontCatalogGeneration(requested_generation));
        let cursor = (!cursor.is_empty()).then_some(cursor.as_str());
        let page = self
            .provider
            .list_faces(generation, cursor, page_size)
            .map_err(catalog_error)?;
        let faces = page
            .faces
            .into_iter()
            .map(|face| {
                let emoji_support = match face.emoji_support {
                    aurea_desktop_api::fonts::FontEmojiSupport::Unspecified => 0,
                    aurea_desktop_api::fonts::FontEmojiSupport::Monochrome => 1,
                    aurea_desktop_api::fonts::FontEmojiSupport::Color => 2,
                };
                let style = match face.style {
                    aurea_desktop_api::fonts::FontStyle::Normal => 0,
                    aurea_desktop_api::fonts::FontStyle::Italic => 1,
                    aurea_desktop_api::fonts::FontStyle::Oblique => 2,
                };
                let axes = face
                    .variation_axes
                    .into_iter()
                    .map(|axis| {
                        (
                            String::from_utf8_lossy(&axis.tag).into_owned(),
                            axis.minimum,
                            axis.default,
                            axis.maximum,
                        )
                    })
                    .collect();
                (
                    face.id.0,
                    face.family,
                    face.style_name,
                    face.weight,
                    emoji_support,
                    style,
                    face.face_index,
                    axes,
                    face.upstream_url.unwrap_or_default(),
                    face.license_id.unwrap_or_default(),
                )
            })
            .collect();
        Ok((
            page.generation.0,
            faces,
            page.next_cursor.unwrap_or_default(),
            page.done,
        ))
    }

    /// Returns a sealed immutable font descriptor over the session bus.
    fn open_face(
        &self,
        generation: u64,
        face_id: u64,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<(zvariant::OwnedFd, u64, u32)> {
        let (sender, caller) = self.authenticate(&header)?;
        self.allow_open(&sender)?;
        self.authorize_catalog_read(&caller)?;
        let generation = FontCatalogGeneration(generation);
        let face_id = FontFaceId(face_id);
        let completion = self
            .preparer
            .request(generation, face_id)
            .map_err(preparation_error)?;
        completion
            .recv_timeout(PREPARATION_TIMEOUT)
            .map_err(|_| fdo::Error::LimitsExceeded("font preparation timed out".to_owned()))?
            .map_err(preparation_error)?;
        let (descriptor, metadata) = self
            .preparer
            .prepared(generation, face_id)
            .map_err(preparation_error)?
            .ok_or_else(|| fdo::Error::Failed("prepared font descriptor unavailable".to_owned()))?;
        Ok((zvariant::OwnedFd::from(descriptor), metadata.byte_length, metadata.face_index))
    }
}

fn catalog_error(error: FontCatalogError) -> fdo::Error {
    match error {
        FontCatalogError::InvalidRequest => fdo::Error::InvalidArgs("invalid font catalog request".to_owned()),
        FontCatalogError::StaleGeneration => fdo::Error::Failed("font catalog generation is stale".to_owned()),
        FontCatalogError::FaceUnavailable => fdo::Error::UnknownObject("font face unavailable".to_owned()),
        FontCatalogError::ResourceLimit => fdo::Error::LimitsExceeded("font catalog resource limit reached".to_owned()),
        FontCatalogError::NotAvailable | FontCatalogError::IncompatibleVersion => {
            fdo::Error::Failed("font catalog unavailable".to_owned())
        }
    }
}

fn preparation_error(error: crate::runtime::font_catalog::FontPreparationError) -> fdo::Error {
    use crate::runtime::font_catalog::FontPreparationError as Error;
    match error {
        Error::StaleGeneration => fdo::Error::Failed("font catalog generation is stale".to_owned()),
        Error::FaceUnavailable => fdo::Error::UnknownObject("font face unavailable".to_owned()),
        Error::ResourceLimit => fdo::Error::LimitsExceeded("font preparation resource limit reached".to_owned()),
        Error::CatalogUnavailable | Error::PreparationFailed => {
            fdo::Error::Failed("font descriptor preparation unavailable".to_owned())
        }
    }
}

fn quota_error(error: QuotaError) -> fdo::Error {
    match error {
        QuotaError::SenderLimit | QuotaError::RateLimited => {
            fdo::Error::LimitsExceeded("font catalog request quota exceeded".to_owned())
        }
    }
}

fn is_unique_sender(sender: &str) -> bool {
    sender.len() <= 255
        && sender.starts_with(':')
        && sender.len() > 1
        && sender[1..].split('.').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
        })
}
