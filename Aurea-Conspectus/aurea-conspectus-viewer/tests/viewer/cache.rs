// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_core::{RasterPage, Rotation};
use aurea_conspectus_viewer::{CacheKey, PageCache};

fn raster(side: u32) -> RasterPage {
    RasterPage::new(side, side, vec![255; (side * side * 4) as usize]).unwrap()
}

fn key(page: usize, scale: f32) -> CacheKey {
    CacheKey::new(page, scale, Rotation::None)
}

#[test]
fn a_stored_picture_comes_back() {
    let mut cache = PageCache::new(1 << 20);
    cache.insert(key(0, 1.0), raster(10));
    assert!(cache.contains(key(0, 1.0)));
    assert_eq!(cache.get(key(0, 1.0)).unwrap().width(), 10);
    assert!(cache.get(key(0, 1.5)).is_none());
    assert!(cache.get(CacheKey::new(0, 1.0, Rotation::Half)).is_none());
}

#[test]
fn the_least_recently_used_picture_goes_first() {
    // Each 10x10 picture is 400 bytes; room for two.
    let mut cache = PageCache::new(900);
    cache.insert(key(0, 1.0), raster(10));
    cache.insert(key(1, 1.0), raster(10));
    cache.get(key(0, 1.0));
    cache.insert(key(2, 1.0), raster(10));
    assert!(cache.contains(key(0, 1.0)));
    assert!(!cache.contains(key(1, 1.0)));
    assert!(cache.contains(key(2, 1.0)));
    assert_eq!(cache.bytes(), 800);
}

#[test]
fn a_picture_larger_than_the_budget_is_kept_alone() {
    let mut cache = PageCache::new(100);
    cache.insert(key(0, 1.0), raster(10));
    cache.insert(key(1, 1.0), raster(20));
    assert_eq!(cache.len(), 1);
    assert!(cache.contains(key(1, 1.0)));
}

#[test]
fn replacing_a_picture_does_not_count_it_twice() {
    let mut cache = PageCache::new(1 << 20);
    cache.insert(key(0, 1.0), raster(10));
    cache.insert(key(0, 1.0), raster(10));
    assert_eq!((cache.len(), cache.bytes()), (1, 400));
    cache.clear();
    assert!(cache.is_empty());
    assert_eq!(cache.bytes(), 0);
}

#[test]
fn the_nearest_scale_stands_in_for_a_missing_one() {
    let mut cache = PageCache::new(1 << 20);
    cache.insert(key(0, 1.0), raster(10));
    cache.insert(key(0, 2.0), raster(20));
    assert_eq!(cache.nearest(0, Rotation::None, 1.8).unwrap().width(), 20);
    assert_eq!(cache.nearest(0, Rotation::None, 1.2).unwrap().width(), 10);
    assert!(cache.nearest(1, Rotation::None, 1.0).is_none());
    assert!(cache.nearest(0, Rotation::Quarter, 1.0).is_none());
}

#[test]
fn looking_does_not_count_as_using_but_marking_does() {
    let mut cache = PageCache::new(900);
    cache.insert(key(0, 1.0), raster(10));
    cache.insert(key(1, 1.0), raster(10));
    assert_eq!(
        cache.nearest_ref(0, Rotation::None, 1.0).unwrap().width(),
        10
    );
    assert!(cache.nearest_ref(5, Rotation::None, 1.0).is_none());
    // Only looking at page 0: it is still the oldest and goes first.
    cache.insert(key(2, 1.0), raster(10));
    assert!(!cache.contains(key(0, 1.0)));
    // Marking page 1 protects it from the next drop.
    cache.mark_used(1);
    cache.insert(key(3, 1.0), raster(10));
    assert!(cache.contains(key(1, 1.0)));
    assert!(!cache.contains(key(2, 1.0)));
}
