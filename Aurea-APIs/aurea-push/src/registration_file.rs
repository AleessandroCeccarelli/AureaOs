// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Push
// Copyright (C) 2026 Alessandro Ceccarelli

//! Text format of the registration file.
//!
//! One line per registration, fields separated by tabs:
//! `token  app  topic  last_message_id  description`. The reader skips lines
//! it cannot understand so a damaged line never loses the others.

use crate::model::{AppId, ConnectorToken, Registration};
use crate::registrations::Registrations;
use crate::topic::is_valid_topic;

const HEADER: &str = "# AureaOS push registrations";

pub fn render_registrations(registrations: &Registrations) -> String {
    let mut out = String::from(HEADER);
    out.push('\n');
    for r in registrations.iter() {
        out.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\n",
            r.token.as_str(),
            r.app.as_str(),
            r.topic,
            r.last_message_id.as_deref().unwrap_or("-"),
            r.description.replace(['\t', '\n', '\r'], " "),
        ));
    }
    out
}

pub fn parse_registrations(text: &str) -> Registrations {
    let mut registrations = Registrations::default();
    for line in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
    {
        let mut fields = line.splitn(5, '\t');
        let (Some(token), Some(app), Some(topic), Some(last), Some(description)) = (
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
        ) else {
            continue;
        };
        let (Some(token), Some(app)) = (ConnectorToken::new(token), AppId::new(app)) else {
            continue;
        };
        if !is_valid_topic(topic) {
            continue;
        }
        registrations.insert(Registration {
            token,
            app,
            description: description.to_owned(),
            topic: topic.to_owned(),
            last_message_id: (last != "-").then(|| last.to_owned()),
        });
    }
    registrations
}
