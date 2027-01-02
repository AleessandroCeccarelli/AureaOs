// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Print Client
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{
    io::{Read, Write},
    os::unix::net::UnixStream,
    path::Path,
    time::Duration,
};

use crate::PrintClientError;

/// The largest answer read from the service.
const MAX_RESPONSE: u64 = 32 * 1024 * 1024;

/// Posts one IPP message over the local socket and returns the IPP body of
/// the answer. One request per connection (`Connection: close`).
pub fn post_ipp(socket: &Path, target: &str, body: &[u8]) -> Result<Vec<u8>, PrintClientError> {
    let mut stream = UnixStream::connect(socket).map_err(PrintClientError::Unavailable)?;
    stream
        .set_read_timeout(Some(Duration::from_secs(30)))
        .and_then(|()| stream.set_write_timeout(Some(Duration::from_secs(120))))
        .map_err(PrintClientError::Unavailable)?;
    let head = format!(
        "POST {target} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/ipp\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream
        .write_all(head.as_bytes())
        .and_then(|()| stream.write_all(body))
        .map_err(PrintClientError::Unavailable)?;

    let mut answer = Vec::new();
    stream
        .take(MAX_RESPONSE + 1)
        .read_to_end(&mut answer)
        .map_err(PrintClientError::Unavailable)?;
    if answer.len() as u64 > MAX_RESPONSE {
        return Err(PrintClientError::Protocol("the answer is too large"));
    }
    parse_http(&answer)
}

fn parse_http(answer: &[u8]) -> Result<Vec<u8>, PrintClientError> {
    let split = answer
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .ok_or(PrintClientError::Protocol("no HTTP headers"))?;
    let head = std::str::from_utf8(&answer[..split])
        .map_err(|_| PrintClientError::Protocol("HTTP headers are not text"))?;
    let mut lines = head.split("\r\n");
    let status_line = lines.next().unwrap_or_default();
    let mut parts = status_line.split_whitespace();
    let (Some(version), Some(code)) = (parts.next(), parts.next()) else {
        return Err(PrintClientError::Protocol("no HTTP status line"));
    };
    if !version.starts_with("HTTP/1.") {
        return Err(PrintClientError::Protocol("not an HTTP answer"));
    }
    if code != "200" {
        return Err(PrintClientError::Protocol("the service did not answer 200"));
    }
    let mut chunked = false;
    let mut length: Option<usize> = None;
    for line in lines {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let (name, value) = (name.trim().to_ascii_lowercase(), value.trim());
        if name == "transfer-encoding" && value.eq_ignore_ascii_case("chunked") {
            chunked = true;
        } else if name == "content-length" {
            length = value.parse().ok();
        }
    }
    let body = &answer[split + 4..];
    if chunked {
        return dechunk(body);
    }
    match length {
        Some(length) if length <= body.len() => Ok(body[..length].to_vec()),
        Some(_) => Err(PrintClientError::Protocol("the answer was cut short")),
        None => Ok(body.to_vec()),
    }
}

fn dechunk(mut body: &[u8]) -> Result<Vec<u8>, PrintClientError> {
    let bad = PrintClientError::Protocol("bad chunked answer");
    let mut out = Vec::new();
    loop {
        let line_end = body
            .windows(2)
            .position(|window| window == b"\r\n")
            .ok_or(PrintClientError::Protocol("bad chunked answer"))?;
        let size_text = std::str::from_utf8(&body[..line_end])
            .map_err(|_| PrintClientError::Protocol("bad chunked answer"))?;
        let size_text = size_text.split(';').next().unwrap_or_default().trim();
        let size = usize::from_str_radix(size_text, 16)
            .map_err(|_| PrintClientError::Protocol("bad chunked answer"))?;
        body = &body[line_end + 2..];
        if size == 0 {
            return Ok(out);
        }
        if body.len() < size + 2 {
            return Err(bad);
        }
        out.extend_from_slice(&body[..size]);
        body = &body[size + 2..];
    }
}
