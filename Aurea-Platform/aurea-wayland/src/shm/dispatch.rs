// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! wl_shm, wl_shm_pool and wl_buffer request handling.

use wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, Resource,
    protocol::{
        wl_buffer::{self, WlBuffer},
        wl_shm::{self, WlShm},
        wl_shm_pool::{self, WlShmPool},
    },
};

use crate::{WaylandClientId, core::WaylandCoreState};

use super::{
    accounting::AccountingError,
    buffer::ShmBufferObjectData,
    format::ShmFormat,
    geometry::ShmBufferGeometry,
    pool::{PoolResizeError, ShmPool, ShmPoolObjectData},
    storage::ShmStorage,
};

/// Object data of a client-bound `wl_shm`.
#[derive(Debug, Default)]
pub struct ShmObjectData;

impl GlobalDispatch<WlShm, ()> for WaylandCoreState {
    fn bind(
        _state: &mut Self,
        _handle: &DisplayHandle,
        _client: &Client,
        resource: wayland_server::New<WlShm>,
        _global_data: &(),
        data_init: &mut DataInit<'_, Self>,
    ) {
        let shm = data_init.init(resource, ShmObjectData);
        for format in ShmFormat::ALL {
            shm.format(format.to_protocol());
        }
    }
}

impl Dispatch<WlShm, ShmObjectData> for WaylandCoreState {
    fn request(
        state: &mut Self,
        client: &Client,
        resource: &WlShm,
        request: wl_shm::Request,
        _data: &ShmObjectData,
        display: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        match request {
            wl_shm::Request::CreatePool { id, fd, size } => {
                let size = match u64::try_from(size) {
                    Ok(size) if size > 0 => size,
                    _ => {
                        data_init.init(id, ShmPoolObjectData::refused());
                        resource.post_error(
                            wl_shm::Error::InvalidStride as u32,
                            "pool size must be positive",
                        );
                        return;
                    }
                };
                let storage = match ShmStorage::new(fd, size) {
                    Ok(storage) => storage,
                    Err(_) => {
                        data_init.init(id, ShmPoolObjectData::refused());
                        resource.post_error(
                            wl_shm::Error::InvalidFd as u32,
                            "pool descriptor is not a regular file of the announced size",
                        );
                        return;
                    }
                };
                let client_id = WaylandClientId::from_client(client);
                let reservation = match state.shm.accounting().reserve_pool(&client_id, size) {
                    Ok(reservation) => reservation,
                    Err(error) => {
                        data_init.init(id, ShmPoolObjectData::refused());
                        kill_for_budget(client, display, error);
                        return;
                    }
                };
                data_init.init(
                    id,
                    ShmPoolObjectData::live(ShmPool::new(storage, size, reservation)),
                );
            }
            wl_shm::Request::Release => {}
            _ => {}
        }
    }
}

impl Dispatch<WlShmPool, ShmPoolObjectData> for WaylandCoreState {
    fn request(
        _state: &mut Self,
        client: &Client,
        resource: &WlShmPool,
        request: wl_shm_pool::Request,
        data: &ShmPoolObjectData,
        display: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        match request {
            wl_shm_pool::Request::CreateBuffer {
                id,
                offset,
                width,
                height,
                stride,
                format,
            } => {
                let Some(pool) = data.pool() else {
                    data_init.init(id, ShmBufferObjectData::refused());
                    return;
                };
                let Some(format) = format.into_result().ok().and_then(ShmFormat::from_protocol)
                else {
                    data_init.init(id, ShmBufferObjectData::refused());
                    resource.post_error(
                        wl_shm::Error::InvalidFormat as u32,
                        "pixel format is not supported",
                    );
                    return;
                };
                let geometry = match ShmBufferGeometry::new(
                    offset,
                    width,
                    height,
                    stride,
                    format,
                    pool.size(),
                ) {
                    Ok(geometry) => geometry,
                    Err(error) => {
                        data_init.init(id, ShmBufferObjectData::refused());
                        resource.post_error(
                            wl_shm::Error::InvalidStride as u32,
                            format!("buffer rectangle refused: {error:?}"),
                        );
                        return;
                    }
                };
                match pool.acquire_buffer_slot() {
                    Some(slot) => {
                        data_init.init(id, ShmBufferObjectData::new(slot, geometry, format));
                    }
                    None => {
                        data_init.init(id, ShmBufferObjectData::refused());
                        kill(
                            client,
                            display,
                            "AureaOS shared-memory buffer limit exceeded",
                        );
                    }
                }
            }
            wl_shm_pool::Request::Resize { size } => {
                let Some(pool) = data.pool() else { return };
                let Ok(size) = u64::try_from(size) else {
                    resource.post_error(wl_shm::Error::InvalidFd as u32, "negative pool size");
                    return;
                };
                match pool.grow_to(size) {
                    Ok(()) => {}
                    Err(PoolResizeError::Shrink) => {
                        resource.post_error(wl_shm::Error::InvalidFd as u32, "a pool cannot shrink")
                    }
                    Err(PoolResizeError::FileTooSmall) => resource.post_error(
                        wl_shm::Error::InvalidFd as u32,
                        "pool file is shorter than the new size",
                    ),
                    Err(PoolResizeError::Budget(error)) => kill_for_budget(client, display, error),
                }
            }
            wl_shm_pool::Request::Destroy => {}
            _ => {}
        }
    }
}

impl Dispatch<WlBuffer, ShmBufferObjectData> for WaylandCoreState {
    fn request(
        _state: &mut Self,
        _client: &Client,
        _resource: &WlBuffer,
        _request: wl_buffer::Request,
        _data: &ShmBufferObjectData,
        _display: &DisplayHandle,
        _data_init: &mut DataInit<'_, Self>,
    ) {
        // `destroy` is the only request; the library destroys the resource and
        // the buffer's pool slot is returned when its object data drops.
    }
}

fn kill_for_budget(client: &Client, display: &DisplayHandle, error: AccountingError) {
    let message = match error {
        AccountingError::PoolTooLarge => "AureaOS shared-memory pool size limit exceeded",
        AccountingError::TooManyPools => "AureaOS shared-memory pool count limit exceeded",
        AccountingError::ClientMemoryExceeded => "AureaOS shared-memory budget exceeded",
    };
    kill(client, display, message);
}

fn kill(client: &Client, display: &DisplayHandle, message: &str) {
    client.kill(display, crate::display_error::no_memory(message));
}
