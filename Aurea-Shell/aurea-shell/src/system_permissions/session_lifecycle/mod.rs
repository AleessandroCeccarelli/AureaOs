// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Shell
// Copyright (C) 2027 Alessandro Ceccarelli

//! Authoritative logind session lifecycle observation.

mod listener;

pub(super) use listener::SessionRemovedListener;
