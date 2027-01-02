// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — ClamD client test support

use super::ScanPeerIdentity;

pub(crate) const fn for_test(pid: i32, uid: u32, gid: u32) -> ScanPeerIdentity {
    ScanPeerIdentity::for_test(pid, uid, gid)
}
