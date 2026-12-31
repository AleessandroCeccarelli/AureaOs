// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Scene publication failures.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneError {
    TooManyNodes,
    DuplicateSurface,
    InvalidGeometry,
    GenerationExhausted,
}
