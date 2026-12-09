// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal VT Adapter
// Copyright (C) 2026 Alessandro Ceccarelli

//! Stable Aurea-owned actions emitted by the VT protocol parser.

/// A parsed VT operation, independent of any screen model or renderer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VtAction {
    /// Printable Unicode scalar value.
    Print(char),
    /// C0/C1 control operation delivered by the parser.
    Execute(u8),
    /// CSI sequence with grouped subparameters and final byte.
    Csi {
        params: Vec<Vec<u16>>,
        intermediates: Vec<u8>,
        ignore: bool,
        action: char,
    },
    /// ESC sequence.
    Escape {
        intermediates: Vec<u8>,
        ignore: bool,
        byte: u8,
    },
    /// Start of a DCS string.
    DcsStart {
        params: Vec<Vec<u16>>,
        intermediates: Vec<u8>,
        ignore: bool,
        action: char,
    },
    /// Payload byte inside a DCS string.
    DcsPut(u8),
    /// End of a DCS string.
    DcsEnd,
    /// OSC command and its raw parameters.
    Osc {
        params: Vec<Vec<u8>>,
        bell_terminated: bool,
    },
}
