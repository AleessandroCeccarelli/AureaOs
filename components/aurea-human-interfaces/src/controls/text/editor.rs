// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

//! Complete shared text editor control with platform-supplied Clipboard access.
//!
//! First-party applications can embed this control for shared editing state
//! and Edit command semantics. The host supplies a narrow adapter backed by
//! the standard Wayland data-device; this type owns no Clipboard service.

use std::sync::{Arc, Mutex, Weak};

use aurea_desktop_api::menus::{
    MenuCommand, MenuCommandInvocation, MenuContext, MenuShortcutModifiers,
};

use super::{
    TextBuffer, TextClipboardActions, TextClipboardBackend, TextClipboardCommandResult,
    TextClipboardError, TextPasteReceiver, TextPublishReceiver,
};

/// State returned while completing an asynchronous text paste.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextPastePollResult {
    Pending,
    Applied,
    StaleTarget,
    /// The operation has already produced a terminal result and was consumed.
    Completed,
}

/// One asynchronous Clipboard paste tied to the editor state that requested it.
pub struct PendingTextPaste {
    receiver: Option<TextPasteReceiver>,
    editor_identity: std::sync::Weak<()>,
    original_buffer: TextBuffer,
    cancellation: Arc<std::sync::atomic::AtomicBool>,
    operation_generation: Arc<std::sync::atomic::AtomicU64>,
    generation: u64,
}

impl PendingTextPaste {
    /// Cancels the transfer and detaches its result from the editor.
    ///
    /// Applications should call this when the owning text control loses focus,
    /// is closed, or is replaced. Dropping the operation has the same effect.
    pub fn cancel(&mut self) {
        self.cancellation
            .store(true, std::sync::atomic::Ordering::Release);
        self.receiver.take();
    }

    /// Returns whether cancellation has been requested.
    pub fn is_cancelled(&self) -> bool {
        self.cancellation.load(std::sync::atomic::Ordering::Acquire)
    }
}

impl Drop for PendingTextPaste {
    fn drop(&mut self) {
        self.cancel();
    }
}

/// One asynchronous Clipboard publication tied to the editor state that requested it.
pub struct PendingTextPublish {
    receiver: Option<TextPublishReceiver>,
    editor_identity: Weak<()>,
    original_buffer: TextBuffer,
    cancellation: Arc<std::sync::atomic::AtomicBool>,
    operation_generation: Arc<std::sync::atomic::AtomicU64>,
    generation: u64,
    cut: bool,
}

impl PendingTextPublish {
    pub fn cancel(&mut self) {
        self.cancellation
            .store(true, std::sync::atomic::Ordering::Release);
        self.receiver.take();
    }
}

impl Drop for PendingTextPublish {
    fn drop(&mut self) {
        self.cancel();
    }
}

/// Result of dispatching a shared Edit command through the native editor.
pub enum TextEditorCommandResult {
    Immediate(TextClipboardCommandResult),
    PendingPublish(PendingTextPublish),
    PendingPaste(PendingTextPaste),
}

/// Shared text editor state with a host-provided Wayland Clipboard adapter.
pub struct TextEditor {
    identity: Arc<()>,
    operation_generation: Arc<std::sync::atomic::AtomicU64>,
    buffer: TextBuffer,
    clipboard: TextClipboardActions,
    pending_cancellations: Mutex<Vec<Weak<std::sync::atomic::AtomicBool>>>,
}

impl Drop for TextEditor {
    fn drop(&mut self) {
        let pending = self
            .pending_cancellations
            .get_mut()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        cancel_registered_clipboard_operations(pending);
        self.operation_generation
            .fetch_add(1, std::sync::atomic::Ordering::AcqRel);
    }
}

fn cancel_registered_clipboard_operations(pending: &mut Vec<Weak<std::sync::atomic::AtomicBool>>) {
    for cancellation in pending.iter().filter_map(Weak::upgrade) {
        cancellation.store(true, std::sync::atomic::Ordering::Release);
    }
    pending.clear();
}

impl TextEditor {
    /// Creates a text editor with the platform adapter supplied by its host.
    pub fn new(clipboard: Arc<dyn TextClipboardBackend>) -> Self {
        Self {
            identity: Arc::new(()),
            operation_generation: Arc::new(std::sync::atomic::AtomicU64::new(0)),
            buffer: TextBuffer::new(),
            clipboard: TextClipboardActions::new(clipboard),
            pending_cancellations: Mutex::new(Vec::new()),
        }
    }

    /// Creates an editor with initial text and the host's Wayland adapter.
    pub fn with_text(text: impl Into<String>, clipboard: Arc<dyn TextClipboardBackend>) -> Self {
        Self {
            identity: Arc::new(()),
            operation_generation: Arc::new(std::sync::atomic::AtomicU64::new(0)),
            buffer: TextBuffer::with_text(text),
            clipboard: TextClipboardActions::new(clipboard),
            pending_cancellations: Mutex::new(Vec::new()),
        }
    }

    pub fn buffer(&self) -> &TextBuffer {
        &self.buffer
    }

    pub fn buffer_mut(&mut self) -> &mut TextBuffer {
        self.cancel_pending_clipboard_operations();
        &mut self.buffer
    }

    pub fn set_text(&mut self, text: impl Into<String>) {
        self.cancel_pending_clipboard_operations();
        self.buffer.set_text(text);
    }

    /// Cancels every pending Clipboard operation owned by this editor.
    ///
    /// Call when the control loses focus or is detached from its view. Closing
    /// the editor performs the same cancellation automatically.
    pub fn cancel_pending_clipboard_operations(&self) {
        let mut pending = self
            .pending_cancellations
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        cancel_registered_clipboard_operations(&mut pending);
        self.operation_generation
            .fetch_add(1, std::sync::atomic::Ordering::AcqRel);
    }

    /// Notifies the editor that its text control has lost keyboard focus.
    ///
    /// Pending Clipboard reads and publications are cancelled immediately so a late result
    /// cannot be inserted after focus moves to another control or application.
    pub fn on_focus_lost(&self) {
        self.cancel_pending_clipboard_operations();
    }

    /// Notifies the editor that its view is being detached or replaced.
    ///
    /// Call before reusing the view for another text control. Dropping the
    /// editor also cancels all outstanding transfers.
    pub fn on_detach(&self) {
        self.cancel_pending_clipboard_operations();
    }

    /// Builds the shared Edit/context-menu availability from this control
    /// and the active Wayland Clipboard offer.
    pub fn menu_context(&self) -> MenuContext {
        let has_selection = self.buffer.selection().is_some();
        let can_select_all = !self.buffer.text().is_empty();
        MenuContext {
            has_selection,
            can_cut: has_selection,
            can_copy: has_selection,
            can_paste: self.clipboard.can_paste_text(),
            can_select_all,
            can_delete_selection: has_selection,
            can_undo: self.buffer.can_undo(),
            can_redo: self.buffer.can_redo(),
            ..MenuContext::default()
        }
    }

    /// Builds the canonical application menu bar with this editor's live text state.
    ///
    /// The caller supplies capabilities owned by the surrounding application
    /// (File, View, Window, Help, navigation). Text-editing availability is
    /// always overwritten from this focused editor so menus cannot drift from
    /// the actual selection or Clipboard offer.
    pub fn application_menu_bar(
        &self,
        mut application_context: MenuContext,
    ) -> aurea_desktop_api::menus::ApplicationMenuBar {
        let text_context = self.menu_context();
        application_context.has_selection = text_context.has_selection;
        application_context.can_cut = text_context.can_cut;
        application_context.can_copy = text_context.can_copy;
        application_context.can_paste = text_context.can_paste;
        application_context.can_select_all = text_context.can_select_all;
        application_context.can_delete_selection = text_context.can_delete_selection;
        application_context.can_undo = text_context.can_undo;
        application_context.can_redo = text_context.can_redo;
        aurea_desktop_api::menus::ApplicationMenuBar::standard(application_context)
    }

    /// Builds the shared Windows 11-inspired text context menu from this
    /// editor's current selection, undo state and Wayland Clipboard availability.
    pub fn context_menu_model(&self) -> aurea_desktop_api::menus::ContextMenuModel {
        aurea_desktop_api::menus::ContextMenuModel::for_text(self.menu_context())
    }

    /// Dispatches a menu-bar or context-menu invocation to this editor.
    ///
    /// The caller must invoke this method on the text control that currently
    /// owns application focus. Capabilities are re-read immediately before
    /// execution, so a stale menu row cannot apply an unavailable command.
    /// Unsupported commands are returned as None for the owning application
    /// to route to its non-text command handler.
    pub fn dispatch_menu_invocation_async(
        &mut self,
        invocation: MenuCommandInvocation,
    ) -> Result<Option<TextEditorCommandResult>, TextClipboardError> {
        let context = self.menu_context();
        let enabled = match invocation.command {
            MenuCommand::Cut => context.can_cut,
            MenuCommand::Copy => context.can_copy,
            MenuCommand::Paste => context.can_paste,
            MenuCommand::SelectAll => context.can_select_all,
            MenuCommand::DeleteSelection => context.can_delete_selection,
            MenuCommand::Undo => context.can_undo,
            MenuCommand::Redo => context.can_redo,
            _ => return Ok(None),
        };
        if !enabled {
            return Ok(None);
        }
        self.execute_async(invocation.command).map(Some)
    }

    /// Executes the same semantic command used by Edit menus and context menus.
    pub fn execute(
        &mut self,
        command: MenuCommand,
    ) -> Result<TextClipboardCommandResult, TextClipboardError> {
        self.cancel_pending_clipboard_operations();
        // Copy, Cut and Paste must use execute_async so completion remains
        // tied to this editor's lifetime, focus and buffer generation.
        if matches!(
            command,
            MenuCommand::Copy | MenuCommand::Cut | MenuCommand::Paste
        ) {
            return Ok(TextClipboardCommandResult::Unsupported);
        }
        Ok(self.clipboard.execute(command, &mut self.buffer))
    }

    /// Dispatches a standard Edit command without blocking the UI thread.
    /// Copy, Cut and Paste return cancellable pending operations; other
    /// editing commands retain their synchronous semantics.
    pub fn execute_async(
        &mut self,
        command: MenuCommand,
    ) -> Result<TextEditorCommandResult, TextClipboardError> {
        match command {
            MenuCommand::Copy | MenuCommand::Cut if self.buffer.selection().is_none() => Ok(
                TextEditorCommandResult::Immediate(TextClipboardCommandResult::NoChange),
            ),
            MenuCommand::Copy => self
                .request_publish_async(false)
                .map(TextEditorCommandResult::PendingPublish),
            MenuCommand::Cut => self
                .request_publish_async(true)
                .map(TextEditorCommandResult::PendingPublish),
            MenuCommand::Paste => self
                .request_paste_async()
                .map(TextEditorCommandResult::PendingPaste),
            _ => self
                .execute(command)
                .map(TextEditorCommandResult::Immediate),
        }
    }

    /// Resolves a canonical shared shortcut label and dispatches it through
    /// the same command path used by Edit and context menus.
    ///
    /// The input adapter is responsible only for translating physical key
    /// events into the canonical label (for example, "Ctrl+V").
    pub fn execute_shortcut_async(
        &mut self,
        shortcut: &str,
    ) -> Result<Option<TextEditorCommandResult>, TextClipboardError> {
        let Some(command) = MenuCommand::from_shortcut(shortcut) else {
            return Ok(None);
        };
        self.execute_async(command).map(Some)
    }

    /// Handles a key press delivered to this focused text control.
    ///
    /// The physical event is resolved by the desktop API's shared shortcut
    /// table, then dispatched through the same command path as menus. Callers
    /// must not forward compositor-reserved global shortcuts here.
    pub fn handle_key_shortcut_async(
        &mut self,
        key: char,
        modifiers: MenuShortcutModifiers,
    ) -> Result<Option<TextEditorCommandResult>, TextClipboardError> {
        let Some(command) = MenuCommand::from_key_event(key, modifiers) else {
            return Ok(None);
        };
        self.execute_async(command).map(Some)
    }

    /// Handles Windows' alternate editing keys (Ctrl+Insert, Shift+Insert,
    /// Shift+Delete) through the same command path as the Ctrl+C/V/X chords.
    pub fn handle_edit_key_async(
        &mut self,
        key: aurea_desktop_api::menus::MenuEditKey,
        modifiers: MenuShortcutModifiers,
    ) -> Result<Option<TextEditorCommandResult>, TextClipboardError> {
        let Some(command) = MenuCommand::from_edit_key(key, modifiers) else {
            return Ok(None);
        };
        self.execute_async(command).map(Some)
    }

    /// Requests text through the host's standard Wayland data-device adapter.
    pub fn request_paste(
        &self,
        cancellation: Arc<std::sync::atomic::AtomicBool>,
    ) -> Result<TextPasteReceiver, TextClipboardError> {
        self.clipboard.request_paste(cancellation)
    }

    /// Starts a cancellable paste tied to this editor's current state.
    ///
    /// The platform adapter performs the Wayland transfer asynchronously and
    /// returns text through a receiver; the editor never owns a private service.
    pub fn request_paste_async(&self) -> Result<PendingTextPaste, TextClipboardError> {
        let cancellation = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let receiver = self.request_paste(Arc::clone(&cancellation))?;
        let generation = {
            let mut pending = self
                .pending_cancellations
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let generation = self
                .operation_generation
                .fetch_add(1, std::sync::atomic::Ordering::AcqRel)
                .wrapping_add(1);
            cancel_registered_clipboard_operations(&mut pending);
            pending.push(Arc::downgrade(&cancellation));
            generation
        };
        Ok(PendingTextPaste {
            receiver: Some(receiver),
            editor_identity: Arc::downgrade(&self.identity),
            original_buffer: self.buffer.clone(),
            cancellation,
            operation_generation: Arc::clone(&self.operation_generation),
            generation,
        })
    }

    /// Completes a pending paste on the UI thread.
    ///
    /// Reports whether the worker is pending, the text was applied, or the
    /// original editor state became stale and the result was discarded.
    pub fn poll_paste(
        &mut self,
        pending: &mut PendingTextPaste,
    ) -> Result<TextPastePollResult, TextClipboardError> {
        let result = match pending.receiver.as_ref() {
            Some(receiver) => receiver.try_recv(),
            None => return Ok(TextPastePollResult::Completed),
        };

        match result {
            Err(std::sync::mpsc::TryRecvError::Empty) => Ok(TextPastePollResult::Pending),
            Ok(Ok(text)) => {
                pending.receiver.take();
                if !std::sync::Weak::ptr_eq(
                    &pending.editor_identity,
                    &Arc::downgrade(&self.identity),
                ) || self.buffer != pending.original_buffer
                    || pending
                        .operation_generation
                        .load(std::sync::atomic::Ordering::Acquire)
                        != pending.generation
                    || pending.is_cancelled()
                {
                    return Ok(TextPastePollResult::StaleTarget);
                }
                TextClipboardActions::apply_paste(&mut self.buffer, &text);
                Ok(TextPastePollResult::Applied)
            }
            Ok(Err(error)) => {
                pending.receiver.take();
                Err(error)
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                pending.receiver.take();
                Err(TextClipboardError::TransferFailed)
            }
        }
    }

    /// Applies completed paste data to the current selection or cursor.
    pub fn apply_paste(&mut self, text: &str) {
        self.cancel_pending_clipboard_operations();
        TextClipboardActions::apply_paste(&mut self.buffer, text);
    }

    /// Applies a worker-collected paste result on the UI thread.
    ///
    /// Failed, cancelled or invalid UTF-8 transfers leave the editor unchanged.
    pub fn apply_paste_result(
        &mut self,
        result: Result<String, TextClipboardError>,
    ) -> Result<(), TextClipboardError> {
        let text = result?;
        self.cancel_pending_clipboard_operations();
        TextClipboardActions::apply_paste(&mut self.buffer, &text);
        Ok(())
    }

    /// Starts Copy or Cut and waits for the host's explicit publication acknowledgement.
    pub fn request_publish_async(
        &self,
        cut: bool,
    ) -> Result<PendingTextPublish, TextClipboardError> {
        let cancellation = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let receiver = self
            .clipboard
            .request_publish(&self.buffer, Arc::clone(&cancellation))?
            .ok_or(TextClipboardError::Unavailable)?;
        let generation = {
            let mut pending = self
                .pending_cancellations
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let generation = self
                .operation_generation
                .fetch_add(1, std::sync::atomic::Ordering::AcqRel)
                .wrapping_add(1);
            cancel_registered_clipboard_operations(&mut pending);
            pending.push(Arc::downgrade(&cancellation));
            generation
        };
        Ok(PendingTextPublish {
            receiver: Some(receiver),
            editor_identity: Arc::downgrade(&self.identity),
            original_buffer: self.buffer.clone(),
            cancellation,
            operation_generation: Arc::clone(&self.operation_generation),
            generation,
            cut,
        })
    }

    /// Completes Copy/Cut on the UI thread. Cut mutates the buffer only after
    /// a positive publish acknowledgement and only while the original target
    /// and selection are still current.
    pub fn poll_publish(
        &mut self,
        pending: &mut PendingTextPublish,
    ) -> Result<TextPastePollResult, TextClipboardError> {
        let result = match pending.receiver.as_ref() {
            Some(receiver) => receiver.try_recv(),
            None => return Ok(TextPastePollResult::Completed),
        };
        match result {
            Err(std::sync::mpsc::TryRecvError::Empty) => Ok(TextPastePollResult::Pending),
            Ok(Ok(())) => {
                pending.receiver.take();
                if !Weak::ptr_eq(&pending.editor_identity, &Arc::downgrade(&self.identity))
                    || self.buffer != pending.original_buffer
                    || pending
                        .operation_generation
                        .load(std::sync::atomic::Ordering::Acquire)
                        != pending.generation
                    || pending
                        .cancellation
                        .load(std::sync::atomic::Ordering::Acquire)
                {
                    return Ok(TextPastePollResult::StaleTarget);
                }
                if pending.cut {
                    let _ = self.buffer.cut_selection();
                }
                Ok(TextPastePollResult::Applied)
            }
            Ok(Err(error)) => {
                pending.receiver.take();
                Err(error)
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                pending.receiver.take();
                Err(TextClipboardError::TransferFailed)
            }
        }
    }
}

#[cfg(test)]
mod lifecycle_tests {
    use super::cancel_registered_clipboard_operations;
    use std::sync::{
        Arc, Weak,
        atomic::{AtomicBool, Ordering},
    };

    #[test]
    fn lifecycle_cancellation_signals_every_live_paste() {
        let first = Arc::new(AtomicBool::new(false));
        let second = Arc::new(AtomicBool::new(false));
        let mut pending: Vec<Weak<AtomicBool>> =
            vec![Arc::downgrade(&first), Arc::downgrade(&second)];

        cancel_registered_clipboard_operations(&mut pending);

        assert!(first.load(Ordering::Acquire));
        assert!(second.load(Ordering::Acquire));
        assert!(pending.is_empty());
    }

    #[test]
    fn lifecycle_cancellation_ignores_dropped_paste_tokens() {
        let live = Arc::new(AtomicBool::new(false));
        let expired = Arc::new(AtomicBool::new(false));
        let mut pending: Vec<Weak<AtomicBool>> =
            vec![Arc::downgrade(&live), Arc::downgrade(&expired)];
        drop(expired);

        cancel_registered_clipboard_operations(&mut pending);

        assert!(live.load(Ordering::Acquire));
        assert!(pending.is_empty());
    }
}
