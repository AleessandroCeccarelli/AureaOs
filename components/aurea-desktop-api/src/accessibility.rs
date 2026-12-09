// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Public, system-wide accessibility preferences and capability contracts.
//!
//! This module defines technology-independent state shared by the Shell,
//! Human Interfaces and native applications. It does not implement a screen
//! reader, speech engine, accessibility tree or hardware adapter. Those
//! services integrate through established Linux accessibility interfaces.

use std::sync::{
    Arc, Mutex,
    mpsc::{self, Receiver, Sender},
};

/// Preferred interaction mode for system accessibility feedback.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AssistiveMode {
    /// Use the ordinary desktop experience with accessibility enhancements.
    #[default]
    Standard,
    /// Prefer screen-reader announcements and semantic navigation.
    ScreenReader,
    /// Prefer speech input and alternative input affordances.
    VoiceControl,
}

/// User preference for spoken feedback.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SpokenFeedback {
    #[default]
    Off,
    On,
}

/// User preference for captions and subtitles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CaptionPreference {
    #[default]
    System,
    AlwaysOn,
    AlwaysOff,
}

/// Pointer size preference shared by native applications and the Shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PointerSize {
    Small,
    #[default]
    Standard,
    Large,
    ExtraLarge,
}

/// Keyboard focus and navigation assistance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KeyboardAccessibility {
    #[default]
    Standard,
    StickyKeys,
    SlowKeys,
    BounceKeys,
}

/// Shared accessibility preferences for the active user session.
///
/// Values are preferences, not proof that a particular backend or device is
/// currently available. Runtime capability availability is reported
/// separately by the corresponding service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccessibilitySnapshot {
    pub assistive_mode: AssistiveMode,
    /// Text scaling percentage; 100 is the platform default.
    pub text_scale_percent: u16,
    /// UI scaling percentage; 100 is the platform default.
    pub ui_scale_percent: u16,
    pub high_contrast: bool,
    pub reduce_motion: bool,
    pub reduce_transparency: bool,
    pub emphasize_focus: bool,
    pub emphasize_caret: bool,
    pub larger_pointer: PointerSize,
    pub keyboard: KeyboardAccessibility,
    pub spoken_feedback: SpokenFeedback,
    pub captions: CaptionPreference,
    pub mono_audio: bool,
    pub audio_descriptions: bool,
    pub prefer_visual_alerts: bool,
    pub prefer_haptic_feedback: bool,
}

impl Default for AccessibilitySnapshot {
    fn default() -> Self {
        Self {
            assistive_mode: AssistiveMode::Standard,
            text_scale_percent: 100,
            ui_scale_percent: 100,
            high_contrast: false,
            reduce_motion: false,
            reduce_transparency: false,
            emphasize_focus: false,
            emphasize_caret: false,
            larger_pointer: PointerSize::Standard,
            keyboard: KeyboardAccessibility::Standard,
            spoken_feedback: SpokenFeedback::Off,
            captions: CaptionPreference::System,
            mono_audio: false,
            audio_descriptions: false,
            prefer_visual_alerts: false,
            prefer_haptic_feedback: false,
        }
    }
}

/// Read-only contract for applications consuming system accessibility state.
pub trait AccessibilityProvider: Send + Sync {
    /// Returns the current session accessibility preferences.
    fn snapshot(&self) -> AccessibilitySnapshot;

    /// Subscribes to changes and immediately receives the current snapshot.
    fn subscribe(&self) -> Receiver<AccessibilitySnapshot>;
}

#[derive(Default)]
struct AccessibilityState {
    snapshot: Option<AccessibilitySnapshot>,
    subscribers: Vec<Sender<AccessibilitySnapshot>>,
}

/// In-process publisher owned by the system accessibility/settings service.
///
/// Applications receive read-only subscriptions. They cannot change global
/// preferences by publishing snapshots themselves. Cross-process access is
/// provided later by the versioned desktop service transport.
#[derive(Clone)]
pub struct AccessibilityController {
    state: Arc<Mutex<AccessibilityState>>,
}

impl AccessibilityController {
    /// Creates a controller with the initial user-session preferences.
    pub fn new(initial: AccessibilitySnapshot) -> Self {
        Self {
            state: Arc::new(Mutex::new(AccessibilityState {
                snapshot: Some(initial),
                subscribers: Vec::new(),
            })),
        }
    }

    /// Publishes a complete snapshot and notifies active subscribers.
    ///
    /// Returns false when the effective preferences did not change.
    pub fn publish(&self, snapshot: AccessibilitySnapshot) -> bool {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        if state.snapshot == Some(snapshot) {
            return false;
        }

        state.snapshot = Some(snapshot);
        state
            .subscribers
            .retain(|subscriber| subscriber.send(snapshot).is_ok());
        true
    }
}

impl AccessibilityProvider for AccessibilityController {
    fn snapshot(&self) -> AccessibilitySnapshot {
        let state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        state
            .snapshot
            .expect("AccessibilityController must be initialized with a snapshot")
    }

    fn subscribe(&self) -> Receiver<AccessibilitySnapshot> {
        let (sender, receiver) = mpsc::channel();
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        if let Some(snapshot) = state.snapshot {
            let _ = sender.send(snapshot);
        }
        state.subscribers.push(sender);
        receiver
    }
}

#[cfg(test)]
mod tests {
    use super::{
        AccessibilityController, AccessibilityProvider, AccessibilitySnapshot, AssistiveMode,
    };

    #[test]
    fn subscribers_receive_initial_preferences_and_updates() {
        let controller = AccessibilityController::new(AccessibilitySnapshot::default());
        let receiver = controller.subscribe();
        assert_eq!(receiver.recv().unwrap(), AccessibilitySnapshot::default());

        let updated = AccessibilitySnapshot {
            assistive_mode: AssistiveMode::ScreenReader,
            text_scale_percent: 125,
            high_contrast: true,
            ..AccessibilitySnapshot::default()
        };
        assert!(controller.publish(updated));
        assert_eq!(receiver.recv().unwrap(), updated);
        assert_eq!(controller.snapshot(), updated);
    }

    #[test]
    fn unchanged_preferences_do_not_emit_duplicate_updates() {
        let initial = AccessibilitySnapshot::default();
        let controller = AccessibilityController::new(initial);
        let receiver = controller.subscribe();

        assert!(!controller.publish(initial));
        assert_eq!(receiver.try_iter().count(), 1);
    }

    #[test]
    fn disconnected_subscribers_are_pruned() {
        let controller = AccessibilityController::new(AccessibilitySnapshot::default());
        let receiver = controller.subscribe();
        drop(receiver);

        let updated = AccessibilitySnapshot {
            high_contrast: true,
            ..AccessibilitySnapshot::default()
        };
        assert!(controller.publish(updated));
        assert!(controller.state.lock().unwrap().subscribers.is_empty());
    }
}
