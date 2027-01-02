// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Print Client
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_print_client::ipp::{
    GroupTag, Operation, RequestBuilder, Value, ValueTag, is_success, parse_response,
};

use crate::support::Reply;

#[test]
fn a_request_carries_charset_and_language_first() {
    let body = RequestBuilder::new(Operation::CUPS_GET_PRINTERS, 7)
        .finish(&[])
        .unwrap();
    // A request has the same layout as a response: version, code, id, groups.
    let parsed = parse_response(&body).unwrap();
    assert_eq!(parsed.status, Operation::CUPS_GET_PRINTERS.0);
    assert_eq!(parsed.request_id, 7);
    let group = &parsed.groups[0];
    assert_eq!(group.tag, GroupTag::OPERATION.0);
    assert_eq!(group.text("attributes-charset"), Some("utf-8"));
    assert_eq!(group.text("attributes-natural-language"), Some("en"));
}

#[test]
fn values_keep_their_types_and_extra_values_join_the_attribute() {
    let mut builder = RequestBuilder::new(Operation::PRINT_JOB, 1);
    builder.group(GroupTag::JOB);
    builder.integer("copies", 3);
    builder.boolean("flag", true);
    builder.range("page-ranges", 1, 2);
    builder.range("", 5, 9);
    builder.text(ValueTag::KEYWORD, "media", "iso_a4_210x297mm");
    let parsed = parse_response(&builder.finish(b"DOC").unwrap()).unwrap();
    let job = &parsed.groups[1];
    assert_eq!(job.integer("copies"), Some(3));
    assert_eq!(job.boolean("flag"), Some(true));
    assert_eq!(
        job.get("page-ranges").unwrap().values,
        vec![Value::Range(1, 2), Value::Range(5, 9)]
    );
    assert_eq!(job.text("media"), Some("iso_a4_210x297mm"));
}

#[test]
fn a_value_too_long_for_the_wire_is_refused_when_finishing() {
    let mut builder = RequestBuilder::new(Operation::PRINT_JOB, 1);
    builder.text(ValueTag::NAME, "job-name", &"x".repeat(70_000));
    assert!(builder.finish(&[]).is_none());
}

#[test]
fn a_response_is_read_with_its_groups() {
    let bytes = Reply::new(0)
        .group(0x04)
        .text(0x42, "printer-name", "office")
        .enumeration("printer-state", 3)
        .group(0x04)
        .text(0x42, "printer-name", "lab")
        .build();
    let response = parse_response(&bytes).unwrap();
    assert!(is_success(response.status));
    let names: Vec<_> = response
        .groups_of(GroupTag::PRINTER)
        .filter_map(|group| group.text("printer-name"))
        .collect();
    assert_eq!(names, ["office", "lab"]);
}

#[test]
fn malformed_responses_are_refused_instead_of_panicking() {
    let good = Reply::new(0)
        .group(0x04)
        .text(0x42, "printer-name", "office")
        .build();
    // Every truncation is refused.
    for length in 0..good.len() {
        assert!(parse_response(&good[..length]).is_none(), "cut at {length}");
    }
    // An attribute before any group.
    let mut orphan = vec![2, 0, 0, 0, 0, 0, 0, 1];
    orphan.extend_from_slice(&[0x44, 0, 1, b'a', 0, 1, b'b', 0x03]);
    assert!(parse_response(&orphan).is_none());
    // A length that runs past the end.
    let mut long = vec![2, 0, 0, 0, 0, 0, 0, 1, 0x04, 0x44, 0xFF, 0xFF];
    long.push(0x03);
    assert!(parse_response(&long).is_none());
    // An extra value with nothing to extend.
    let mut extra = vec![2, 0, 0, 0, 0, 0, 0, 1, 0x04];
    extra.extend_from_slice(&[0x44, 0, 0, 0, 1, b'b', 0x03]);
    assert!(parse_response(&extra).is_none());
}

#[test]
fn only_statuses_below_0x0100_are_successes() {
    assert!(is_success(0x0000));
    assert!(is_success(0x0001));
    assert!(!is_success(0x0400));
    assert!(!is_success(0x0500));
}
