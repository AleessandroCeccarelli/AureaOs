// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! First-party, renderer-independent UI primitives for AureaOS.
//!
//! This crate owns control semantics, layout geometry and keyboard/pointer
//! interaction contracts. Rendering backends consume immutable widget trees;
//! they do not define control behavior or accessibility meaning.

// Keep the canonical crate name available to unit-test modules included from
// src/ as well as to downstream crates.
extern crate self as aurea_human_interfaces;

pub mod application_icons;
pub mod application_menu;
pub mod application_menu_interaction;
pub mod application_menu_layout;
pub mod application_menu_theme;
pub mod controls;
pub mod geometry;
pub mod icon_bundle_loader;
pub mod layout;
pub mod localization;
pub mod menus;
pub mod settings;
pub mod symbols;
pub mod theme;

pub use application_icons::{
    ApplicationIconRegistrationError, ApplicationIconRegistry, ApplicationIconVariants,
};
pub use application_menu::{
    ApplicationMenuBarPresentation, ApplicationMenuGroupPresentation,
    ApplicationMenuItemPresentation, ApplicationMenuPresentation,
};
pub use application_menu_interaction::{
    ApplicationMenuBarState, ApplicationMenuCategoryVisualState, ApplicationMenuKey,
};
pub use application_menu_layout::{
    ApplicationDropdownLayout, ApplicationDropdownLayoutConfig, ApplicationDropdownRowLayout,
    ApplicationDropdownRowPresentation, ApplicationMenuBarLayout, ApplicationMenuBarMetrics,
};
pub use application_menu_theme::{ApplicationMenuRowTheme, ApplicationMenuTheme};
pub use controls::{ControlId, ControlRole, ControlState, FocusOrder, Widget};
pub use geometry::{Insets, Point, Rect, Size};
pub use icon_bundle_loader::{
    DEFAULT_APPLICATION_ICON_BUNDLE_ROOT, IconBundleLoadError, load_application_icon_bundles,
    load_system_application_icon_bundles,
};
pub use layout::{PersonalizationLayout, Viewport};
pub use menus::{
    MenuCategoryPresentation, MenuCommandPresentation, MenuItemVisualState, MenuMetrics,
};
pub use symbols::{SymbolName, SymbolSource, SymbolVariant};
pub use theme::{
    ElevationRole, MaterialRole, MaterialStyle, MotionStyle, RadiusRole, RgbaColor, ShadowStyle,
    resolve_color, resolve_color_token, resolve_material, resolve_motion, resolve_radius,
    resolve_shadow,
};
