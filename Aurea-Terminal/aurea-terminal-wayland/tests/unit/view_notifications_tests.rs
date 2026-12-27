use std::sync::{Arc, Mutex};

use aurea_desktop_api::notifications::{
    NotificationError, NotificationId, NotificationProvider, NotificationRequest,
};
use aurea_terminal_runtime::ShellEvent;

use crate::view::{TerminalView, ViewError};

#[derive(Default)]
struct Recorder {
    titles: Mutex<Vec<String>>,
}

impl NotificationProvider for Recorder {
    fn publish(&self, request: NotificationRequest) -> Result<NotificationId, NotificationError> {
        self.titles.lock().unwrap().push(request.title().to_owned());
        Ok(NotificationId::new("n1").unwrap())
    }
    fn dismiss(&self, _: &NotificationId) -> Result<(), NotificationError> {
        Ok(())
    }
}

fn view() -> Option<TerminalView> {
    match TerminalView::new(900, 540) {
        Ok(view) => Some(view),
        Err(ViewError::Font(_)) => None,
        Err(error) => panic!("unexpected failure: {error}"),
    }
}

#[test]
fn unwatched_long_command_publishes_and_watched_one_does_not() {
    let Some(mut view) = view() else { return };
    let recorder = Arc::new(Recorder::default());
    view.set_notification_provider(recorder.clone());
    let id = view.app.active_session_id().unwrap();
    // Zero threshold so the test needs no waiting.
    view.long_commands = crate::notify::LongCommandTracker::new(std::time::Duration::ZERO);

    // Watched: focused and active tab, so no notification.
    view.track_shell_events(
        id,
        &[
            ShellEvent::CommandStarted,
            ShellEvent::CommandFinished { exit_code: Some(0) },
        ],
    );
    assert!(recorder.titles.lock().unwrap().is_empty());

    // Window not focused: notify, failure wording for a non-zero status.
    view.set_focus(false);
    view.track_shell_events(
        id,
        &[
            ShellEvent::CommandStarted,
            ShellEvent::CommandFinished { exit_code: Some(1) },
        ],
    );
    assert_eq!(*recorder.titles.lock().unwrap(), ["Command failed"]);
}

#[test]
fn clicking_a_notification_shows_its_tab_and_hands_the_token_to_the_host() {
    use aurea_desktop_api::notifications::NotificationId;
    use aurea_notification_client::NotificationEvent;

    let Ok(mut view) = TerminalView::new(900, 540) else {
        return;
    };
    let first = view.app.active_session_id().expect("first tab");
    view.app.new_tab().expect("second tab");
    assert_ne!(view.app.active_session_id(), Some(first));

    let (sender, receiver) = std::sync::mpsc::channel();
    view.set_notification_events(receiver);
    let id = NotificationId::new("42").unwrap();
    view.notification_links.remember(id.clone(), first);
    sender
        .send(NotificationEvent::ActivationToken {
            id: id.clone(),
            token: "tok".into(),
        })
        .unwrap();
    sender
        .send(NotificationEvent::ActionInvoked {
            id,
            action_id: "default".into(),
        })
        .unwrap();

    assert_eq!(view.poll(), super::HostRequest::Activate);
    assert_eq!(view.app.active_session_id(), Some(first));
    assert_eq!(view.take_activation_token().as_deref(), Some("tok"));
    assert_eq!(view.take_activation_token(), None);
}
