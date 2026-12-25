// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Small generic event-loop helpers that do not own device inventory.

use std::hash::Hash;

pub(in crate::server) fn take_notifier_token<K: Eq + Hash, V>(
    map: &mut std::collections::HashMap<K, V>,
    key: &K,
) -> Option<V> {
    map.remove(key)
}

pub(in crate::server) fn retry_pending_changes<N, E, F>(
    pending: Vec<N>,
    managed: &std::collections::HashSet<N>,
    mut refresh: F,
) -> (Vec<N>, Vec<(N, E)>)
where
    N: Copy + Eq + Hash,
    F: FnMut(N) -> Result<(), E>,
{
    let mut retained = Vec::new();
    let mut failures = Vec::new();

    for node in pending {
        if !managed.contains(&node) {
            retained.push(node);
            continue;
        }

        match refresh(node) {
            Ok(()) => {}
            Err(error) => {
                retained.push(node);
                failures.push((node, error));
            }
        }
    }

    (retained, failures)
}
