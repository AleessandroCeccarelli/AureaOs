        if let Some(manager) = self.appearance_manager.as_ref() {
            let Some(appearance) = self.appearance_controller.as_ref() else {
                eprintln!("AureaOS: desktop theme change rejected before Appearance initialization");
                return false;
            };
            if let Err(error) = manager.set_theme_preference(appearance, preference) {
                eprintln!("AureaOS: desktop theme change rejected: {error}");
                return false;
            }
        } else if let Some(appearance) = self.appearance_controller.as_ref() {
            let mut snapshot = appearance.snapshot();
            snapshot.preference = preference;
            snapshot.color_scheme = match theme {
                DesktopTheme::Light => ColorScheme::Light,
                DesktopTheme::Dark => ColorScheme::Dark,
            };
            let _ = appearance.publish(snapshot);
        }