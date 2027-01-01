// SPDX-License-Identifier: GPL-3.0-or-later
// AureaOS — Aurea Shell

use crate::runtime::font_catalog::memfd::{
    PreparedFontCache, PreparedFontKey, create_sealed_font_memfd,
};

fn key(generation: u64, face_id: u64) -> PreparedFontKey {
    PreparedFontKey { generation, face_id }
}

#[test]
fn cache_returns_cloned_descriptor_and_face_metadata() {
    let mut cache = PreparedFontCache::new();
    let payload = b"immutable font bytes";
    let descriptor = create_sealed_font_memfd(payload).unwrap();
    cache.insert(key(7, 11), descriptor, 3).unwrap();

    let (fd, metadata) = cache.get(key(7, 11)).unwrap().unwrap();
    assert_eq!(metadata.byte_length, payload.len() as u64);
    assert_eq!(metadata.face_index, 3);
    let mut file = std::fs::File::from(fd);
    let mut bytes = Vec::new();
    use std::io::Read;
    file.read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes, payload);
    assert_eq!(cache.len(), 1);
    assert_eq!(cache.retained_bytes(), payload.len() as u64);
}

#[test]
fn generation_invalidation_releases_stale_cached_descriptors() {
    let mut cache = PreparedFontCache::new();
    cache
        .insert(key(4, 1), create_sealed_font_memfd(b"old").unwrap(), 0)
        .unwrap();
    cache
        .insert(key(5, 2), create_sealed_font_memfd(b"newer").unwrap(), 1)
        .unwrap();

    cache.retain_generation(5);

    assert!(cache.get(key(4, 1)).unwrap().is_none());
    assert!(cache.get(key(5, 2)).unwrap().is_some());
    assert_eq!(cache.len(), 1);
    assert_eq!(cache.retained_bytes(), 5);
}

#[test]
fn replacing_same_key_does_not_double_count_retained_bytes() {
    let mut cache = PreparedFontCache::new();
    cache
        .insert(key(2, 8), create_sealed_font_memfd(b"first").unwrap(), 0)
        .unwrap();
    cache
        .insert(key(2, 8), create_sealed_font_memfd(b"second payload").unwrap(), 2)
        .unwrap();

    assert_eq!(cache.len(), 1);
    assert_eq!(cache.retained_bytes(), 14);
    let (_, metadata) = cache.get(key(2, 8)).unwrap().unwrap();
    assert_eq!(metadata.face_index, 2);
    assert_eq!(metadata.byte_length, 14);
}

#[test]
fn entry_limit_evicts_the_least_recently_used_descriptor() {
    let mut cache = PreparedFontCache::new();
    for face_id in 0..64 {
        cache
            .insert(
                key(9, face_id),
                create_sealed_font_memfd(b"x").unwrap(),
                face_id as u32,
            )
            .unwrap();
    }
    // Refresh face zero so face one becomes the least recently used entry.
    assert!(cache.get(key(9, 0)).unwrap().is_some());
    cache
        .insert(key(9, 64), create_sealed_font_memfd(b"y").unwrap(), 64)
        .unwrap();

    assert_eq!(cache.len(), 64);
    assert!(cache.get(key(9, 1)).unwrap().is_none());
    assert!(cache.get(key(9, 0)).unwrap().is_some());
    assert!(cache.get(key(9, 64)).unwrap().is_some());
}
