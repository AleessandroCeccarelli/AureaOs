// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Renderer-neutral validated DMA-BUF metadata.

use std::{error::Error, fmt, os::fd::BorrowedFd};

use smithay::backend::allocator::{
    Buffer, Fourcc,
    dmabuf::{Dmabuf, MAX_PLANES},
};

/// Layout metadata for one DMA-BUF memory plane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DmabufPlaneLayout {
    /// Byte offset of this plane in its DMA-BUF allocation.
    pub offset: u32,
    /// Number of bytes between adjacent rows in this plane.
    pub stride: u32,
}

/// Immutable metadata snapshot for importing a client DMA-BUF.
///
/// The snapshot deliberately does not duplicate file descriptors. The
/// originating Dmabuf must remain alive while an importer consumes its
/// borrowed plane handles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DmabufImportLayout {
    width: u32,
    height: u32,
    format: smithay::backend::allocator::Format,
    /// Strong owner for every plane FD used by a renderer import operation.
    /// Cloning this layout keeps the client buffer alive across asynchronous GPU work.
    dmabuf: Dmabuf,
    planes: Vec<DmabufPlaneLayout>,
    y_inverted: bool,
}

/// Errors found while validating DMA-BUF metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DmabufLayoutError {
    /// DMA-BUF dimensions must be positive.
    InvalidDimensions { width: i32, height: i32 },
    /// A DMA-BUF must contain between one and MAX_PLANES memory planes.
    InvalidPlaneCount { count: usize },
    /// A memory plane cannot have a zero row stride.
    ZeroStride { plane: usize },
    /// Plane offset plus stride overflowed.
    PlaneLayoutOverflow { plane: usize },
}

impl fmt::Display for DmabufLayoutError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDimensions { width, height } => {
                write!(formatter, "Invalid DMA-BUF dimensions: {width}x{height}")
            }
            Self::InvalidPlaneCount { count } => {
                write!(formatter, "Unsupported DMA-BUF memory-plane count: {count}")
            }
            Self::ZeroStride { plane } => {
                write!(formatter, "DMA-BUF memory plane {plane} has a zero stride")
            }
            Self::PlaneLayoutOverflow { plane } => {
                write!(formatter, "DMA-BUF memory plane {plane} layout overflows")
            }
        }
    }
}

impl Error for DmabufLayoutError {}

/// Returns the vertical extent of one memory plane for formats with
/// vertically subsampled chroma. Unknown/packed formats conservatively use
/// the full image height; the renderer's real import remains authoritative.
fn plane_height(format: Fourcc, plane: usize, image_height: u32) -> u32 {
    let divisor = match format {
        Fourcc::Nv12
        | Fourcc::Nv15
        | Fourcc::Nv21
        | Fourcc::P010
        | Fourcc::P012
        | Fourcc::P016
        | Fourcc::Yuv420
        | Fourcc::Yuv420_8bit
        | Fourcc::Yuv420_10bit
        | Fourcc::Yvu420
            if plane > 0 =>
        {
            2
        }
        Fourcc::Yuv410 | Fourcc::Yvu410 if plane > 0 => 4,
        _ => 1,
    };

    image_height.div_ceil(divisor)
}

impl DmabufImportLayout {
    /// Validates and snapshots dimensions, format, modifier and per-plane layout.
    pub fn from_dmabuf(dmabuf: &Dmabuf) -> Result<Self, DmabufLayoutError> {
        let size = dmabuf.size();
        if size.w <= 0 || size.h <= 0 {
            return Err(DmabufLayoutError::InvalidDimensions {
                width: size.w,
                height: size.h,
            });
        }

        let offsets = dmabuf.offsets().collect::<Vec<_>>();
        let strides = dmabuf.strides().collect::<Vec<_>>();
        let handle_count = dmabuf.handles().count();
        let plane_count = dmabuf.num_planes();

        if plane_count == 0
            || plane_count > MAX_PLANES
            || offsets.len() != plane_count
            || strides.len() != plane_count
            || handle_count != plane_count
        {
            return Err(DmabufLayoutError::InvalidPlaneCount { count: plane_count });
        }

        let mut planes = Vec::with_capacity(plane_count);
        for (index, (offset, stride)) in offsets.into_iter().zip(strides).enumerate() {
            if stride == 0 {
                return Err(DmabufLayoutError::ZeroStride { plane: index });
            }
            // Validate the full addressed byte range for this memory plane.
            // Chroma planes in 4:2:0 and 4:1:0 formats have fewer rows than
            // the luma plane; treating every plane as full-height can reject
            // valid large video allocations due to a false u32 overflow.
            let plane_height = plane_height(dmabuf.format().code, index, size.h as u32);
            let addressed_bytes = stride
                .checked_mul(plane_height)
                .and_then(|bytes| offset.checked_add(bytes))
                .ok_or(DmabufLayoutError::PlaneLayoutOverflow { plane: index })?;
            if addressed_bytes <= offset {
                return Err(DmabufLayoutError::PlaneLayoutOverflow { plane: index });
            }
            planes.push(DmabufPlaneLayout { offset, stride });
        }

        Ok(Self {
            width: size.w as u32,
            height: size.h as u32,
            format: dmabuf.format(),
            dmabuf: dmabuf.clone(),
            planes,
            y_inverted: dmabuf.y_inverted(),
        })
    }

    /// Buffer width in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }
    /// Buffer height in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }
    /// DRM FourCC and modifier pair.
    pub fn format(&self) -> smithay::backend::allocator::Format {
        self.format
    }
    /// Strong reference to the original client buffer and its borrowed plane handles.
    /// Keep this owner alive until every renderer operation using an imported plane completes.
    pub fn dmabuf(&self) -> &Dmabuf {
        &self.dmabuf
    }
    /// Borrowed file descriptors in the same order as [`Self::planes`].
    ///
    /// These descriptors must never be closed or transferred directly to a graphics API:
    /// the importer must duplicate each descriptor before passing ownership to
    /// the renderer's external-memory import API.
    pub fn plane_handles(&self) -> impl Iterator<Item = BorrowedFd<'_>> + '_ {
        self.dmabuf.handles()
    }
    /// Per-plane offsets and row strides in plane-index order.
    pub fn planes(&self) -> &[DmabufPlaneLayout] {
        &self.planes
    }
    /// Whether the buffer content is vertically inverted.
    pub fn y_inverted(&self) -> bool {
        self.y_inverted
    }
}


#[cfg(test)]
mod tests {
    use super::plane_height;
    use smithay::backend::allocator::Fourcc;

    #[test]
    fn q410_uses_full_height_for_every_plane() {
        assert_eq!(plane_height(Fourcc::Q410, 1, 65), 65);
        assert_eq!(plane_height(Fourcc::Q410, 2, 65), 65);
    }

    #[test]
    fn yuv410_chroma_planes_round_up_to_quarter_height() {
        assert_eq!(plane_height(Fourcc::Yuv410, 1, 65), 17);
        assert_eq!(plane_height(Fourcc::Yuv410, 2, 65), 17);
    }
}
