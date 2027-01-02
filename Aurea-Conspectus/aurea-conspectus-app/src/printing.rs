// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_print_client::{JobId, PrintClient, PrintClientError, PrintRequest, Printer};

/// What the window needs from the print service. The real one is
/// [`PrintClient`]; tests and sandboxes bring their own.
pub trait Printing {
    fn printers(&self) -> Result<Vec<Printer>, PrintClientError>;
    fn submit(&self, request: &PrintRequest, pdf: &[u8]) -> Result<JobId, PrintClientError>;
}

impl Printing for PrintClient {
    fn printers(&self) -> Result<Vec<Printer>, PrintClientError> {
        PrintClient::printers(self)
    }

    fn submit(&self, request: &PrintRequest, pdf: &[u8]) -> Result<JobId, PrintClientError> {
        PrintClient::submit(self, request, pdf)
    }
}
