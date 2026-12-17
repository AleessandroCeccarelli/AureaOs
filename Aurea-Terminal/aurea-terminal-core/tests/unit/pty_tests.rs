use std::os::fd::AsRawFd;

use super::PtyPair;
use crate::TerminalSize;

fn set_lflag(pty: &PtyPair, clear: libc::tcflag_t, set: libc::tcflag_t) {
    let fd = pty.slave().as_raw_fd();
    let mut termios = std::mem::MaybeUninit::<libc::termios>::uninit();
    // SAFETY: valid open slave descriptor and writable termios storage.
    unsafe {
        assert_eq!(libc::tcgetattr(fd, termios.as_mut_ptr()), 0);
        let mut termios = termios.assume_init();
        termios.c_lflag = (termios.c_lflag & !clear) | set;
        assert_eq!(libc::tcsetattr(fd, libc::TCSANOW, &termios), 0);
    }
}

#[test]
fn password_prompt_means_echo_off_in_line_mode() {
    let pty = PtyPair::open(TerminalSize::default()).expect("pty");
    assert!(!pty.password_prompt_active(), "default tty echoes");

    set_lflag(&pty, libc::ECHO, 0);
    assert!(
        pty.password_prompt_active(),
        "sudo style prompt not detected"
    );

    // Full-screen programs: echo off and canonical mode off.
    set_lflag(&pty, libc::ICANON, 0);
    assert!(!pty.password_prompt_active());
}
