// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded versioned codec for persistent primary and clone membership.

use super::{DisplayPersistentCloneGroup, DisplayPersistentLayout, DisplayPhysicalUnitKey};

const VERSION: u8 = 1;
pub(super) const KEY: &[u8] = b"layout";
pub(super) const MAX_BYTES: u64 = 8192;
const MAX_GROUPS: usize = 32;
const MAX_MEMBERS: usize = 4;
const MAX_KEY_BYTES: usize = 128;

pub(super) fn encode(layout: &DisplayPersistentLayout) -> Option<Vec<u8>> {
    if !layout.validate() || layout.clone_groups.len() > MAX_GROUPS {
        return None;
    }
    let mut out = vec![VERSION, u8::from(layout.primary.is_some())];
    if let Some(primary) = &layout.primary {
        put_key(&mut out, primary)?;
    }
    out.push(layout.clone_groups.len() as u8);
    for group in &layout.clone_groups {
        if group.members().len() > MAX_MEMBERS {
            return None;
        }
        out.push(group.members().len() as u8);
        for member in group.members() {
            put_key(&mut out, member)?;
        }
    }
    (out.len() as u64 <= MAX_BYTES).then_some(out)
}

fn put_key(out: &mut Vec<u8>, key: &DisplayPhysicalUnitKey) -> Option<()> {
    let bytes = key.as_str().as_bytes();
    if bytes.len() > MAX_KEY_BYTES {
        return None;
    }
    out.push(bytes.len() as u8);
    out.extend_from_slice(bytes);
    Some(())
}

pub(super) fn decode(bytes: &[u8]) -> Option<DisplayPersistentLayout> {
    let mut cursor = 0;
    if take(bytes, &mut cursor, 1)?[0] != VERSION {
        return None;
    }
    let primary = match take(bytes, &mut cursor, 1)?[0] {
        0 => None,
        1 => Some(read_key(bytes, &mut cursor)?),
        _ => return None,
    };
    let count = take(bytes, &mut cursor, 1)?[0] as usize;
    if count > MAX_GROUPS {
        return None;
    }
    let mut clone_groups = Vec::with_capacity(count);
    for _ in 0..count {
        let members_count = take(bytes, &mut cursor, 1)?[0] as usize;
        if !(2..=MAX_MEMBERS).contains(&members_count) {
            return None;
        }
        let mut members = Vec::with_capacity(members_count);
        for _ in 0..members_count {
            members.push(read_key(bytes, &mut cursor)?);
        }
        clone_groups.push(DisplayPersistentCloneGroup::new(members)?);
    }
    if cursor != bytes.len() {
        return None;
    }
    let layout = DisplayPersistentLayout {
        primary,
        clone_groups,
    };
    layout.validate().then_some(layout)
}

fn read_key(bytes: &[u8], cursor: &mut usize) -> Option<DisplayPhysicalUnitKey> {
    let len = take(bytes, cursor, 1)?[0] as usize;
    if len == 0 || len > MAX_KEY_BYTES {
        return None;
    }
    let value = std::str::from_utf8(take(bytes, cursor, len)?)
        .ok()?
        .to_owned();
    DisplayPhysicalUnitKey::from_storage(value)
}

fn take<'a>(bytes: &'a [u8], cursor: &mut usize, len: usize) -> Option<&'a [u8]> {
    let end = cursor.checked_add(len)?;
    let value = bytes.get(*cursor..end)?;
    *cursor = end;
    Some(value)
}
