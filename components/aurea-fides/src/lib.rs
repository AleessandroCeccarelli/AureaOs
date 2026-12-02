// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Fides
// Copyright (C) 2026 Alessandro Ceccarelli

//! UI-independent application state for the AureaOS Fides file manager.
//!
//! This crate deliberately does not enumerate directories, inspect MIME types,
//! index files, or perform filesystem mutations. Those responsibilities belong
//! to the file-intelligence and filesystem-operation layers. Fides owns the
//! user's navigation intent and presentation state.

use std::{
    collections::VecDeque,
    error::Error,
    fmt,
    path::{Path, PathBuf},
};

/// Maximum number of locations retained by default in each history direction.
pub const DEFAULT_HISTORY_LIMIT: usize = 64;

/// An invalid location supplied to the Fides navigation model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavigationError {
    /// Fides local locations must be absolute paths.
    RelativeLocation(PathBuf),
}

impl fmt::Display for NavigationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RelativeLocation(path) => write!(
                formatter,
                "Fides location must be an absolute path: {}",
                path.display()
            ),
        }
    }
}

impl Error for NavigationError {}

/// Navigation history for one Fides window.
///
/// Paths are treated as opaque absolute locations. The model does not resolve
/// symlinks, canonicalize paths, check whether locations exist, or access the
/// filesystem. The owning filesystem/provider layer is responsible for those
/// operations and for reporting access errors to the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FidesNavigation {
    current: PathBuf,
    back: VecDeque<PathBuf>,
    forward: VecDeque<PathBuf>,
    history_limit: usize,
}

impl FidesNavigation {
    /// Creates a navigation model with the default history limit.
    pub fn new(initial_location: impl Into<PathBuf>) -> Result<Self, NavigationError> {
        Self::with_history_limit(initial_location, DEFAULT_HISTORY_LIMIT)
    }

    /// Creates a navigation model with an explicit per-direction history limit.
    ///
    /// A zero limit disables history while preserving normal navigation.
    pub fn with_history_limit(
        initial_location: impl Into<PathBuf>,
        history_limit: usize,
    ) -> Result<Self, NavigationError> {
        let initial_location = initial_location.into();
        Self::validate_absolute(&initial_location)?;

        Ok(Self {
            current: initial_location,
            back: VecDeque::new(),
            forward: VecDeque::new(),
            history_limit,
        })
    }

    /// Returns the current location.
    pub fn current(&self) -> &Path {
        &self.current
    }

    /// Returns whether a previous location is available.
    pub fn can_go_back(&self) -> bool {
        !self.back.is_empty()
    }

    /// Returns whether a forward location is available.
    pub fn can_go_forward(&self) -> bool {
        !self.forward.is_empty()
    }

    /// Returns the configured maximum history length in each direction.
    pub fn history_limit(&self) -> usize {
        self.history_limit
    }

    /// Navigates to an absolute location.
    ///
    /// Re-selecting the current location is a no-op and does not alter history.
    /// A new navigation clears the forward history.
    pub fn navigate_to(
        &mut self,
        location: impl Into<PathBuf>,
    ) -> Result<bool, NavigationError> {
        let location = location.into();
        Self::validate_absolute(&location)?;

        if location == self.current {
            return Ok(false);
        }

        self.push_back(std::mem::replace(&mut self.current, location));
        self.forward.clear();
        Ok(true)
    }

    /// Navigates to the parent location, if one exists.
    ///
    /// The filesystem root has no parent and remains unchanged.
    pub fn go_up(&mut self) -> bool {
        let Some(parent) = self.current.parent().map(Path::to_path_buf) else {
            return false;
        };

        if parent == self.current {
            return false;
        }

        self.push_back(std::mem::replace(&mut self.current, parent));
        self.forward.clear();
        true
    }

    /// Returns to the previous location.
    pub fn go_back(&mut self) -> Option<&Path> {
        let previous = self.back.pop_back()?;
        self.push_forward(std::mem::replace(&mut self.current, previous));
        Some(&self.current)
    }

    /// Moves forward to the next location.
    pub fn go_forward(&mut self) -> Option<&Path> {
        let next = self.forward.pop_back()?;
        self.push_back(std::mem::replace(&mut self.current, next));
        Some(&self.current)
    }

    /// Changes the history limit and immediately trims older entries.
    pub fn set_history_limit(&mut self, history_limit: usize) {
        self.history_limit = history_limit;
        self.trim_history();
    }

    fn validate_absolute(location: &Path) -> Result<(), NavigationError> {
        if location.is_absolute() {
            Ok(())
        } else {
            Err(NavigationError::RelativeLocation(location.to_path_buf()))
        }
    }

    fn push_back(&mut self, location: PathBuf) {
        Self::push_bounded(&mut self.back, location, self.history_limit);
    }

    fn push_forward(&mut self, location: PathBuf) {
        Self::push_bounded(&mut self.forward, location, self.history_limit);
    }

    fn push_bounded(history: &mut VecDeque<PathBuf>, location: PathBuf, limit: usize) {
        if limit == 0 {
            return;
        }

        while history.len() >= limit {
            history.pop_front();
        }
        history.push_back(location);
    }

    fn trim_history(&mut self) {
        while self.back.len() > self.history_limit {
            self.back.pop_front();
        }
        while self.forward.len() > self.history_limit {
            self.forward.pop_front();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{FidesNavigation, NavigationError};
    use std::path::{Path, PathBuf};

    #[test]
    fn rejects_relative_initial_locations_and_navigation_targets() {
        assert!(matches!(
            FidesNavigation::new("Documents"),
            Err(NavigationError::RelativeLocation(_))
        ));

        let mut navigation = FidesNavigation::new("/home/user").unwrap();
        assert!(matches!(
            navigation.navigate_to("Documents"),
            Err(NavigationError::RelativeLocation(_))
        ));
        assert_eq!(navigation.current(), Path::new("/home/user"));
    }

    #[test]
    fn navigates_back_and_forward_without_filesystem_access() {
        let mut navigation = FidesNavigation::new("/home/user").unwrap();

        assert!(navigation.navigate_to("/home/user/Documents").unwrap());
        assert!(navigation.navigate_to("/home/user/Pictures").unwrap());
        assert_eq!(navigation.current(), Path::new("/home/user/Pictures"));

        assert_eq!(
            navigation.go_back(),
            Some(Path::new("/home/user/Documents"))
        );
        assert_eq!(
            navigation.go_back(),
            Some(Path::new("/home/user"))
        );
        assert_eq!(navigation.go_forward(), Some(Path::new("/home/user/Documents")));
        assert_eq!(
            navigation.current(),
            Path::new("/home/user/Documents")
        );
    }

    #[test]
    fn new_navigation_clears_forward_history() {
        let mut navigation = FidesNavigation::new("/home/user").unwrap();
        navigation.navigate_to("/home/user/Documents").unwrap();
        navigation.navigate_to("/home/user/Pictures").unwrap();
        navigation.go_back();

        navigation.navigate_to("/home/user/Videos").unwrap();

        assert!(!navigation.can_go_forward());
        assert_eq!(navigation.current(), Path::new("/home/user/Videos"));
    }

    #[test]
    fn history_is_bounded_and_keeps_the_most_recent_locations() {
        let mut navigation =
            FidesNavigation::with_history_limit("/home/user", 2).unwrap();

        navigation.navigate_to("/one").unwrap();
        navigation.navigate_to("/two").unwrap();
        navigation.navigate_to("/three").unwrap();

        assert_eq!(navigation.go_back(), Some(Path::new("/two")));
        assert_eq!(navigation.go_back(), Some(Path::new("/one")));
        assert_eq!(navigation.go_back(), None);
    }

    #[test]
    fn zero_history_limit_disables_back_and_forward_navigation() {
        let mut navigation =
            FidesNavigation::with_history_limit("/home/user", 0).unwrap();

        navigation.navigate_to("/home/user/Documents").unwrap();

        assert!(!navigation.can_go_back());
        assert_eq!(navigation.go_back(), None);
    }

    #[test]
    fn navigating_to_the_current_location_does_not_change_history() {
        let mut navigation = FidesNavigation::new("/home/user").unwrap();

        assert!(!navigation.navigate_to("/home/user").unwrap());
        assert!(!navigation.can_go_back());
    }

    #[test]
    fn go_up_stops_at_the_filesystem_root() {
        let mut navigation = FidesNavigation::new("/home/user/Documents").unwrap();

        assert!(navigation.go_up());
        assert_eq!(navigation.current(), Path::new("/home/user"));
        assert!(navigation.go_up());
        assert_eq!(navigation.current(), Path::new("/home"));
        assert!(navigation.go_up());
        assert_eq!(navigation.current(), Path::new("/"));
        assert!(!navigation.go_up());
    }

    #[test]
    fn lowering_history_limit_trims_oldest_locations() {
        let mut navigation = FidesNavigation::new("/home/user").unwrap();
        navigation.navigate_to("/one").unwrap();
        navigation.navigate_to("/two").unwrap();
        navigation.navigate_to("/three").unwrap();

        navigation.set_history_limit(1);

        assert_eq!(navigation.go_back(), Some(Path::new("/two")));
        assert_eq!(navigation.go_back(), None);
    }

    #[test]
    fn current_location_is_owned_by_each_navigation_instance() {
        let first = FidesNavigation::new("/home/user").unwrap();
        let second = FidesNavigation::new("/media/usb").unwrap();

        assert_eq!(first.current(), Path::new("/home/user"));
        assert_eq!(second.current(), Path::new("/media/usb"));
        assert_ne!(first, second);
    }

    #[test]
    fn paths_are_stored_without_implicit_canonicalization() {
        let location = PathBuf::from("/home/user/../shared");
        let navigation = FidesNavigation::new(location.clone()).unwrap();

        assert_eq!(navigation.current(), location);
    }
}
