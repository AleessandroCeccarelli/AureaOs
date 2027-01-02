// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Print Client
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
};

use crate::{
    JobId, JobInfo, PrintClientError, PrintRequest, Printer,
    http::post_ipp,
    ipp::{GroupTag, Operation, RequestBuilder, Response, ValueTag, is_success, parse_response},
    request::valid_printer_name,
};

/// Where CUPS listens for local clients.
pub const SYSTEM_SOCKET: &str = "/run/cups/cups.sock";

/// The largest document one job may carry.
const MAX_DOCUMENT: usize = 512 * 1024 * 1024;

/// IPP `client-error-not-found`: there is no default printer or no such job.
const NOT_FOUND: u16 = 0x0406;

const PRINTER_ATTRIBUTES: [&str; 11] = [
    "printer-name",
    "printer-info",
    "printer-location",
    "printer-state",
    "printer-is-accepting-jobs",
    "sides-supported",
    "media-supported",
    "print-color-mode-supported",
    "printer-type",
    "device-uri",
    "printer-state-reasons",
];

/// A connection to the system print service.
pub struct PrintClient {
    socket: PathBuf,
    user: String,
    next_request: AtomicU32,
}

impl PrintClient {
    /// The client of the running system, acting for the logged-in user.
    pub fn system() -> Self {
        let user = std::env::var("USER").unwrap_or_default();
        Self::at(
            SYSTEM_SOCKET,
            if user.is_empty() { "unknown" } else { &user },
        )
    }

    /// A client for a service at another socket (tests, sandboxes).
    pub fn at(socket: impl AsRef<Path>, user: &str) -> Self {
        Self {
            socket: socket.as_ref().to_owned(),
            user: user.chars().filter(|c| !c.is_control()).take(255).collect(),
            next_request: AtomicU32::new(1),
        }
    }

    fn request(&self, operation: Operation) -> RequestBuilder {
        RequestBuilder::new(operation, self.next_request.fetch_add(1, Ordering::Relaxed))
    }

    fn call(&self, target: &str, body: Option<Vec<u8>>) -> Result<Response, PrintClientError> {
        let body = body.ok_or(PrintClientError::Invalid("a value is too long"))?;
        let answer = post_ipp(&self.socket, target, &body)?;
        parse_response(&answer).ok_or(PrintClientError::Protocol("the IPP answer is malformed"))
    }

    fn checked(&self, target: &str, body: Option<Vec<u8>>) -> Result<Response, PrintClientError> {
        let response = self.call(target, body)?;
        if is_success(response.status) {
            Ok(response)
        } else {
            Err(PrintClientError::Refused(response.status))
        }
    }

    /// Every printer the system knows, the default one marked.
    pub fn printers(&self) -> Result<Vec<Printer>, PrintClientError> {
        let mut builder = self.request(Operation::CUPS_GET_PRINTERS);
        builder.text(ValueTag::NAME, "requesting-user-name", &self.user);
        let mut names = PRINTER_ATTRIBUTES.iter();
        if let Some(first) = names.next() {
            builder.text(ValueTag::KEYWORD, "requested-attributes", first);
        }
        for name in names {
            builder.more_text(ValueTag::KEYWORD, name);
        }
        let response = self.checked("/", builder.finish(&[]))?;
        let default = self.default_printer()?;
        let mut printers: Vec<Printer> = response
            .groups_of(GroupTag::PRINTER)
            .filter_map(Printer::from_group)
            .collect();
        for printer in &mut printers {
            printer.is_default = default.as_deref() == Some(printer.name.as_str());
        }
        Ok(printers)
    }

    /// The name of the system's default printer, if one is set.
    pub fn default_printer(&self) -> Result<Option<String>, PrintClientError> {
        let mut builder = self.request(Operation::CUPS_GET_DEFAULT);
        builder.text(ValueTag::NAME, "requesting-user-name", &self.user);
        builder.text(ValueTag::KEYWORD, "requested-attributes", "printer-name");
        let response = self.call("/", builder.finish(&[]))?;
        if response.status == NOT_FOUND {
            return Ok(None);
        }
        if !is_success(response.status) {
            return Err(PrintClientError::Refused(response.status));
        }
        Ok(response
            .groups_of(GroupTag::PRINTER)
            .find_map(|group| group.text("printer-name").map(str::to_owned)))
    }

    /// Sends a PDF to a printer and returns the job's number.
    pub fn submit(&self, request: &PrintRequest, pdf: &[u8]) -> Result<JobId, PrintClientError> {
        request.validate()?;
        if !pdf.starts_with(b"%PDF-") {
            return Err(PrintClientError::Invalid("the document is not a PDF"));
        }
        if pdf.len() > MAX_DOCUMENT {
            return Err(PrintClientError::TooLarge);
        }
        let mut builder = self.request(Operation::PRINT_JOB);
        builder.text(
            ValueTag::URI,
            "printer-uri",
            &format!("ipp://localhost/printers/{}", request.printer),
        );
        builder.text(ValueTag::NAME, "requesting-user-name", &self.user);
        let job_name: String = request
            .job_name
            .chars()
            .filter(|c| !c.is_control())
            .take(255)
            .collect();
        builder.text(ValueTag::NAME, "job-name", &job_name);
        builder.text(ValueTag::MIME_TYPE, "document-format", "application/pdf");
        builder.group(GroupTag::JOB);
        request.add_job_attributes(&mut builder);
        let target = format!("/printers/{}", request.printer);
        let response = self.checked(&target, builder.finish(pdf))?;
        let id = response
            .groups_of(GroupTag::JOB)
            .find_map(|group| group.integer("job-id"))
            .and_then(|id| u32::try_from(id).ok())
            .ok_or(PrintClientError::Protocol("the answer has no job number"))?;
        Ok(JobId(id))
    }

    /// Where a job is now.
    pub fn job(&self, id: JobId) -> Result<JobInfo, PrintClientError> {
        let mut builder = self.request(Operation::GET_JOB_ATTRIBUTES);
        builder.text(
            ValueTag::URI,
            "job-uri",
            &format!("ipp://localhost/jobs/{}", id.0),
        );
        builder.text(ValueTag::NAME, "requesting-user-name", &self.user);
        let response = self.checked("/", builder.finish(&[]))?;
        let group = response
            .groups_of(GroupTag::JOB)
            .next()
            .ok_or(PrintClientError::Protocol("the answer has no job"))?;
        Ok(JobInfo::from_group(id, group))
    }

    /// Asks the service to cancel a job.
    pub fn cancel(&self, id: JobId) -> Result<(), PrintClientError> {
        let mut builder = self.request(Operation::CANCEL_JOB);
        builder.text(
            ValueTag::URI,
            "job-uri",
            &format!("ipp://localhost/jobs/{}", id.0),
        );
        builder.text(ValueTag::NAME, "requesting-user-name", &self.user);
        self.checked("/", builder.finish(&[])).map(|_| ())
    }

    /// Whether `name` could be a queue of this service.
    pub fn is_valid_name(name: &str) -> bool {
        valid_printer_name(name)
    }
}
