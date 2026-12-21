// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Push
// Copyright (C) 2026 Alessandro Ceccarelli

//! The push server the user chose.

use std::fmt;

use crate::model::Endpoint;

/// Why a server address was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServerError {
    Empty,
    /// Only `https://` is accepted, plus `http://` for loopback servers.
    InsecureScheme,
    Malformed,
}

impl fmt::Display for ServerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Empty => "push server address is empty",
            Self::InsecureScheme => "push server must use https (http only for localhost)",
            Self::Malformed => "push server address is malformed",
        })
    }
}

impl std::error::Error for ServerError {}

/// Base address of an ntfy-compatible server, without trailing slash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushServer(String);

impl PushServer {
    /// Public ntfy instance, used until the user picks their own.
    pub const DEFAULT: &'static str = "https://ntfy.sh";

    pub fn parse(value: &str) -> Result<Self, ServerError> {
        let value = value.trim().trim_end_matches('/');
        if value.is_empty() {
            return Err(ServerError::Empty);
        }
        let (scheme, rest) = value.split_once("://").ok_or(ServerError::Malformed)?;
        let host = rest.split(['/', ':']).next().unwrap_or_default();
        if host.is_empty()
            || value
                .chars()
                .any(|c| c.is_whitespace() || c == '?' || c == '#')
        {
            return Err(ServerError::Malformed);
        }
        match scheme {
            "https" => {}
            "http" if matches!(host, "localhost" | "127.0.0.1" | "[::1]") => {}
            "http" => return Err(ServerError::InsecureScheme),
            _ => return Err(ServerError::Malformed),
        }
        Ok(Self(value.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The URL applications give to their servers.
    pub fn endpoint(&self, topic: &str) -> Endpoint {
        Endpoint(format!("{}/{topic}", self.0))
    }

    /// The streaming URL AureaOS listens on.
    pub fn stream_url(&self, topic: &str, since: Option<&str>) -> String {
        match since {
            Some(id) => format!("{}/{topic}/json?since={id}", self.0),
            None => format!("{}/{topic}/json", self.0),
        }
    }
}

impl Default for PushServer {
    fn default() -> Self {
        Self(Self::DEFAULT.to_owned())
    }
}
