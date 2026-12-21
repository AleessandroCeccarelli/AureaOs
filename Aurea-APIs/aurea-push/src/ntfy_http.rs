// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Push
// Copyright (C) 2026 Alessandro Ceccarelli

//! HTTP streaming transport for ntfy-compatible servers.

use std::io::{BufRead, BufReader};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::backoff::Backoff;
use crate::ntfy::{NtfyEvent, parse_event};
use crate::transport::{PushTransport, Subscription, TransportEvent};

/// ntfy sends a keep-alive about every 45 s; silence for longer means a dead
/// connection.
const SILENCE_LIMIT: Duration = Duration::from_secs(90);

#[derive(Debug, Default, Clone, Copy)]
pub struct NtfyHttpTransport;

struct HttpSubscription {
    stop: Arc<AtomicBool>,
}

impl Subscription for HttpSubscription {
    fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

impl Drop for HttpSubscription {
    fn drop(&mut self) {
        self.stop();
    }
}

impl PushTransport for NtfyHttpTransport {
    fn subscribe(
        &self,
        stream_url: String,
        on_event: Arc<dyn Fn(TransportEvent) + Send + Sync>,
    ) -> Box<dyn Subscription> {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let spawned = std::thread::Builder::new()
            .name("aurea-push-stream".into())
            .spawn(move || run(&stream_url, &flag, &on_event));
        if spawned.is_err() {
            stop.store(true, Ordering::SeqCst);
        }
        Box::new(HttpSubscription { stop })
    }
}

fn run(url: &str, stop: &AtomicBool, on_event: &Arc<dyn Fn(TransportEvent) + Send + Sync>) {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_recv_body(Some(SILENCE_LIMIT))
        .http_status_as_error(true)
        .build()
        .into();
    let mut backoff = Backoff::new();
    let mut resume_from: Option<String> = None;
    while !stop.load(Ordering::SeqCst) {
        let request_url = match &resume_from {
            Some(id) if !url.contains("since=") => format!("{url}?since={id}"),
            _ => url.to_owned(),
        };
        if let Ok(response) = agent.get(&request_url).call() {
            backoff.reset();
            let reader = BufReader::new(response.into_body().into_reader());
            for line in reader.lines() {
                if stop.load(Ordering::SeqCst) {
                    return;
                }
                let Ok(line) = line else { break };
                if let NtfyEvent::Message { id, payload } = parse_event(&line) {
                    resume_from = Some(id.clone());
                    on_event(TransportEvent::Message { id, payload });
                }
            }
        }
        // Sleep in short slices so a stop is honoured promptly.
        let mut remaining = backoff.next_delay();
        while !remaining.is_zero() && !stop.load(Ordering::SeqCst) {
            let slice = remaining.min(Duration::from_millis(250));
            std::thread::sleep(slice);
            remaining -= slice;
        }
    }
}
