// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Wayland resource data and request dispatch for one xdg_positioner.

use std::sync::{Arc, Mutex};

use wayland_protocols::xdg::shell::server::xdg_positioner::{self, XdgPositioner};
use wayland_server::{Client, DataInit, Dispatch, DisplayHandle, Resource, WEnum};

use crate::client_access::WaylandClientId;

use super::{PositionerAnchor, PositionerError, PositionerGravity, PositionerState};

/// Thread-safe protocol state attached to one client-created positioner.
#[derive(Clone, Debug)]
pub(in crate::xdg_shell) struct PositionerObjectData {
    client_id: WaylandClientId,
    state: Arc<Mutex<PositionerState>>,
}

impl PositionerObjectData {
    pub fn new(client_id: WaylandClientId) -> Self {
        Self {
            client_id,
            state: Arc::new(Mutex::new(PositionerState::default())),
        }
    }
}

impl PositionerObjectData {
    pub fn snapshot(&self) -> Result<super::PositionerSnapshot, PositionerError> {
        match self.state.lock() {
            Ok(state) => state.snapshot(),
            Err(poisoned) => poisoned.into_inner().snapshot(),
        }
    }

    fn update(
        &self,
        operation: impl FnOnce(&mut PositionerState) -> Result<(), PositionerError>,
    ) -> Result<(), PositionerError> {
        match self.state.lock() {
            Ok(mut state) => operation(&mut state),
            Err(poisoned) => operation(&mut poisoned.into_inner()),
        }
    }
}

impl Dispatch<XdgPositioner, PositionerObjectData> for crate::core::WaylandCoreState {
    fn request(
        _state: &mut Self,
        client: &Client,
        resource: &XdgPositioner,
        request: xdg_positioner::Request,
        data: &PositionerObjectData,
        _display: &DisplayHandle,
        _data_init: &mut DataInit<'_, Self>,
    ) {
        if data.client_id != WaylandClientId::from_client(client) {
            resource.post_error(
                xdg_positioner::Error::InvalidInput as u32,
                "positioner request client identity mismatch",
            );
            return;
        }

        let result = match request {
            xdg_positioner::Request::Destroy => Ok(()),
            xdg_positioner::Request::SetSize { width, height } => {
                data.update(|state| state.set_size(width, height))
            }
            xdg_positioner::Request::SetAnchorRect {
                x,
                y,
                width,
                height,
            } => data.update(|state| state.set_anchor_rect(x, y, width, height)),
            xdg_positioner::Request::SetAnchor { anchor } => {
                let anchor = match anchor {
                    WEnum::Value(anchor) => match anchor {
                        xdg_positioner::Anchor::None => PositionerAnchor::None,
                        xdg_positioner::Anchor::Top => PositionerAnchor::Top,
                        xdg_positioner::Anchor::Bottom => PositionerAnchor::Bottom,
                        xdg_positioner::Anchor::Left => PositionerAnchor::Left,
                        xdg_positioner::Anchor::Right => PositionerAnchor::Right,
                        xdg_positioner::Anchor::TopLeft => PositionerAnchor::TopLeft,
                        xdg_positioner::Anchor::BottomLeft => PositionerAnchor::BottomLeft,
                        xdg_positioner::Anchor::TopRight => PositionerAnchor::TopRight,
                        xdg_positioner::Anchor::BottomRight => PositionerAnchor::BottomRight,
                        _ => {
                            resource.post_error(
                                xdg_positioner::Error::InvalidInput as u32,
                                "unsupported positioner anchor value",
                            );
                            return;
                        }
                    },
                    WEnum::Unknown(_) => {
                        resource.post_error(
                            xdg_positioner::Error::InvalidInput as u32,
                            "invalid positioner anchor",
                        );
                        return;
                    }
                };
                data.update(|state| {
                    state.set_anchor(anchor);
                    Ok(())
                })
            }
            xdg_positioner::Request::SetGravity { gravity } => {
                let gravity = match gravity {
                    WEnum::Value(gravity) => match gravity {
                        xdg_positioner::Gravity::None => PositionerGravity::None,
                        xdg_positioner::Gravity::Top => PositionerGravity::Top,
                        xdg_positioner::Gravity::Bottom => PositionerGravity::Bottom,
                        xdg_positioner::Gravity::Left => PositionerGravity::Left,
                        xdg_positioner::Gravity::Right => PositionerGravity::Right,
                        xdg_positioner::Gravity::TopLeft => PositionerGravity::TopLeft,
                        xdg_positioner::Gravity::BottomLeft => PositionerGravity::BottomLeft,
                        xdg_positioner::Gravity::TopRight => PositionerGravity::TopRight,
                        xdg_positioner::Gravity::BottomRight => PositionerGravity::BottomRight,
                        _ => {
                            resource.post_error(
                                xdg_positioner::Error::InvalidInput as u32,
                                "unsupported positioner gravity value",
                            );
                            return;
                        }
                    },
                    WEnum::Unknown(_) => {
                        resource.post_error(
                            xdg_positioner::Error::InvalidInput as u32,
                            "invalid positioner gravity",
                        );
                        return;
                    }
                };
                data.update(|state| {
                    state.set_gravity(gravity);
                    Ok(())
                })
            }
            xdg_positioner::Request::SetConstraintAdjustment {
                constraint_adjustment,
            } => match constraint_adjustment {
                WEnum::Value(value) => data.update(|state| state.set_adjustments(value.bits())),
                WEnum::Unknown(_) => Err(PositionerError::InvalidConstraintAdjustment),
            },
            xdg_positioner::Request::SetOffset { x, y } => data.update(|state| {
                state.set_offset(x, y);
                Ok(())
            }),
            xdg_positioner::Request::SetReactive => data.update(|state| {
                state.set_reactive();
                Ok(())
            }),
            xdg_positioner::Request::SetParentSize {
                parent_width,
                parent_height,
            } => data.update(|state| {
                state.set_parent_geometry(parent_width, parent_height);
                Ok(())
            }),
            xdg_positioner::Request::SetParentConfigure { serial } => data.update(|state| {
                state.set_parent_configure(serial);
                Ok(())
            }),
            _ => Ok(()),
        };

        if let Err(error) = result {
            let message = match error {
                PositionerError::InvalidSize => "positioner size must be positive",
                PositionerError::NegativeAnchorRectangleSize => {
                    "positioner anchor rectangle dimensions cannot be negative"
                }
                PositionerError::InvalidConstraintAdjustment => {
                    "positioner contains unknown constraint adjustment flags"
                }
                PositionerError::IncompletePositioner => "positioner is incomplete",
            };
            resource.post_error(xdg_positioner::Error::InvalidInput as u32, message);
        }
    }
}
