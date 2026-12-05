# SPDX-License-Identifier: GPL-3.0-or-later
# UEFI boot, Live systemd session and compositor liveness smoke test.
use Mojo::Base 'basetest';
use testapi;

sub run {
    # Add a serial console only to this QEMU boot. The production ISO keeps
    # console=tty0 so physical machines without a UART do not spawn a
    # repeatedly failing serial-getty@ttyS0 service.
    sleep 4;
    send_key 'e';
    sleep 2;
    # KIWI's generated menu editor starts on the setparams line. Its
    # load_video, gfxpayload and status-echo lines follow before the linux
    # kernel command. Move to that fourth line before appending kernel args;
    # appending on an earlier line makes GRUB execute ttyS0 as a command.
    send_key 'down' for 4;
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
