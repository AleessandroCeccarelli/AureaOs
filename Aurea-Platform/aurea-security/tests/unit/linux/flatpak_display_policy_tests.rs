use super::*;

fn meta(sockets: &str) -> String {
    format!("[Application]\nname=org.example.App\n\n[Context]\nsockets={sockets}\n")
}

#[test]
fn wayland_applications_are_allowed_even_with_x11_sockets() {
    for sockets in ["wayland", "wayland;fallback-x11", "x11;wayland;pulseaudio"] {
        assert!(evaluate_flatpak_display_access(&meta(sockets)).is_allowed());
    }
}

#[test]
fn x11_only_applications_are_rejected() {
    assert_eq!(
        evaluate_flatpak_display_access(&meta("x11;pulseaudio")),
        FlatpakDisplayVerdict::Rejected(FlatpakDisplayRejection::RequiresX11)
    );
    assert_eq!(
        evaluate_flatpak_display_access(&meta("fallback-x11")),
        FlatpakDisplayVerdict::Rejected(FlatpakDisplayRejection::RequiresXWaylandFallback)
    );
}

#[test]
fn negated_sockets_are_honoured() {
    assert!(evaluate_flatpak_display_access(&meta("x11;!x11")).is_allowed());
    assert!(!evaluate_flatpak_display_access(&meta("wayland;!wayland;x11")).is_allowed());
}

#[test]
fn headless_applications_and_other_groups_are_allowed() {
    assert!(evaluate_flatpak_display_access("[Application]\nname=org.example.Cli\n").is_allowed());
    // `sockets=x11` outside [Context] must not count.
    let other = "[Context]\nshared=network;\n[Session Bus Policy]\nsockets=x11\n";
    assert!(evaluate_flatpak_display_access(other).is_allowed());
}

#[test]
fn oversized_or_corrupt_metadata_is_rejected() {
    assert_eq!(
        evaluate_flatpak_display_access("[Context]\0"),
        FlatpakDisplayVerdict::Rejected(FlatpakDisplayRejection::UnreadableMetadata)
    );
    let huge = "#".repeat(300 * 1024);
    assert!(!evaluate_flatpak_display_access(&huge).is_allowed());
}
