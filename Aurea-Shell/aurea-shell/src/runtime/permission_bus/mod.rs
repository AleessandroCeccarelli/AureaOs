// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2027 Alessandro Ceccarelli

//! Dedicated PermissionBroker1 application transport domain.

mod interface;
mod manager;

pub(crate) use manager::PermissionBusManager;
