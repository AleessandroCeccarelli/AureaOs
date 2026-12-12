// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Audit Netlink source
// Copyright (C) 2026 Alessandro Ceccarelli

//! Read-only subscription to AUDIT_NLGRP_READLOG.

use std::os::fd::{AsRawFd, OwnedFd};
use std::sync::atomic::{AtomicU64, Ordering};

use nix::errno::Errno;
use nix::sys::socket::{
    AddressFamily, MsgFlags, NetlinkAddr, SockFlag, SockProtocol, SockType, bind, recv, socket,
};

use super::record::{
    AuditNetlinkMessage, AuditRecordError, MAX_AUDIT_DATAGRAM_BYTES, parse_audit_datagram,
};

/// Linux UAPI AUDIT_NLGRP_READLOG (multicast group number 1).
///
/// Netlink's nl_groups field is a bitmask, so group 1 is represented by bit 0.
pub const AUDIT_READLOG_GROUP: u32 = 1;

/// Read-only Linux Audit multicast reader.
///
/// The kernel requires CAP_AUDIT_READ to join this group. This adapter never
/// sends control messages, changes audit rules, or takes over auditd's PID.
pub struct LinuxAuditSource {
    socket: OwnedFd,
    observed_loss_count: AtomicU64,
}

impl LinuxAuditSource {
    /// Open and bind the read-only audit multicast socket.
    ///
    /// EPERM is surfaced as a permission error; there is no audit.log fallback.
    pub fn open() -> Result<Self, LinuxAuditSourceError> {
        let socket = socket(
            AddressFamily::Netlink,
            SockType::Raw,
            SockFlag::SOCK_CLOEXEC | SockFlag::SOCK_NONBLOCK,
            Some(SockProtocol::NetlinkAudit),
        )
        .map_err(LinuxAuditSourceError::Socket)?;

        let address = NetlinkAddr::new(0, AUDIT_READLOG_GROUP);
        bind(socket.as_raw_fd(), &address).map_err(|error| {
            if error == Errno::EPERM {
                LinuxAuditSourceError::PermissionDenied
            } else {
                LinuxAuditSourceError::Bind(error)
            }
        })?;

        Ok(Self {
            socket,
            observed_loss_count: AtomicU64::new(0),
        })
    }

    /// Receive one datagram and return its framed messages.
    ///
    /// Ok(None) means the nonblocking socket currently has no data. ENOBUFS
    /// and a datagram larger than the receive buffer are explicit loss signals.
    pub fn receive(&self) -> Result<Option<Vec<AuditNetlinkMessage>>, LinuxAuditSourceError> {
        let mut buffer = vec![0u8; MAX_AUDIT_DATAGRAM_BYTES];
        let received = match recv(self.socket.as_raw_fd(), &mut buffer, MsgFlags::MSG_TRUNC) {
            Ok(0) => return Err(LinuxAuditSourceError::SocketClosed),
            Ok(length) => length,
            Err(Errno::EAGAIN) => return Ok(None),
            Err(Errno::ENOBUFS) => {
                self.record_loss();
                return Err(LinuxAuditSourceError::MessageLoss);
            }
            Err(error) => return Err(LinuxAuditSourceError::Receive(error)),
        };

        if received >= buffer.len() {
            self.record_loss();
            return Err(LinuxAuditSourceError::PossibleTruncation);
        }

        buffer.truncate(received);
        let messages =
            parse_audit_datagram(&buffer).map_err(LinuxAuditSourceError::MalformedDatagram)?;
        if messages.iter().any(|message| message.port_id() != 0) {
            return Err(LinuxAuditSourceError::UnexpectedSender);
        }
        Ok(Some(messages))
    }

    /// Number of loss conditions observed by this reader.
    pub fn observed_loss_count(&self) -> u64 {
        self.observed_loss_count.load(Ordering::Relaxed)
    }

    fn record_loss(&self) {
        self.observed_loss_count.fetch_add(1, Ordering::Relaxed);
    }
}

/// Errors opening or reading the Linux Audit multicast source.
#[derive(Debug)]
pub enum LinuxAuditSourceError {
    PermissionDenied,
    Socket(Errno),
    Bind(Errno),
    Receive(Errno),
    SocketClosed,
    MessageLoss,
    PossibleTruncation,
    MalformedDatagram(AuditRecordError),
    UnexpectedSender,
}

impl std::fmt::Display for LinuxAuditSourceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::PermissionDenied => {
                write!(f, "CAP_AUDIT_READ is required for Linux Audit multicast")
            }
            Self::Socket(error) => write!(f, "cannot create Linux Audit socket: {error}"),
            Self::Bind(error) => {
                write!(f, "cannot subscribe to Linux Audit read-log group: {error}")
            }
            Self::Receive(error) => write!(f, "cannot receive Linux Audit datagram: {error}"),
            Self::SocketClosed => write!(f, "Linux Audit Netlink socket returned EOF"),
            Self::MessageLoss => write!(f, "Linux Audit Netlink reported message loss (ENOBUFS)"),
            Self::PossibleTruncation => write!(f, "Linux Audit datagram may have been truncated"),
            Self::MalformedDatagram(error) => write!(f, "{error}"),
            Self::UnexpectedSender => write!(
                f,
                "Linux Audit datagram contains a non-kernel Netlink sender"
            ),
        }
    }
}

impl std::error::Error for LinuxAuditSourceError {}
