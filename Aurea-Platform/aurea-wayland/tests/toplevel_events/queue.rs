// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_wayland::BoundedSharedQueue;

#[test]
fn events_come_out_in_the_order_they_went_in() {
    let queue = BoundedSharedQueue::with_capacity(8);
    for n in 1..=3 {
        queue.push(n);
    }
    assert_eq!(queue.drain(), vec![1, 2, 3]);
    assert!(queue.is_empty());
}

#[test]
fn a_full_queue_drops_the_oldest() {
    let queue = BoundedSharedQueue::with_capacity(3);
    for n in 1..=5 {
        queue.push(n);
    }
    assert_eq!(queue.len(), 3);
    assert_eq!(queue.drain(), vec![3, 4, 5]);
}

#[test]
fn clones_share_one_queue() {
    let queue = BoundedSharedQueue::with_capacity(4);
    let handle = queue.clone();
    handle.push(7);
    assert_eq!(queue.drain(), vec![7]);
    assert!(handle.is_empty());
}

#[test]
fn a_zero_capacity_still_holds_one_event() {
    let queue = BoundedSharedQueue::with_capacity(0);
    queue.push(1);
    queue.push(2);
    assert_eq!(queue.drain(), vec![2]);
}
