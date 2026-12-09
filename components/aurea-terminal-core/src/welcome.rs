// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Core
// Copyright (C) 2026 Alessandro Ceccarelli

use std::fs;
use std::path::Path;

/// Snapshot of the small set of host facts shown in the first terminal greeting.
/// Values are read on demand; no background monitor or privileged service is used.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SystemSummary {
    pub os_name: String,
    pub hostname: String,
    pub kernel: String,
    pub uptime: String,
    pub user: String,
    pub shell: String,
    pub cpu: String,
    pub memory: String,
    pub session: String,
}

impl SystemSummary {
    pub fn collect() -> Self {
        Self {
            os_name: read_os_name(),
            hostname: read_hostname(),
            kernel: read_kernel(),
            uptime: read_uptime(),
            user: std::env::var("USER").unwrap_or_else(|_| "utente".into()),
            shell: std::env::var("SHELL")
                .ok()
                .and_then(|value| Path::new(&value).file_name().map(|name| name.to_string_lossy().into_owned()))
                .filter(|value| !value.is_empty())
                .unwrap_or_else(|| "shell".into()),
            cpu: read_cpu(),
            memory: read_memory(),
            session: std::env::var("XDG_SESSION_TYPE").unwrap_or_else(|_| "Wayland".into()),
        }
    }

    /// Build a compact, terminal-width-friendly AureaOS welcome card.
    /// ANSI SGR is intentionally limited to standard colors and reset.
    pub fn render(&self) -> String {
        let logo = [
            "                 *********",
            "               ***       ***",
            "             ***           ***",
            "           ***               ***",
            "         *************************",
            "       ***                   ***",
            "     ***                     ***",
            "   ***                       ***",
            " ***                         ***",
        ];
        let details = [
            format!("AUREAOS  |  Benvenuto in AureaOS"),
            format!("Sistema  |  {}", self.os_name),
            format!("Host     |  {}", self.hostname),
            format!("Kernel   |  {}", self.kernel),
            format!("Uptime   |  {}", self.uptime),
            format!("Utente   |  {}", self.user),
            format!("Shell    |  {}", self.shell),
            format!("CPU      |  {}", self.cpu),
            format!("RAM      |  {}", self.memory),
            format!("Sessione |  {}", self.session),
        ];

        let mut output = String::from("\x1b[0m\r\n");
        let line_count = logo.len().max(details.len());
        for index in 0..line_count {
            let left = logo.get(index).copied().unwrap_or("");
            let right = details.get(index).map(String::as_str).unwrap_or("");
            if !left.is_empty() {
                output.push_str("\x1b[38;5;45m");
                output.push_str(left);
                output.push_str("\x1b[0m");
            } else {
                output.push_str("                           ");
            }
            if !right.is_empty() {
                output.push_str("   \x1b[1;38;5;252m");
                output.push_str(right);
                output.push_str("\x1b[0m");
            }
            output.push_str("\r\n");
        }
        output.push_str("\r\n\x1b[38;5;45m  ✦  AureaOS — tecnologia, eleganza e continuità.\x1b[0m\r\n\r\n");
        output
    }
}

fn read_os_name() -> String {
    let release = fs::read_to_string("/etc/os-release").unwrap_or_default();
    release.lines()
        .find_map(|line| line.strip_prefix("PRETTY_NAME="))
        .map(unquote)
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "Linux".into())
}

fn unquote(value: &str) -> String {
    value.trim().trim_matches('"').trim_matches('\'').to_string()
}

fn read_hostname() -> String {
    fs::read_to_string("/etc/hostname")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .or_else(|| std::env::var("HOSTNAME").ok())
        .unwrap_or_else(|| "AureaOS".into())
}

fn read_kernel() -> String {
    // SAFETY: uname writes a fixed-size utsname structure supplied by us.
    let mut name = unsafe { std::mem::zeroed::<libc::utsname>() };
    if unsafe { libc::uname(&mut name) } != 0 {
        return "non disponibile".into();
    }
    // SAFETY: uname guarantees NUL-terminated fields on success.
    unsafe { std::ffi::CStr::from_ptr(name.release.as_ptr()) }
        .to_string_lossy()
        .into_owned()
}

fn read_cpu() -> String {
    let Ok(contents) = fs::read_to_string("/proc/cpuinfo") else {
        return "non disponibile".into();
    };
    contents.lines()
        .find_map(|line| {
            let (key, value) = line.split_once(':')?;
            matches!(key.trim(), "model name" | "Hardware").then(|| value.trim().to_string())
        })
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "non disponibile".into())
}

fn read_memory() -> String {
    let Ok(contents) = fs::read_to_string("/proc/meminfo") else {
        return "non disponibile".into();
    };
    let mut total_kib = None;
    let mut available_kib = None;
    for line in contents.lines() {
        let Some((key, rest)) = line.split_once(':') else { continue; };
        let value = rest.split_whitespace().next().and_then(|value| value.parse::<u64>().ok());
        match key {
            "MemTotal" => total_kib = value,
            "MemAvailable" => available_kib = value,
            _ => {}
        }
    }
    match (total_kib, available_kib) {
        (Some(total), Some(available)) => {
            format!("{:.1} GiB totali / {:.1} GiB disponibili",
                total as f64 / 1_048_576.0, available as f64 / 1_048_576.0)
        }
        _ => "non disponibile".into(),
    }
}

fn read_uptime() -> String {
    let Ok(contents) = fs::read_to_string("/proc/uptime") else {
        return "non disponibile".into();
    };
    let Some(seconds) = contents.split_whitespace().next().and_then(|value| value.parse::<u64>().ok()) else {
        return "non disponibile".into();
    };
    let days = seconds / 86_400;
    let hours = (seconds % 86_400) / 3_600;
    let minutes = (seconds % 3_600) / 60;
    if days > 0 {
        format!("{days}g {hours}h {minutes}m")
    } else if hours > 0 {
        format!("{hours}h {minutes}m")
    } else {
        format!("{minutes}m")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn welcome_card_contains_brand_and_all_system_fields() {
        let summary = SystemSummary {
            os_name: "AureaOS Roma".into(),
            hostname: "lenovo".into(),
            kernel: "6.x".into(),
            uptime: "2h 5m".into(),
            user: "alessandro".into(),
            shell: "bash".into(),
            cpu: "CPU di prova".into(),
            memory: "16 GiB".into(),
            session: "Wayland".into(),
        };
        let rendered = summary.render();
        assert!(rendered.contains("AUREAOS"));
        assert!(rendered.contains("*********"));
        assert!(rendered.contains("AureaOS Roma"));
        assert!(rendered.contains("lenovo"));
        assert!(rendered.contains("6.x"));
        assert!(rendered.contains("2h 5m"));
        assert!(rendered.contains("alessandro"));
        assert!(rendered.contains("bash"));
        assert!(rendered.contains("CPU di prova"));
        assert!(rendered.contains("16 GiB"));
        assert!(rendered.contains("Wayland"));
    }

    #[test]
    fn os_release_unquotes_pretty_name() {
        assert_eq!(unquote("\"Fedora Linux 45 (Workstation Edition)\""), "Fedora Linux 45 (Workstation Edition)");
    }
}
