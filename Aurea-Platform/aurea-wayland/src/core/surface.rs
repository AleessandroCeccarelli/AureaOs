// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! wl_surface resource identity and protocol-owned request state.

use std::sync::{Arc, Mutex};

use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, Resource, WEnum,
    backend::ObjectId,
    protocol::{
        wl_callback::{self, WlCallback},
        wl_surface::{self, WlSurface},
    },
};

use super::RegionObjectData;
use crate::{
    SurfaceBufferScale, SurfaceBufferTransform, WaylandClientId,
    core::frame_callback::FrameCallbackRegistration,
};

/// Buffer state visible at the atomic wl_surface commit boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceBufferCommit {
    Attached,
    Detached,
    Unchanged,
}

/// Role-specific protocol state that advances at a wl_surface commit.
pub trait SurfaceCommitHook: std::fmt::Debug + Send + Sync {
    fn on_commit(&self, buffer: SurfaceBufferCommit, next_serial: &mut dyn FnMut() -> u32);
}

mod commit;
mod role;

pub(in crate::core) use commit::{
    BufferAttachmentDelta, SurfaceCommitBufferChange, SurfaceCommitManager, SurfaceCommitRegistry,
    SurfaceCommitTransaction, SurfaceDamageAccounting,
};
pub use commit::{
    DamageRectangle, SurfaceBufferOffset, SurfaceBufferScale, SurfaceBufferTransform,
    SurfaceCommitSnapshot, SurfaceDamage,
};
pub use role::{SurfaceRoleAssignmentError, SurfaceRoleKind};

/// Opaque identity for one exact Wayland surface resource.
///
/// The backend ObjectId includes the owning client and protocol-object
/// generation. It remains safe against numeric Wayland object-ID reuse.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct WaylandSurfaceId(ObjectId);

impl WaylandSurfaceId {
    /// Captures the backend identity of a live wl_surface resource.
    pub fn from_resource(surface: &WlSurface) -> Self {
        Self(surface.id())
    }
}

/// Data attached to each client-created wl_surface.
#[derive(Clone, Debug)]
pub struct SurfaceObjectData {
    client_id: WaylandClientId,
    state: Arc<Mutex<SurfaceProtocolState>>,
    commit_hook: Arc<Mutex<Option<Arc<dyn SurfaceCommitHook>>>>,
    commit_manager: Arc<Mutex<SurfaceCommitManager>>,
}

impl SurfaceObjectData {
    pub(crate) fn new(
        client_id: WaylandClientId,
        damage_accounting: Arc<SurfaceDamageAccounting>,
    ) -> Self {
        Self {
            client_id: client_id.clone(),
            state: Arc::new(Mutex::new(SurfaceProtocolState::default())),
            commit_hook: Arc::new(Mutex::new(None)),
            commit_manager: Arc::new(Mutex::new(SurfaceCommitManager::new(
                client_id.clone(),
                damage_accounting,
            ))),
        }
    }

    /// Returns the server-assigned owner identity for this surface.
    pub fn client_id(&self) -> &WaylandClientId {
        &self.client_id
    }

    /// Reads the size, in pixels, of the buffer the surface last committed.
    /// The reader holds no reference back to the surface, so a role can keep
    /// it without making a cycle.
    pub(crate) fn committed_size_reader(
        &self,
    ) -> Arc<dyn Fn() -> Option<(u32, u32)> + Send + Sync> {
        let commits = self.commit_manager.clone();
        Arc::new(move || {
            let commits = commits
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let info = crate::shm::shm_buffer(commits.current().buffer()?)?.info()?;
            Some((info.width, info.height))
        })
    }

    pub(super) fn commit_manager(&self) -> Arc<Mutex<SurfaceCommitManager>> {
        self.commit_manager.clone()
    }

    pub(super) fn commit_hook_slot(&self) -> Arc<Mutex<Option<Arc<dyn SurfaceCommitHook>>>> {
        self.commit_hook.clone()
    }

    /// Installs the role-owned commit hook exactly once.
    pub(crate) fn install_commit_hook(&self, hook: Arc<dyn SurfaceCommitHook>) -> bool {
        let mut current = self
            .commit_hook
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if current.is_some() {
            return false;
        }
        *current = Some(hook);
        true
    }

    /// Claims the single live xdg_surface association for this wl_surface.
    pub(crate) fn claim_xdg_surface(&self) -> bool {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if state.xdg_surface_associated || state.role.is_some() {
            return false;
        }
        state.xdg_surface_associated = true;
        true
    }

    /// Releases an unroled xdg_surface association when its resource dies.
    pub(crate) fn release_unroled_xdg_surface(&self) {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if state.role.is_none() {
            state.xdg_surface_associated = false;
        }
    }

    /// Assigns the surface's one-time protocol role.
    ///
    /// A role is never cleared or replaced during the lifetime of a wl_surface.
    /// Destroying a role object does not make the underlying surface reusable
    /// for a different role.
    pub fn assign_role(
        &self,
        requested: SurfaceRoleKind,
    ) -> Result<(), SurfaceRoleAssignmentError> {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(existing) = state.role {
            return Err(SurfaceRoleAssignmentError::AlreadyAssigned {
                existing,
                requested,
            });
        }
        state.role = Some(requested);
        Ok(())
    }

    /// Returns the currently assigned role, if the surface has one.
    pub fn role(&self) -> Option<SurfaceRoleKind> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .role
    }

    /// Claims the subsurface role, allowing reuse only after a prior
    /// wl_subsurface role object was destroyed.
    pub(crate) fn claim_subsurface_role(&self) -> Result<(), SurfaceRoleAssignmentError> {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if state.xdg_surface_associated {
            return Err(SurfaceRoleAssignmentError::AlreadyAssigned {
                existing: state.role.unwrap_or(SurfaceRoleKind::XdgToplevel),
                requested: SurfaceRoleKind::Subsurface,
            });
        }
        match state.role {
            None => {
                state.role = Some(SurfaceRoleKind::Subsurface);
                Ok(())
            }
            Some(SurfaceRoleKind::Subsurface) => Ok(()),
            Some(existing) => Err(SurfaceRoleAssignmentError::AlreadyAssigned {
                existing,
                requested: SurfaceRoleKind::Subsurface,
            }),
        }
    }

    /// Reports whether a live xdg_surface association prevents subsurface use.
    pub(crate) fn has_xdg_surface_association(&self) -> bool {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .xdg_surface_associated
    }

    /// Reports whether the surface already owns a subsurface role.
    pub(crate) fn has_subsurface_role(&self) -> bool {
        self.role() == Some(SurfaceRoleKind::Subsurface)
    }

    /// Returns a snapshot of the protocol-level surface state.
    pub fn snapshot(&self) -> SurfaceProtocolState {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

/// Protocol state retained for a wl_surface object.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SurfaceProtocolState {
    /// Number of commit requests received by this surface.
    pub commit_count: u64,
    /// Whether the client has requested destruction of this object.
    pub destroy_requested: bool,
    /// The one-time protocol role assigned to this surface, if any.
    pub role: Option<SurfaceRoleKind>,
    /// Whether a live xdg_surface resource currently references this surface.
    pub xdg_surface_associated: bool,
}

impl Dispatch<WlSurface, SurfaceObjectData> for super::WaylandCoreState {
    fn request(
        state: &mut Self,
        client: &Client,
        resource: &WlSurface,
        request: wl_surface::Request,
        data: &SurfaceObjectData,
        display: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        match request {
            wl_surface::Request::Frame { callback } => {
                let callback = data_init.init(callback, ());
                let Some(reservation) = state
                    .frame_callback_accounting
                    .reserve(data.client_id().clone())
                else {
                    client.kill(
                        display,
                        crate::display_error::no_memory(
                            "AureaOS client-wide frame callback limit exceeded",
                        ),
                    );
                    return;
                };
                let registration =
                    FrameCallbackRegistration::new(callback, data.client_id().clone(), reservation);
                let staged = data
                    .commit_manager
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .stage_frame_callback(registration);
                if staged.is_err() {
                    client.kill(
                        display,
                        crate::display_error::no_memory(
                            "AureaOS frame callback queue limit exceeded",
                        ),
                    );
                }
            }
            wl_surface::Request::Attach { buffer, x, y } => {
                if resource.version() >= 5 && (x != 0 || y != 0) {
                    resource.post_error(
                        wl_surface::Error::InvalidOffset as u32,
                        "non-zero attach offsets are invalid for wl_surface version 5 or newer",
                    );
                    return;
                }

                let mut commits = data
                    .commit_manager
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if let Some(buffer) = buffer {
                    if resource.version() < 5 {
                        commits.stage_offset(x, y);
                    }
                    commits.stage_attachment(BufferAttachmentDelta::Attach(buffer));
                } else {
                    commits.stage_attachment(BufferAttachmentDelta::Detach);
                }
            }
            wl_surface::Request::Offset { x, y } => {
                data.commit_manager
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .stage_offset(x, y);
            }
            wl_surface::Request::SetBufferScale { scale } => {
                let Some(scale) = SurfaceBufferScale::from_protocol(scale) else {
                    resource.post_error(
                        wl_surface::Error::InvalidScale as u32,
                        "buffer scale must be greater than zero",
                    );
                    return;
                };
                data.commit_manager
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .stage_buffer_scale(scale);
            }
            wl_surface::Request::SetBufferTransform { transform } => {
                let transform = match transform {
                    WEnum::Value(transform) => SurfaceBufferTransform::from_protocol(transform),
                    WEnum::Unknown(_) => {
                        resource.post_error(
                            wl_surface::Error::InvalidTransform as u32,
                            "buffer transform is not a valid wl_output transform",
                        );
                        return;
                    }
                };
                data.commit_manager
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .stage_buffer_transform(transform);
            }
            wl_surface::Request::SetOpaqueRegion { region } => {
                let snapshot = match region {
                    Some(region) => {
                        let Some(region_data) = region.data::<RegionObjectData>() else {
                            return;
                        };
                        if region_data.client_id() != data.client_id() {
                            return;
                        }
                        match region_data.snapshot_shared() {
                            Ok(snapshot) => Some(snapshot),
                            Err(_) => {
                                client.kill(
                                    display,
                                    crate::display_error::no_memory(
                                        "AureaOS retained region snapshot budget exceeded",
                                    ),
                                );
                                return;
                            }
                        }
                    }
                    None => None,
                };
                data.commit_manager
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .stage_opaque_region(snapshot);
            }
            wl_surface::Request::SetInputRegion { region } => {
                let snapshot = match region {
                    Some(region) => {
                        let Some(region_data) = region.data::<RegionObjectData>() else {
                            return;
                        };
                        if region_data.client_id() != data.client_id() {
                            return;
                        }
                        match region_data.snapshot_shared() {
                            Ok(snapshot) => Some(snapshot),
                            Err(_) => {
                                client.kill(
                                    display,
                                    crate::display_error::no_memory(
                                        "AureaOS retained region snapshot budget exceeded",
                                    ),
                                );
                                return;
                            }
                        }
                    }
                    None => None,
                };
                data.commit_manager
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .stage_input_region(snapshot);
            }
            wl_surface::Request::Damage {
                x,
                y,
                width,
                height,
            } => {
                let accepted = data
                    .commit_manager
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .stage_surface_damage(x, y, width, height);
                if !accepted {
                    client.kill(
                        display,
                        crate::display_error::no_memory(
                            "AureaOS pending surface damage limit exceeded",
                        ),
                    );
                    return;
                }
            }
            wl_surface::Request::DamageBuffer {
                x,
                y,
                width,
                height,
            } => {
                let accepted = data
                    .commit_manager
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .stage_buffer_damage(x, y, width, height);
                if !accepted {
                    client.kill(
                        display,
                        crate::display_error::no_memory(
                            "AureaOS pending surface damage limit exceeded",
                        ),
                    );
                    return;
                }
            }
            wl_surface::Request::Commit => {
                let mut surface_state = data
                    .state
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                surface_state.commit_count = surface_state.commit_count.saturating_add(1);
                drop(surface_state);

                let surface_id = WaylandSurfaceId::from_resource(resource);
                let is_subsurface = data.role() == Some(SurfaceRoleKind::Subsurface);
                let commit_is_synchronized = if is_subsurface {
                    state
                        .surface_tree
                        .is_effectively_synchronized(&surface_id)
                        .unwrap_or(true)
                } else {
                    false
                };

                let change = if commit_is_synchronized {
                    let prepared = {
                        let mut commits = data
                            .commit_manager
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                        commits.prepare_commit(true)
                    };
                    match prepared {
                        Ok(Some(prepared)) => {
                            let change = data
                                .commit_manager
                                .lock()
                                .unwrap_or_else(std::sync::PoisonError::into_inner)
                                .publish_prepared(prepared, surface_id.clone());
                            match change {
                                Some(change) => change,
                                None => return,
                            }
                        }
                        Ok(None) => return,
                        Err(commit::SurfaceCommitError::DamageLimitExceeded) => {
                            client.kill(
                                display,
                                crate::display_error::no_memory(
                                    "AureaOS committed surface damage budget exceeded",
                                ),
                            );
                            return;
                        }
                        Err(commit::SurfaceCommitError::InvalidBufferSize) => {
                            resource.post_error(
                                wl_surface::Error::InvalidSize as u32,
                                "buffer dimensions must be divisible by the committed scale",
                            );
                            return;
                        }
                    }
                } else if let Some(accounting) = state.buffer_use_accounting.as_ref() {
                    let prepared = match state.surface_commits.prepare_commit(&surface_id, false) {
                        Ok(Some((owner, prepared, snapshot))) => {
                            let transition = match state.buffer_uses.prepare_snapshot(
                                surface_id.clone(),
                                owner,
                                &snapshot,
                                accounting,
                            ) {
                                Ok(transition) => transition,
                                Err(error) => {
                                    client.kill(
                                        display,
                                        crate::display_error::no_memory(&format!(
                                            "AureaOS BufferUse reservation failed: {error:?}"
                                        )),
                                    );
                                    return;
                                }
                            };
                            let prepared_resource = match state.prepare_resource_use(&transition) {
                                Ok(prepared_resource) => prepared_resource,
                                Err(error) => {
                                    client.kill(
                                        display,
                                        crate::display_error::no_memory(&format!(
                                            "AureaOS resource release reservation failed: {error:?}"
                                        )),
                                    );
                                    return;
                                }
                            };
                            (prepared, transition, prepared_resource)
                        }
                        Ok(None) => return,
                        Err(commit::SurfaceCommitError::DamageLimitExceeded) => {
                            client.kill(
                                display,
                                crate::display_error::no_memory(
                                    "AureaOS committed surface damage budget exceeded",
                                ),
                            );
                            return;
                        }
                        Err(commit::SurfaceCommitError::InvalidBufferSize) => {
                            resource.post_error(
                                wl_surface::Error::InvalidSize as u32,
                                "buffer dimensions must be divisible by the committed scale",
                            );
                            return;
                        }
                    };
                    let (prepared_commit, prepared_use, prepared_resource) = prepared;
                    let Some((change, _hook, generation, batches)) = state
                        .surface_commits
                        .publish_prepared(&surface_id, prepared_commit)
                    else {
                        if let Some(token) = prepared_resource {
                            let _ = state.resource_releases.cancel_prepared(token);
                        }
                        return;
                    };
                    if state.buffer_uses.publish_transition(prepared_use).is_err() {
                        // Both registries are owner-thread serialized. Reaching
                        // this branch means an internal invariant was violated.
                        client.kill(
                            display,
                            crate::display_error::no_memory(
                                "AureaOS BufferUse publication invariant failed",
                            ),
                        );
                        return;
                    }
                    if state.publish_resource_use(prepared_resource).is_err() {
                        client.kill(
                            display,
                            crate::display_error::no_memory(
                                "AureaOS resource release publication invariant failed",
                            ),
                        );
                        return;
                    }
                    state.register_frame_callback_batches(display, generation, batches);
                    change
                } else {
                    let change = {
                        let mut commits = data
                            .commit_manager
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                        commits.commit(false, surface_id.clone())
                    };
                    match change {
                        Ok(Some(change)) => change,
                        Ok(None) => return,
                        Err(commit::SurfaceCommitError::DamageLimitExceeded) => {
                            client.kill(
                                display,
                                crate::display_error::no_memory(
                                    "AureaOS committed surface damage budget exceeded",
                                ),
                            );
                            return;
                        }
                        Err(commit::SurfaceCommitError::InvalidBufferSize) => {
                            resource.post_error(
                                wl_surface::Error::InvalidSize as u32,
                                "buffer dimensions must be divisible by the committed scale",
                            );
                            return;
                        }
                    }
                };
                let change = match change {
                    commit::SurfaceCommitBufferChange::Attached => SurfaceBufferCommit::Attached,
                    commit::SurfaceCommitBufferChange::Detached => SurfaceBufferCommit::Detached,
                    commit::SurfaceCommitBufferChange::Unchanged => SurfaceBufferCommit::Unchanged,
                };

                if commit_is_synchronized {
                    let _ = state.surface_tree.record_subsurface_commit(&surface_id);
                }

                // A synchronized child commit is retained as a private snapshot.
                // Independently applicable commits may advance parent-owned
                // position/stacking state and release synchronized descendants.
                if !commit_is_synchronized {
                    if let Some((generation, batches)) = state
                        .surface_commits
                        .take_current_frame_callbacks(&surface_id)
                    {
                        state.register_frame_callback_batches(display, generation, batches);
                    }
                    state.release_cached_subtree(&surface_id, display);
                }

                if !commit_is_synchronized {
                    let hook = data
                        .commit_hook
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .clone();
                    if let Some(hook) = hook {
                        hook.on_commit(change, &mut || state.next_protocol_serial());
                    }
                }
            }
            wl_surface::Request::Destroy => {
                let surface_id = WaylandSurfaceId::from_resource(resource);
                state.forget_surface_for_seat(&surface_id);
                let orphaned_commits = state.surface_tree.remove_surface(&surface_id);
                for orphaned_surface in orphaned_commits {
                    state.apply_cached_surface(&orphaned_surface, display);
                    state.release_cached_subtree(&orphaned_surface, display);
                }
                state.surface_commits.remove(&surface_id);
                state.buffer_uses.retire_surface(&surface_id);
                if state.drain_quiescent_buffer_uses().is_err() {
                    state.queue_buffer_use_failure(data.client_id().clone());
                }
                state.frame_completions.remove_surface(&surface_id);
                data.state
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .destroy_requested = true;
            }
            _ => {}
        }
    }
}

impl Dispatch<WlCallback, ()> for super::WaylandCoreState {
    fn request(
        _state: &mut Self,
        _client: &Client,
        _resource: &WlCallback,
        _request: wl_callback::Request,
        _data: &(),
        _display: &DisplayHandle,
        _data_init: &mut DataInit<'_, Self>,
    ) {
    }
}
