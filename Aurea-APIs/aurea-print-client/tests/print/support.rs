// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Print Client
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{
    io::{Read, Write},
    os::unix::net::UnixListener,
    path::PathBuf,
    sync::atomic::{AtomicU32, Ordering},
    thread::JoinHandle,
};

static NEXT: AtomicU32 = AtomicU32::new(0);

/// What the scripted service received in one request.
pub struct Seen {
    pub target: String,
    pub body: Vec<u8>,
}

/// A print service that answers each connection with the next scripted
/// HTTP response, and records what it was asked.
pub struct Service {
    pub socket: PathBuf,
    thread: Option<JoinHandle<Vec<Seen>>>,
}

impl Service {
    pub fn start(responses: Vec<Vec<u8>>) -> Self {
        let socket = std::env::temp_dir().join(format!(
            "aurea-print-{}-{}.sock",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_file(&socket);
        let listener = UnixListener::bind(&socket).expect("bind the scripted service");
        let thread = std::thread::spawn(move || {
            let mut seen = Vec::new();
            for response in responses {
                let (mut stream, _) = listener.accept().expect("a client connects");
                seen.push(read_request(&mut stream));
                stream.write_all(&response).expect("answer");
            }
            seen
        });
        Self {
            socket,
            thread: Some(thread),
        }
    }

    /// Waits for the script to finish and returns what was received.
    pub fn finish(mut self) -> Vec<Seen> {
        self.thread
            .take()
            .unwrap()
            .join()
            .expect("the service thread")
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.socket);
    }
}

fn read_request(stream: &mut impl Read) -> Seen {
    let mut bytes = Vec::new();
    let mut chunk = [0_u8; 8192];
    let split = loop {
        let count = stream.read(&mut chunk).expect("read");
        assert!(count > 0, "the client closed early");
        bytes.extend_from_slice(&chunk[..count]);
        if let Some(at) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
            break at;
        }
    };
    let head = String::from_utf8_lossy(&bytes[..split]).into_owned();
    let target = head
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .unwrap_or_default()
        .to_owned();
    let length: usize = head
        .lines()
        .find_map(|line| {
            line.to_ascii_lowercase()
                .strip_prefix("content-length:")
                .map(|v| v.trim().parse().unwrap())
        })
        .expect("a content length");
    let mut body = bytes[split + 4..].to_vec();
    while body.len() < length {
        let count = stream.read(&mut chunk).expect("read");
        assert!(count > 0, "the body was cut short");
        body.extend_from_slice(&chunk[..count]);
    }
    Seen { target, body }
}

/// A full HTTP 200 answer carrying `ipp`.
pub fn http_ok(ipp: &[u8]) -> Vec<u8> {
    let mut out = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/ipp\r\nContent-Length: {}\r\n\r\n",
        ipp.len()
    )
    .into_bytes();
    out.extend_from_slice(ipp);
    out
}

/// Builds an IPP response.
pub struct Reply(Vec<u8>);

impl Reply {
    pub fn new(status: u16) -> Self {
        let mut bytes = vec![2, 0];
        bytes.extend_from_slice(&status.to_be_bytes());
        bytes.extend_from_slice(&1_u32.to_be_bytes());
        Self(bytes)
    }

    pub fn group(mut self, tag: u8) -> Self {
        self.0.push(tag);
        self
    }

    fn attribute(mut self, tag: u8, name: &str, value: &[u8]) -> Self {
        self.0.push(tag);
        self.0.extend_from_slice(&(name.len() as u16).to_be_bytes());
        self.0.extend_from_slice(name.as_bytes());
        self.0
            .extend_from_slice(&(value.len() as u16).to_be_bytes());
        self.0.extend_from_slice(value);
        self
    }

    pub fn text(self, tag: u8, name: &str, value: &str) -> Self {
        self.attribute(tag, name, value.as_bytes())
    }

    pub fn integer(self, name: &str, value: i32) -> Self {
        self.attribute(0x21, name, &value.to_be_bytes())
    }

    pub fn enumeration(self, name: &str, value: i32) -> Self {
        self.attribute(0x23, name, &value.to_be_bytes())
    }

    pub fn boolean(self, name: &str, value: bool) -> Self {
        self.attribute(0x22, name, &[u8::from(value)])
    }

    pub fn build(mut self) -> Vec<u8> {
        self.0.push(0x03);
        self.0
    }
}

pub fn pdf() -> Vec<u8> {
    b"%PDF-1.4\n% a tiny document\n%%EOF\n".to_vec()
}
