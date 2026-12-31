// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Owns the current immutable scene and its publication generation.

use super::{SceneBuilder, SceneError, SceneSnapshot};

#[derive(Debug, Default)]
pub struct SceneManager {
    generation: u64,
    current: Option<SceneSnapshot>,
}

impl SceneManager {
    pub const fn new() -> Self {
        Self {
            generation: 0,
            current: None,
        }
    }

    pub fn publish(&mut self, builder: SceneBuilder) -> Result<SceneSnapshot, SceneError> {
        let generation = self
            .generation
            .checked_add(1)
            .ok_or(SceneError::GenerationExhausted)?;
        let snapshot = builder.finish(generation);
        self.generation = generation;
        self.current = Some(snapshot.clone());
        Ok(snapshot)
    }

    pub fn snapshot(&self) -> Option<&SceneSnapshot> {
        self.current.as_ref()
    }
}
