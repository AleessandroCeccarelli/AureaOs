// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Print Client
// Copyright (C) 2026 Alessandro Ceccarelli

/// The IPP version sent: 2.0, which every CUPS release answers.
pub const VERSION: [u8; 2] = [2, 0];

/// An attribute group delimiter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroupTag(pub u8);

impl GroupTag {
    pub const OPERATION: Self = Self(0x01);
    pub const JOB: Self = Self(0x02);
    pub const END: Self = Self(0x03);
    pub const PRINTER: Self = Self(0x04);
    pub const UNSUPPORTED: Self = Self(0x05);
}

/// How an attribute value is typed on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ValueTag(pub u8);

impl ValueTag {
    pub const INTEGER: Self = Self(0x21);
    pub const BOOLEAN: Self = Self(0x22);
    pub const ENUM: Self = Self(0x23);
    pub const NAME: Self = Self(0x42);
    pub const KEYWORD: Self = Self(0x44);
    pub const URI: Self = Self(0x45);
    pub const CHARSET: Self = Self(0x47);
    pub const LANGUAGE: Self = Self(0x48);
    pub const MIME_TYPE: Self = Self(0x49);
    pub const RANGE: Self = Self(0x33);
    pub const TEXT: Self = Self(0x41);
}

/// The operations this client uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Operation(pub u16);

impl Operation {
    pub const PRINT_JOB: Self = Self(0x0002);
    pub const CANCEL_JOB: Self = Self(0x0008);
    pub const GET_JOB_ATTRIBUTES: Self = Self(0x0009);
    pub const GET_PRINTER_ATTRIBUTES: Self = Self(0x000B);
    pub const CUPS_GET_DEFAULT: Self = Self(0x4001);
    pub const CUPS_GET_PRINTERS: Self = Self(0x4002);
}

/// Status codes below 0x0100 mean the request succeeded (some with a
/// harmless adjustment).
pub const fn is_success(status: u16) -> bool {
    status < 0x0100
}
