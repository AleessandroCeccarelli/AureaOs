// SPDX-License-Identifier: GPL-3.0-or-later
//! AureaOS Power Manager service entry point.

fn main() {
    if let Err(error) = aurea_power_manager::transport::dbus::run() {
        eprintln!("aurea-power-manager: {error}");
        std::process::exit(1);
    }
}
