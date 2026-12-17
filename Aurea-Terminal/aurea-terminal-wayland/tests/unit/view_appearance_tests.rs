use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

use aurea_desktop_api::appearance::{
    AppearanceProvider, AppearanceSnapshot, ColorScheme, FormProfile, PaletteId, ThemePreference,
};

use crate::view::{TerminalView, ViewError};

struct FakeProvider {
    scheme: Mutex<ColorScheme>,
    sender: Sender<AppearanceSnapshot>,
    receiver: Mutex<Option<Receiver<AppearanceSnapshot>>>,
}

fn snapshot(color_scheme: ColorScheme) -> AppearanceSnapshot {
    AppearanceSnapshot {
        preference: ThemePreference::System,
        color_scheme,
        palette: PaletteId::default(),
        form: FormProfile::default(),
        reduced_motion: false,
        reduced_transparency: false,
        high_contrast: false,
    }
}

impl AppearanceProvider for FakeProvider {
    fn snapshot(&self) -> AppearanceSnapshot {
        snapshot(*self.scheme.lock().unwrap())
    }

    fn subscribe(&self) -> Receiver<AppearanceSnapshot> {
        self.receiver
            .lock()
            .unwrap()
            .take()
            .expect("single subscriber")
    }
}

#[test]
fn view_follows_the_system_color_scheme_live() {
    let mut view = match TerminalView::new(900, 540) {
        Ok(view) => view,
        Err(ViewError::Font(_)) => return,
        Err(error) => panic!("{error}"),
    };
    let (sender, receiver) = mpsc::channel();
    let provider = Arc::new(FakeProvider {
        scheme: Mutex::new(ColorScheme::Dark),
        sender,
        receiver: Mutex::new(Some(receiver)),
    });
    assert!(
        !view.painter.is_dark(),
        "chrome starts light without a provider"
    );

    view.set_appearance_provider(provider.clone());
    assert!(
        view.painter.is_dark(),
        "current scheme was not applied at once"
    );

    provider.sender.send(snapshot(ColorScheme::Light)).unwrap();
    view.poll();
    assert!(!view.painter.is_dark(), "a scheme change was not followed");
    assert!(view.take_dirty());
}
