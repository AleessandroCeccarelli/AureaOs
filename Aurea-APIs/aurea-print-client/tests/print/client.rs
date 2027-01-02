// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Print Client
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_print_client::{
    Connection, JobId, JobState, Orientation, PrintClient, PrintClientError, PrintRequest,
    PrinterState, Scale, Sides,
    ipp::{GroupTag, parse_response},
};

use crate::support::{Reply, Service, http_ok, pdf};

fn client(service: &Service) -> PrintClient {
    PrintClient::at(&service.socket, "ada")
}

fn two_printers() -> Vec<u8> {
    Reply::new(0)
        .group(0x04)
        .text(0x42, "printer-name", "office")
        .text(0x41, "printer-info", "Ufficio piano 1")
        .text(0x41, "printer-location", "Corridoio")
        .enumeration("printer-state", 3)
        .boolean("printer-is-accepting-jobs", true)
        .text(0x44, "sides-supported", "one-sided")
        .text(0x44, "", "two-sided-long-edge")
        .text(0x44, "media-supported", "iso_a4_210x297mm")
        .text(0x44, "", "na_letter_8.5x11in")
        .text(0x44, "print-color-mode-supported", "color")
        .group(0x04)
        .text(0x42, "printer-name", "lab")
        .enumeration("printer-state", 5)
        .boolean("printer-is-accepting-jobs", false)
        .text(0x44, "sides-supported", "one-sided")
        .build()
}

fn default_is(name: &str) -> Vec<u8> {
    Reply::new(0)
        .group(0x04)
        .text(0x42, "printer-name", name)
        .build()
}

#[test]
fn printers_are_listed_with_their_abilities_and_the_default_is_marked() {
    let service = Service::start(vec![http_ok(&two_printers()), http_ok(&default_is("lab"))]);
    let printers = client(&service).printers().unwrap();
    let seen = service.finish();

    assert_eq!(printers.len(), 2);
    let office = &printers[0];
    assert_eq!(office.name, "office");
    assert_eq!(office.display_name(), "Ufficio piano 1");
    assert_eq!(office.location, "Corridoio");
    assert_eq!(office.state, PrinterState::Idle);
    assert!(office.accepting_jobs && office.color && office.two_sided);
    assert!(!office.is_default);
    assert_eq!(office.media, ["iso_a4_210x297mm", "na_letter_8.5x11in"]);

    let lab = &printers[1];
    assert_eq!(lab.display_name(), "lab");
    assert_eq!(lab.state, PrinterState::Stopped);
    assert!(!lab.accepting_jobs && !lab.color && !lab.two_sided);
    assert!(lab.is_default);

    // The first request asked the service for the printer list as the user.
    let asked = parse_response(&seen[0].body).unwrap();
    assert_eq!(asked.status, 0x4002);
    assert_eq!(asked.groups[0].text("requesting-user-name"), Some("ada"));
    assert_eq!(asked.groups[0].texts("requested-attributes").len(), 11);
}

#[test]
fn no_default_printer_is_not_an_error() {
    let service = Service::start(vec![http_ok(&Reply::new(0x0406).build())]);
    assert_eq!(client(&service).default_printer().unwrap(), None);
    service.finish();
}

#[test]
fn a_print_job_carries_the_options_and_the_document() {
    let reply = Reply::new(0).group(0x02).integer("job-id", 42).build();
    let service = Service::start(vec![http_ok(&reply)]);
    let mut request = PrintRequest::new("office", "Relazione.pdf");
    request.copies = 2;
    request.sides = Sides::TwoSidedLongEdge;
    request.orientation = Orientation::Landscape;
    request.media = Some("iso_a4_210x297mm".into());
    request.page_ranges = vec![(1, 2), (5, 9)];
    request.collate = false;
    request.scale = Scale::Percent(80);
    let document = pdf();
    let id = client(&service).submit(&request, &document).unwrap();
    let seen = service.finish();
    assert_eq!(id, JobId(42));

    assert_eq!(seen[0].target, "/printers/office");
    let body = &seen[0].body;
    assert!(body.ends_with(&document), "the PDF follows the attributes");
    let asked = parse_response(body).unwrap();
    assert_eq!(asked.status, 0x0002);
    let operation = &asked.groups[0];
    assert_eq!(
        operation.text("printer-uri"),
        Some("ipp://localhost/printers/office")
    );
    assert_eq!(operation.text("job-name"), Some("Relazione.pdf"));
    assert_eq!(operation.text("document-format"), Some("application/pdf"));
    let job = asked.groups_of(GroupTag::JOB).next().unwrap();
    assert_eq!(job.integer("copies"), Some(2));
    assert_eq!(job.text("sides"), Some("two-sided-long-edge"));
    assert_eq!(job.integer("orientation-requested"), Some(4));
    assert_eq!(job.text("media"), Some("iso_a4_210x297mm"));
    assert_eq!(
        job.text("multiple-document-handling"),
        Some("separate-documents-uncollated-copies")
    );
    assert_eq!(job.get("page-ranges").unwrap().values.len(), 2);
    assert_eq!(job.integer("scaling"), Some(80));
}

#[test]
fn invalid_requests_never_reach_the_service() {
    let nobody = PrintClient::at("/nonexistent/socket", "ada");
    let good = PrintRequest::new("office", "x");
    let bad = |edit: &dyn Fn(&mut PrintRequest)| {
        let mut request = good.clone();
        edit(&mut request);
        matches!(
            nobody.submit(&request, &pdf()),
            Err(PrintClientError::Invalid(_))
        )
    };
    assert!(bad(&|r| r.printer = "two words".into()));
    assert!(bad(&|r| r.copies = 0));
    assert!(bad(&|r| r.copies = 1000));
    assert!(bad(&|r| r.scale = Scale::Percent(5)));
    assert!(bad(&|r| r.scale = Scale::Percent(401)));
    assert!(bad(&|r| r.page_ranges = vec![(0, 3)]));
    assert!(bad(&|r| r.page_ranges = vec![(4, 3)]));
    assert!(bad(&|r| r.media = Some("a\r\nb".into())));
    assert!(matches!(
        nobody.submit(&good, b"not a pdf"),
        Err(PrintClientError::Invalid(_))
    ));
}

#[test]
fn a_missing_service_is_reported_as_unavailable() {
    let nobody = PrintClient::at("/nonexistent/socket", "ada");
    assert!(matches!(
        nobody.printers(),
        Err(PrintClientError::Unavailable(_))
    ));
}

#[test]
fn a_refusal_carries_the_ipp_status() {
    let service = Service::start(vec![http_ok(&Reply::new(0x0400).build())]);
    let result = client(&service).submit(&PrintRequest::new("office", "x"), &pdf());
    assert!(matches!(result, Err(PrintClientError::Refused(0x0400))));
    service.finish();
}

#[test]
fn a_job_can_be_followed_and_cancelled() {
    let state = Reply::new(0)
        .group(0x02)
        .enumeration("job-state", 9)
        .text(0x44, "job-state-reasons", "job-completed-successfully")
        .build();
    let service = Service::start(vec![http_ok(&state), http_ok(&Reply::new(0).build())]);
    let info = client(&service).job(JobId(7)).unwrap();
    assert_eq!(info.state, JobState::Completed);
    assert!(info.state.is_finished());
    assert_eq!(info.reasons, ["job-completed-successfully"]);
    client(&service).cancel(JobId(7)).unwrap();
    let seen = service.finish();
    let asked = parse_response(&seen[0].body).unwrap();
    assert_eq!(
        asked.groups[0].text("job-uri"),
        Some("ipp://localhost/jobs/7")
    );
    assert_eq!(parse_response(&seen[1].body).unwrap().status, 0x0008);
}

#[test]
fn chunked_answers_are_understood() {
    let ipp = two_printers();
    let (first, second) = ipp.split_at(10);
    let mut http = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n".to_vec();
    for chunk in [first, second] {
        http.extend_from_slice(format!("{:x}\r\n", chunk.len()).as_bytes());
        http.extend_from_slice(chunk);
        http.extend_from_slice(b"\r\n");
    }
    http.extend_from_slice(b"0\r\n\r\n");
    let service = Service::start(vec![http, http_ok(&default_is("office"))]);
    let printers = client(&service).printers().unwrap();
    assert_eq!(printers.len(), 2);
    service.finish();
}

#[test]
fn bad_http_answers_are_protocol_errors() {
    for answer in [
        b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\n\r\n".to_vec(),
        b"HTTP/1.1 200 OK\r\nContent-Length: 500\r\n\r\nshort".to_vec(),
        b"garbage without headers".to_vec(),
        b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\nnope".to_vec(),
    ] {
        let service = Service::start(vec![answer]);
        let result = client(&service).printers();
        assert!(
            matches!(result, Err(PrintClientError::Protocol(_))),
            "{result:?}"
        );
        service.finish();
    }
}

fn network_printers() -> Vec<u8> {
    Reply::new(0)
        .group(0x04)
        .text(0x42, "printer-name", "usb-one")
        .text(0x45, "device-uri", "usb://Acme/One")
        .group(0x04)
        .text(0x42, "printer-name", "hall")
        .text(0x45, "device-uri", "ipps://printer.local:631/ipp/print")
        .text(0x44, "printer-state-reasons", "offline-report")
        .group(0x04)
        .text(0x42, "printer-name", "shared")
        .text(0x45, "device-uri", "implicitclass://shared/")
        .enumeration("printer-type", 0x2 | 0x4)
        .text(0x44, "printer-state-reasons", "none")
        .group(0x04)
        .text(0x42, "printer-name", "plain")
        .build()
}

#[test]
fn network_printers_and_offline_ones_are_recognised() {
    let service = Service::start(vec![
        http_ok(&network_printers()),
        http_ok(&default_is("hall")),
    ]);
    let printers = client(&service).printers().unwrap();
    service.finish();

    let by_name = |name: &str| printers.iter().find(|p| p.name == name).unwrap();
    assert_eq!(by_name("usb-one").connection, Connection::Local);
    assert!(!by_name("usb-one").offline);
    assert_eq!(by_name("hall").connection, Connection::Network);
    assert!(by_name("hall").offline);
    assert_eq!(by_name("shared").connection, Connection::Network);
    assert!(!by_name("shared").offline);
    assert_eq!(by_name("plain").connection, Connection::Unknown);
}
