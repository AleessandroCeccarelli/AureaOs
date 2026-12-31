// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — App Window (Wayland)
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared-memory pixel buffers (`wl_shm`), recycled once the compositor
//! releases them.

use std::{
    fs::File,
    os::fd::{AsFd, FromRawFd},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use aurea_app_window::App;
use memmap2::MmapMut;
use wayland_client::{
    Connection, Dispatch, QueueHandle,
    protocol::{
        wl_buffer::{self, WlBuffer},
        wl_shm::{self, WlShm},
        wl_shm_pool::WlShmPool,
    },
};

use crate::host::Host;

/// More buffers than this in flight means the compositor stopped releasing.
const MAX_BUFFERS: usize = 6;

#[derive(Debug)]
pub enum ShmError {
    Create(std::io::Error),
    TooManyBuffers,
}

struct Slot {
    buffer: WlBuffer,
    map: MmapMut,
    width: u32,
    height: u32,
    busy: Arc<AtomicBool>,
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.buffer.destroy();
    }
}

pub struct ShmBuffers {
    shm: WlShm,
    slots: Vec<Slot>,
}

impl ShmBuffers {
    pub fn new(shm: WlShm) -> Self {
        Self {
            shm,
            slots: Vec::new(),
        }
    }

    /// Copies premultiplied ARGB `pixels` into a free buffer and returns it.
    pub fn fill<A: App + 'static>(
        &mut self,
        qh: &QueueHandle<Host<A>>,
        width: u32,
        height: u32,
        pixels: &[u8],
    ) -> Result<WlBuffer, ShmError> {
        // Buffers of another size can never be reused: free the idle ones.
        self.slots.retain(|slot| {
            slot.busy.load(Ordering::Acquire) || (slot.width == width && slot.height == height)
        });
        let free = self.slots.iter().position(|slot| {
            !slot.busy.load(Ordering::Acquire) && slot.width == width && slot.height == height
        });
        let index = match free {
            Some(index) => index,
            None => {
                if self.slots.len() >= MAX_BUFFERS {
                    return Err(ShmError::TooManyBuffers);
                }
                let slot = self.create_slot(qh, width, height)?;
                self.slots.push(slot);
                self.slots.len() - 1
            }
        };
        let slot = &mut self.slots[index];
        let length = slot.map.len().min(pixels.len());
        slot.map[..length].copy_from_slice(&pixels[..length]);
        slot.busy.store(true, Ordering::Release);
        Ok(slot.buffer.clone())
    }

    fn create_slot<A: App + 'static>(
        &self,
        qh: &QueueHandle<Host<A>>,
        width: u32,
        height: u32,
    ) -> Result<Slot, ShmError> {
        let stride = width as usize * 4;
        let size = stride * height as usize;
        let file = anonymous_file(size).map_err(ShmError::Create)?;
        // SAFETY: the file is private to this process and only this mapping
        // and the compositor's read-only mapping use it; it is never truncated.
        let map = unsafe { MmapMut::map_mut(&file) }.map_err(ShmError::Create)?;
        let pool = self.shm.create_pool(file.as_fd(), size as i32, qh, ());
        let busy = Arc::new(AtomicBool::new(false));
        let buffer = pool.create_buffer(
            0,
            width as i32,
            height as i32,
            stride as i32,
            wl_shm::Format::Argb8888,
            qh,
            Arc::clone(&busy),
        );
        // The buffer keeps the memory alive; the pool object is not needed.
        pool.destroy();
        Ok(Slot {
            buffer,
            map,
            width,
            height,
            busy,
        })
    }
}

fn anonymous_file(size: usize) -> std::io::Result<File> {
    // SAFETY: the name is a valid NUL-terminated string.
    let descriptor =
        unsafe { libc::memfd_create(c"aurea-app-window-shm".as_ptr(), libc::MFD_CLOEXEC) };
    if descriptor < 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: memfd_create returned a fresh descriptor that we now own.
    let file = unsafe { File::from_raw_fd(descriptor) };
    file.set_len(size as u64)?;
    Ok(file)
}

impl<A: App + 'static> Dispatch<WlShm, ()> for Host<A> {
    fn event(
        _: &mut Self,
        _: &WlShm,
        _: wl_shm::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // Argb8888 is mandatory for every compositor; format events are moot.
    }
}

impl<A: App + 'static> Dispatch<WlShmPool, ()> for Host<A> {
    fn event(
        _: &mut Self,
        _: &WlShmPool,
        _: <WlShmPool as wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl<A: App + 'static> Dispatch<WlBuffer, Arc<AtomicBool>> for Host<A> {
    fn event(
        _: &mut Self,
        _: &WlBuffer,
        event: wl_buffer::Event,
        busy: &Arc<AtomicBool>,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if matches!(event, wl_buffer::Event::Release) {
            busy.store(false, Ordering::Release);
        }
    }
}
