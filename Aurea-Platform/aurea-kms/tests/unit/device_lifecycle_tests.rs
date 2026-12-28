// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-kms
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;

#[test]
fn device_cannot_close_until_every_dependent_owner_is_released() {
    let mut lifecycle = DrmDeviceLifecycle::new();
    lifecycle.open().unwrap();
    lifecycle.acquire(DrmDeviceResource::EventNotifier).unwrap();
    lifecycle.acquire(DrmDeviceResource::Renderer).unwrap();
    lifecycle.acquire(DrmDeviceResource::Renderer).unwrap();

    assert_eq!(
        lifecycle.begin_close(),
        Err(DrmDeviceLifecycleError::ResourcesStillOwned(vec![
            (DrmDeviceResource::EventNotifier, 1),
            (DrmDeviceResource::Renderer, 2),
        ]))
    );

    lifecycle.release(DrmDeviceResource::Renderer).unwrap();
    lifecycle.release(DrmDeviceResource::Renderer).unwrap();
    lifecycle.release(DrmDeviceResource::EventNotifier).unwrap();
    lifecycle.begin_close().unwrap();
    lifecycle.closed().unwrap();
    assert_eq!(lifecycle.phase(), DrmDevicePhase::Closed);
}

#[test]
fn pause_blocks_new_resource_acquisition_until_resume() {
    let mut lifecycle = DrmDeviceLifecycle::new();
    lifecycle.open().unwrap();
    lifecycle.pause().unwrap();
    assert_eq!(
        lifecycle.acquire(DrmDeviceResource::KmsSurface),
        Err(DrmDeviceLifecycleError::NotOpen)
    );
    lifecycle.resume().unwrap();
    lifecycle.acquire(DrmDeviceResource::KmsSurface).unwrap();
}

#[test]
fn each_open_uses_a_new_generation() {
    let mut lifecycle = DrmDeviceLifecycle::new();
    assert_eq!(lifecycle.open(), Ok(1));
    lifecycle.begin_close().unwrap();
    lifecycle.closed().unwrap();
    assert_eq!(lifecycle.open(), Ok(2));
}

#[test]
fn stale_release_cannot_underflow_resource_ownership() {
    let mut lifecycle = DrmDeviceLifecycle::new();
    lifecycle.open().unwrap();
    assert_eq!(
        lifecycle.release(DrmDeviceResource::Framebuffer),
        Err(DrmDeviceLifecycleError::ResourceNotOwned(
            DrmDeviceResource::Framebuffer
        ))
    );
    assert_eq!(lifecycle.resource_count(DrmDeviceResource::Framebuffer), 0);
}
