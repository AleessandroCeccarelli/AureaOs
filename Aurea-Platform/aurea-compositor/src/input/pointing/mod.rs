// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Coordinated pointing-device services.

mod absolute_pointer_outputs;
mod applied_settings;
mod desktop_pointer_behavior_store;
mod device_settings;
mod manager;
#[cfg(feature = "drm")]
mod mouse;
#[cfg(feature = "drm")]
mod libwacom;
mod pen_settings_store;
mod pointer_button_store;
mod pointer_store;
#[cfg(feature = "drm")]
mod tablet;
mod tablet_calibration;
mod tablet_outputs;
mod tablet_store;
mod tablet_tools;
mod touch_contact_tracker;
#[cfg(feature = "drm")]
mod touchpad;
#[cfg(feature = "drm")]
mod touchpad_settings;
mod touchpad_store;
mod touchscreen;
mod touchscreen_calibration;
mod touchscreen_calibration_session;
mod touchscreen_calibration_store;
mod touchscreen_output_store;
mod touchscreen_slots;
pub mod touchscreen_transform;
mod window_management_store;

pub use absolute_pointer_outputs::AbsolutePointerOutputMap;
pub use applied_settings::AppliedTouchpadSettings;
pub use desktop_pointer_behavior_store::DesktopPointerBehaviorStore;
pub use device_settings::PointingDeviceSettings;
#[cfg(feature = "drm")]
pub(crate) use aurea_input_linux::{describe, id_for};
pub use manager::PointerManager;
pub use pen_settings_store::PenSettingsStore;
pub use pointer_button_store::PointerButtonMappingStore;
pub use pointer_store::PointerProfileStore;
pub use aurea_input::PointingDeviceService;

#[cfg(feature = "drm")]
pub(crate) fn tablet_model_metadata(path: &std::path::Path) -> Option<aurea_desktop_api::input::TabletModelMetadata> {
    libwacom::metadata_for_path(path)
}
pub use tablet_outputs::{TabletOutputMap, TabletOutputTarget};
pub use tablet_store::TabletProfileStore;
pub use tablet_tools::{RemovedTabletTool, TabletToolRegistry};
pub use touch_contact_tracker::{TouchContactEnd, TouchContactTracker, TouchContactUpdate};
pub use touchscreen::TouchscreenOutputMap;
pub use touchscreen_calibration::{
    TouchscreenCalibration, TouchscreenCalibrationError, TouchscreenCalibrationMap,
};
pub use touchscreen_calibration_store::TouchscreenCalibrationStore;
pub use touchscreen_calibration_session::{
    TOUCHSCREEN_CALIBRATION_TARGETS, TouchscreenCalibrationSessionError,
    TouchscreenCalibrationSessions,
};
pub use touchscreen_output_store::TouchscreenOutputStore;
pub use touchscreen_slots::TouchscreenSlotMap;
pub use window_management_store::WindowManagementPreferencesStore;

/// Applies AureaOS defaults to a newly connected touchpad.
#[cfg(feature = "drm")]
pub(crate) fn configure_touchpad(
    device: &mut smithay::reexports::input::Device,
    settings: aurea_desktop_api::input::TouchpadSettings,
) -> Option<aurea_desktop_api::input::TouchpadApplyReport> {
    if !touchpad::supports(device) {
        return None;
    }

    touchpad_settings::apply(device, settings)
}

pub use tablet_calibration::{
    TabletAspectMode, TabletCalibration, TabletCalibrationError, TabletCalibrationMap,
    TabletRotation,
};
