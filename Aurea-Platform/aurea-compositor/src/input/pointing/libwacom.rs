// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Optional, read-only model metadata adapter for the system libwacom database.
//!
//! The library is loaded dynamically. Missing packages, unknown models or
//! malformed device paths leave the input device fully usable without metadata.

use std::{
    ffi::{CStr, CString, c_char, c_int, c_void},
    os::unix::ffi::OsStrExt,
    path::Path,
};

use aurea_desktop_api::input::TabletModelMetadata;
use libloading::Library;

type DatabaseNew = unsafe extern "C" fn() -> *mut c_void;
type DatabaseDestroy = unsafe extern "C" fn(*mut c_void);
type DeviceFromPath =
    unsafe extern "C" fn(*const c_void, *const c_char, c_int, *mut c_void) -> *mut c_void;
type DeviceDestroy = unsafe extern "C" fn(*mut c_void);
type StringGetter = unsafe extern "C" fn(*const c_void) -> *const c_char;
type IntegerGetter = unsafe extern "C" fn(*const c_void) -> c_int;

struct Api {
    _library: Library,
    database: *mut c_void,
    database_destroy: DatabaseDestroy,
    device_from_path: DeviceFromPath,
    device_destroy: DeviceDestroy,
    model_name: StringGetter,
    name: StringGetter,
    width_mm: IntegerGetter,
    height_mm: IntegerGetter,
    buttons: IntegerGetter,
    keys: IntegerGetter,
    rings: IntegerGetter,
    strips: IntegerGetter,
    dials: IntegerGetter,
    has_stylus: IntegerGetter,
    has_touch: IntegerGetter,
    reversible: IntegerGetter,
}

impl Api {
    fn load() -> Option<Self> {
        // Fedora 45 ships libwacom ABI 9. Use the SONAME to avoid binding to
        // an incompatible ABI. Absence of the runtime package is non-fatal.
        let library = unsafe { Library::new("libwacom.so.9") }.ok()?;
        unsafe {
            let database_new = *library
                .get::<DatabaseNew>(b"libwacom_database_new\0")
                .ok()?;
            let database_destroy = *library
                .get::<DatabaseDestroy>(b"libwacom_database_destroy\0")
                .ok()?;
            let device_from_path = *library
                .get::<DeviceFromPath>(b"libwacom_new_from_path\0")
                .ok()?;
            let device_destroy = *library.get::<DeviceDestroy>(b"libwacom_destroy\0").ok()?;
            let model_name = *library
                .get::<StringGetter>(b"libwacom_get_model_name\0")
                .ok()?;
            let name = *library.get::<StringGetter>(b"libwacom_get_name\0").ok()?;
            let width_mm = *library
                .get::<IntegerGetter>(b"libwacom_get_width_mm\0")
                .ok()?;
            let height_mm = *library
                .get::<IntegerGetter>(b"libwacom_get_height_mm\0")
                .ok()?;
            let buttons = *library
                .get::<IntegerGetter>(b"libwacom_get_num_buttons\0")
                .ok()?;
            let keys = *library
                .get::<IntegerGetter>(b"libwacom_get_num_keys\0")
                .ok()?;
            let rings = *library
                .get::<IntegerGetter>(b"libwacom_get_num_rings\0")
                .ok()?;
            let strips = *library
                .get::<IntegerGetter>(b"libwacom_get_num_strips\0")
                .ok()?;
            let dials = *library
                .get::<IntegerGetter>(b"libwacom_get_num_dials\0")
                .ok()?;
            let has_stylus = *library
                .get::<IntegerGetter>(b"libwacom_has_stylus\0")
                .ok()?;
            let has_touch = *library.get::<IntegerGetter>(b"libwacom_has_touch\0").ok()?;
            let reversible = *library
                .get::<IntegerGetter>(b"libwacom_is_reversible\0")
                .ok()?;

            let database = database_new();
            if database.is_null() {
                return None;
            }

            Some(Self {
                _library: library,
                database,
                database_destroy,
                device_from_path,
                device_destroy,
                model_name,
                name,
                width_mm,
                height_mm,
                buttons,
                keys,
                rings,
                strips,
                dials,
                has_stylus,
                has_touch,
                reversible,
            })
        }
    }

    fn metadata(&self, path: &Path) -> Option<TabletModelMetadata> {
        let path = CString::new(path.as_os_str().as_bytes()).ok()?;
        // WFALLBACK_NONE: never turn an unknown device into a guessed model.
        let device = unsafe {
            (self.device_from_path)(self.database, path.as_ptr(), 0, std::ptr::null_mut())
        };
        if device.is_null() {
            return None;
        }
        let _device = DeviceGuard {
            pointer: device,
            destroy: self.device_destroy,
        };

        let model_name = unsafe { copy_string((self.model_name)(device)) }
            .or_else(|| unsafe { copy_string((self.name)(device)) });

        Some(TabletModelMetadata {
            model_name,
            width_mm: positive(unsafe { (self.width_mm)(device) }),
            height_mm: positive(unsafe { (self.height_mm)(device) }),
            button_count: non_negative(unsafe { (self.buttons)(device) }),
            key_count: non_negative(unsafe { (self.keys)(device) }),
            ring_count: non_negative(unsafe { (self.rings)(device) }),
            strip_count: non_negative(unsafe { (self.strips)(device) }),
            dial_count: non_negative(unsafe { (self.dials)(device) }),
            has_stylus: Some(unsafe { (self.has_stylus)(device) } != 0),
            has_touch: Some(unsafe { (self.has_touch)(device) } != 0),
            reversible: Some(unsafe { (self.reversible)(device) } != 0),
        })
    }
}

impl Drop for Api {
    fn drop(&mut self) {
        if !self.database.is_null() {
            unsafe { (self.database_destroy)(self.database) };
            self.database = std::ptr::null_mut();
        }
    }
}

struct DeviceGuard {
    pointer: *mut c_void,
    destroy: DeviceDestroy,
}

impl Drop for DeviceGuard {
    fn drop(&mut self) {
        if !self.pointer.is_null() {
            unsafe { (self.destroy)(self.pointer) };
            self.pointer = std::ptr::null_mut();
        }
    }
}

/// Looks up a device using its actual event node; all failures are non-fatal.
pub(crate) fn metadata_for_path(path: &Path) -> Option<TabletModelMetadata> {
    Api::load()?.metadata(path)
}

unsafe fn copy_string(value: *const c_char) -> Option<String> {
    if value.is_null() {
        return None;
    }
    unsafe { CStr::from_ptr(value) }
        .to_str()
        .ok()
        .map(str::to_owned)
}

fn positive(value: c_int) -> Option<u32> {
    u32::try_from(value).ok().filter(|value| *value > 0)
}

fn non_negative(value: c_int) -> Option<u32> {
    u32::try_from(value).ok()
}
