# SPDX-License-Identifier: GPL-3.0-or-later
# UEFI boot, Live systemd session and compositor liveness smoke test.
use Mojo::Base 'basetest';
use testapi;

sub run {
    # The release ISO deliberately targets the physical display console only.
    # For this isolated VM run, append a serial console to the existing GRUB
    # kernel line so os-autoinst can observe early boot without changing the ISO.
    sleep 4;
    send_key 'e';
    sleep 2;
    # GRUB's editor omits the menuentry declaration: set gfxpayload is first,
    # echo Loading kernel is second, and the linux command is third.
    send_key 'down' for 1 .. 2;
    send_key 'end';
    type_string ' console=ttyS0,115200n8 systemd.log_target=console systemd.log_level=info';
    sleep 1;
    send_key 'ctrl-x';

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
