// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Read-only EDID capability declarations.
//!
//! This parser deliberately does not produce effective link or pipeline
//! capabilities. It preserves valid base-block declarations and independently
//! diagnoses extension blocks. Unknown extension formats remain opaque.

const BLOCK_SIZE: usize = 128;
const HEADER: [u8; 8] = [0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdidCapabilityError {
    TruncatedBaseBlock,
    InvalidHeader,
    InvalidBaseChecksum,
    TruncatedExtensions { declared: u8, available: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdidExtensionDiagnostic {
    InvalidChecksum { block_index: u8 },
    UnsupportedExtension { block_index: u8, tag: u8 },
    UnsupportedCtaRevision { block_index: u8, revision: u8 },
    MalformedCtaDataBlock { block_index: u8 },
    MalformedCtaDataBlockCollection { block_index: u8 },
    DisplayIdPayloadNotDecoded { block_index: u8, revision: u8 },
}

/// Chromaticity coordinates are encoded as EDID 1.4 ten-bit fractions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EdidChromaticity {
    pub red: (u16, u16),
    pub green: (u16, u16),
    pub blue: (u16, u16),
    pub white: (u16, u16),
}

/// Optional luminance preference values from a CTA HDR static metadata block.
/// These are sink preferences, not measured panel limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EdidHdrLuminancePreferences {
    pub desired_max_luminance_code: Option<u8>,
    pub desired_max_frame_average_luminance_code: Option<u8>,
    pub desired_min_luminance_code: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EdidHdrStaticMetadata {
    /// CTA EOTF bit field. Bit 2 is PQ; bit 3 is HLG.
    pub eotf_flags: u8,
    /// CTA static metadata descriptor bit field. Bit 0 is Type 1.
    pub descriptor_flags: u8,
    pub luminance: EdidHdrLuminancePreferences,
}

impl EdidHdrStaticMetadata {
    pub const fn pq_supported(self) -> bool {
        self.eotf_flags & (1 << 2) != 0
    }
    pub const fn hlg_supported(self) -> bool {
        self.eotf_flags & (1 << 3) != 0
    }
    pub const fn static_metadata_type_1_supported(self) -> bool {
        self.descriptor_flags & 1 != 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EdidCapabilities {
    pub physical_size_mm: Option<(u16, u16)>,
    pub maximum_bits_per_color: Option<u8>,
    pub chromaticity: Option<EdidChromaticity>,
    pub hdr_static_metadata: Option<EdidHdrStaticMetadata>,
    pub valid_extension_blocks: Vec<u8>,
    pub diagnostics: Vec<EdidExtensionDiagnostic>,
    pub declared_extension_count: u8,
}

fn checksum_valid(block: &[u8]) -> bool {
    block.iter().fold(0_u8, |sum, byte| sum.wrapping_add(*byte)) == 0
}

fn chromaticity(bytes: &[u8]) -> EdidChromaticity {
    let low = bytes[25];
    let coordinate = |high: usize, shift: u8| -> u16 {
        (u16::from(bytes[high]) << 2) | u16::from((low >> shift) & 0x03)
    };
    EdidChromaticity {
        red: (coordinate(27, 6), coordinate(28, 4)),
        green: (coordinate(29, 2), coordinate(30, 0)),
        blue: (coordinate(31, 6), coordinate(32, 4)),
        white: (coordinate(33, 2), coordinate(34, 0)),
    }
}

fn merge_hdr(target: &mut Option<EdidHdrStaticMetadata>, value: EdidHdrStaticMetadata) {
    match target {
        Some(existing) => {
            existing.eotf_flags |= value.eotf_flags;
            existing.descriptor_flags |= value.descriptor_flags;
            if existing.luminance.desired_max_luminance_code.is_none() {
                existing.luminance.desired_max_luminance_code =
                    value.luminance.desired_max_luminance_code;
            }
            if existing
                .luminance
                .desired_max_frame_average_luminance_code
                .is_none()
            {
                existing.luminance.desired_max_frame_average_luminance_code =
                    value.luminance.desired_max_frame_average_luminance_code;
            }
            if existing.luminance.desired_min_luminance_code.is_none() {
                existing.luminance.desired_min_luminance_code =
                    value.luminance.desired_min_luminance_code;
            }
        }
        None => *target = Some(value),
    }
}

fn parse_cta_block(block: &[u8], block_index: u8, capabilities: &mut EdidCapabilities) {
    let revision = block[1];
    if !(3..=4).contains(&revision) {
        capabilities
            .diagnostics
            .push(EdidExtensionDiagnostic::UnsupportedCtaRevision {
                block_index,
                revision,
            });
        return;
    }

    let data_end = match block[2] {
        0 => 4,
        offset if (4..=127).contains(&offset) => usize::from(offset),
        _ => {
            capabilities
                .diagnostics
                .push(EdidExtensionDiagnostic::MalformedCtaDataBlockCollection { block_index });
            return;
        }
    };

    let mut cursor = 4;
    while cursor < data_end {
        let header = block[cursor];
        let tag = header >> 5;
        let length = usize::from(header & 0x1f);
        let end = match cursor.checked_add(1 + length) {
            Some(end) if end <= data_end => end,
            _ => {
                capabilities
                    .diagnostics
                    .push(EdidExtensionDiagnostic::MalformedCtaDataBlock { block_index });
                return;
            }
        };
        let payload = &block[cursor + 1..end];

        // Extended Data Block, extended tag 0x06: HDR Static Metadata.
        if tag == 7 && payload.first() == Some(&0x06) {
            if payload.len() < 3 {
                capabilities
                    .diagnostics
                    .push(EdidExtensionDiagnostic::MalformedCtaDataBlock { block_index });
            } else {
                let optional =
                    |index: usize| payload.get(index).copied().filter(|value| *value != 0);
                merge_hdr(
                    &mut capabilities.hdr_static_metadata,
                    EdidHdrStaticMetadata {
                        eotf_flags: payload[1] & 0x3f,
                        descriptor_flags: payload[2],
                        luminance: EdidHdrLuminancePreferences {
                            desired_max_luminance_code: optional(3),
                            desired_max_frame_average_luminance_code: optional(4),
                            desired_min_luminance_code: optional(5),
                        },
                    },
                );
            }
        }
        cursor = end;
    }
}

/// Parses an EDID 1.x blob into monitor-declared capabilities.
///
/// The base block must be valid. Extension blocks are independently checked:
/// invalid or unknown extensions are diagnosed and skipped, while valid
/// declarations from other blocks remain available. The complete declared
/// extension set must be present; trailing bytes are ignored.
pub fn parse_edid_capabilities(bytes: &[u8]) -> Result<EdidCapabilities, EdidCapabilityError> {
    if bytes.len() < BLOCK_SIZE {
        return Err(EdidCapabilityError::TruncatedBaseBlock);
    }
    if bytes[..8] != HEADER {
        return Err(EdidCapabilityError::InvalidHeader);
    }
    if !checksum_valid(&bytes[..BLOCK_SIZE]) {
        return Err(EdidCapabilityError::InvalidBaseChecksum);
    }

    let declared = bytes[126];
    let required = (usize::from(declared) + 1) * BLOCK_SIZE;
    if bytes.len() < required {
        return Err(EdidCapabilityError::TruncatedExtensions {
            declared,
            available: bytes.len().saturating_sub(BLOCK_SIZE) / BLOCK_SIZE,
        });
    }

    let width_cm = bytes[21];
    let height_cm = bytes[22];
    let depth_code = (bytes[20] >> 4) & 0x07;
    let is_digital_edid_14 = bytes[18] == 1 && bytes[19] >= 4 && bytes[20] & 0x80 != 0;
    let maximum_bits_per_color = if is_digital_edid_14 {
        match depth_code {
            1..=6 => Some(5 + depth_code),
            _ => None,
        }
    } else {
        None
    };

    let mut capabilities = EdidCapabilities {
        physical_size_mm: (width_cm != 0 && height_cm != 0)
            .then_some((u16::from(width_cm) * 10, u16::from(height_cm) * 10)),
        maximum_bits_per_color,
        chromaticity: Some(chromaticity(&bytes[..BLOCK_SIZE])),
        declared_extension_count: declared,
        ..EdidCapabilities::default()
    };

    for index in 1..=declared {
        let start = usize::from(index) * BLOCK_SIZE;
        let block = &bytes[start..start + BLOCK_SIZE];
        if !checksum_valid(block) {
            capabilities
                .diagnostics
                .push(EdidExtensionDiagnostic::InvalidChecksum { block_index: index });
            continue;
        }

        match block[0] {
            0x02 => parse_cta_block(block, index, &mut capabilities),
            0x70 => {
                // DisplayID payload parsing is deliberately deferred. Keep the
                // valid block visible without guessing revision-specific fields.
                capabilities.valid_extension_blocks.push(index);
                capabilities.diagnostics.push(
                    EdidExtensionDiagnostic::DisplayIdPayloadNotDecoded {
                        block_index: index,
                        revision: block[1],
                    },
                );
            }
            tag => {
                capabilities
                    .diagnostics
                    .push(EdidExtensionDiagnostic::UnsupportedExtension {
                        block_index: index,
                        tag,
                    });
            }
        }
        if block[0] == 0x02 {
            capabilities.valid_extension_blocks.push(index);
        }
    }

    Ok(capabilities)
}
