// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::support::output;
use aurea_wayland::{MAX_WAYLAND_OUTPUTS, OutputDescriptionError, WaylandOutputId};
use aurea_wayland::{OutputRegistry, OutputRegistryError};

#[test]
fn first_publication_adds_everything() {
    let mut registry = OutputRegistry::default();
    let changes = registry
        .apply(vec![output(1, "eDP-1"), output(2, "HDMI-A-1")])
        .unwrap();
    assert_eq!(changes.added, vec![WaylandOutputId(1), WaylandOutputId(2)]);
    assert!(changes.updated.is_empty() && changes.removed.is_empty());
    assert_eq!(registry.len(), 2);
}

#[test]
fn republishing_the_same_list_changes_nothing() {
    let mut registry = OutputRegistry::default();
    registry.apply(vec![output(1, "eDP-1")]).unwrap();
    assert!(registry.apply(vec![output(1, "eDP-1")]).unwrap().is_empty());
}

#[test]
fn a_different_scale_is_an_update() {
    let mut registry = OutputRegistry::default();
    registry.apply(vec![output(1, "eDP-1")]).unwrap();
    let mut scaled = output(1, "eDP-1");
    scaled.scale_120 = 180;
    let changes = registry.apply(vec![scaled.clone()]).unwrap();
    assert_eq!(changes.updated, vec![WaylandOutputId(1)]);
    assert_eq!(registry.get(WaylandOutputId(1)), Some(&scaled));
}

#[test]
fn a_missing_output_is_removed() {
    let mut registry = OutputRegistry::default();
    registry
        .apply(vec![output(1, "eDP-1"), output(2, "HDMI-A-1")])
        .unwrap();
    let changes = registry.apply(vec![output(1, "eDP-1")]).unwrap();
    assert_eq!(changes.removed, vec![WaylandOutputId(2)]);
    assert!(registry.get(WaylandOutputId(2)).is_none());
}

#[test]
fn duplicates_are_refused_and_change_nothing() {
    let mut registry = OutputRegistry::default();
    registry.apply(vec![output(1, "eDP-1")]).unwrap();
    assert_eq!(
        registry.apply(vec![output(2, "A"), output(2, "B")]),
        Err(OutputRegistryError::DuplicateId)
    );
    assert_eq!(
        registry.apply(vec![output(2, "A"), output(3, "A")]),
        Err(OutputRegistryError::DuplicateName)
    );
    assert_eq!(registry.len(), 1);
    assert!(registry.get(WaylandOutputId(1)).is_some());
}

#[test]
fn an_invalid_entry_refuses_the_whole_list() {
    let mut registry = OutputRegistry::default();
    let mut bad = output(2, "HDMI-A-1");
    bad.scale_120 = 0;
    assert_eq!(
        registry.apply(vec![output(1, "eDP-1"), bad]),
        Err(OutputRegistryError::Invalid(
            OutputDescriptionError::ScaleOutOfRange
        ))
    );
    assert_eq!(registry.len(), 0);
}

#[test]
fn the_number_of_outputs_is_bounded() {
    let mut registry = OutputRegistry::default();
    let many = (0..=MAX_WAYLAND_OUTPUTS as u64)
        .map(|n| output(n, &format!("OUT-{n}")))
        .collect();
    assert_eq!(
        registry.apply(many),
        Err(OutputRegistryError::TooManyOutputs)
    );
}
