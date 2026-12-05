# SPDX-License-Identifier: GPL-3.0-or-later
# UEFI boot, Live systemd session and compositor liveness smoke test.
use Mojo::Base 'basetest';
use testapi;

sub run {
    # Let GRUB's normal countdown boot the default entry. The ISO includes a
    # serial diagnostic console, so the test never edits GRUB interactively.
    sleep 20;

    # Keep evidence even when boot fails before systemd reaches the session.
    save_screenshot;
    unless (wait_serial(qr/Started .*AureaOS Native Desktop Session/, timeout => 240)) {
        save_screenshot;
        die 'UEFI Live boot did not start the AureaOS graphical session';
    }

    # The Live session waits up to 60 seconds for DRM. Keep the VM running
    # beyond that bound so a missing DRM device or an early compositor exit
    # becomes a visible test failure instead of a false green boot result.
    sleep 75;
    my $failure = wait_serial(
        qr/(?:aurea-desktop\.service: Main process exited|Failed to start AureaOS Native Desktop Session)/,
        timeout => 1
    );
    die 'AureaOS desktop session exited during the DRM startup window' if $failure;

    # Preserve the actual VM display for inspection. Needle-based visual
    # assertions can be added once a known-good reference screenshot exists.
    save_screenshot;
    wait_still_screen(5, timeout => 30)
        or die 'AureaOS VM display did not settle after session startup';
}

1;
