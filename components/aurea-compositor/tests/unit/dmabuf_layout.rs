// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Hardware-independent tests for DMA-BUF import metadata validation.

use std::fs::File;

use aurea_compositor::render::dmabuf_layout::{DmabufImportLayout, DmabufLayoutError};
use smithay::backend::allocator::{
    Fourcc, Modifier,
    dmabuf::{Dmabuf, DmabufFlags},
};

fn build_dmabuf(offset: u32, stride: u32) -> Dmabuf {
    let mut builder = Dmabuf::builder(
        (128, 64),
        Fourcc::Argb8888,
        Modifier::Linear,
        DmabufFlags::empty(),
    );
    let fd = File::open("/dev/null").expect("open test fd").into();
    assert!(builder.add_plane(fd, 0, offset, stride));
    builder.build().expect("one-plane DMA-BUF should build")
}

#[test]
fn snapshots_dimensions_format_and_plane_layout() {
    let dmabuf = build_dmabuf(16, 512);
    let layout = DmabufImportLayout::from_dmabuf(&dmabuf).expect("valid layout");
    assert_eq!(layout.width(), 128);
    assert_eq!(layout.height(), 64);
    assert_eq!(layout.format().code, Fourcc::Argb8888);
    assert_eq!(layout.format().modifier, Modifier::Linear);
    assert_eq!(layout.planes().len(), 1);
    assert_eq!(layout.planes()[0].offset, 16);
    assert_eq!(layout.planes()[0].stride, 512);
}

#[test]
fn validates_nv12_chroma_using_subsampled_plane_height() {
    let mut builder = Dmabuf::builder(
        (128, 64),
        Fourcc::Nv12,
        Modifier::Linear,
        DmabufFlags::empty(),
    );
    let luma_fd = File::open("/dev/null").expect("open luma test fd").into();
    let chroma_fd = File::open("/dev/null").expect("open chroma test fd").into();
    assert!(builder.add_plane(luma_fd, 0, 0, 512));
    // Full-height multiplication would overflow u32; the NV12 chroma
    // plane has half the luma height and its addressed range is representable.
    assert!(builder.add_plane(chroma_fd, 1, 0, 67_108_864));
    let dmabuf = builder
        .build()
        .expect("two-plane NV12 DMA-BUF should build");

    let layout =
        DmabufImportLayout::from_dmabuf(&dmabuf).expect("valid subsampled NV12 plane height");
    assert_eq!(layout.planes().len(), 2);
}

#[test]
fn validates_nv12_odd_dimensions_with_rounded_up_chroma_height() {
    let mut builder = Dmabuf::builder(
        (127, 65),
        Fourcc::Nv12,
        Modifier::Linear,
        DmabufFlags::empty(),
    );
    let luma_fd = File::open("/dev/null").expect("open luma test fd").into();
    let chroma_fd = File::open("/dev/null").expect("open chroma test fd").into();
    assert!(builder.add_plane(luma_fd, 0, 0, 512));
    assert!(builder.add_plane(chroma_fd, 1, 0, 256));
    let dmabuf = builder
        .build()
        .expect("odd-dimension two-plane NV12 DMA-BUF should build");

    let layout = DmabufImportLayout::from_dmabuf(&dmabuf)
        .expect("odd dimensions must round chroma extent up, not down");
    assert_eq!(layout.width(), 127);
    assert_eq!(layout.height(), 65);
    assert_eq!(layout.planes().len(), 2);
}

#[test]
fn rejects_zero_plane_stride() {
    let dmabuf = build_dmabuf(0, 0);
    assert_eq!(
        DmabufImportLayout::from_dmabuf(&dmabuf),
        Err(DmabufLayoutError::ZeroStride { plane: 0 })
    );
}

#[test]
fn rejects_plane_layout_overflow() {
    let dmabuf = build_dmabuf(u32::MAX, 1);
    assert_eq!(
        DmabufImportLayout::from_dmabuf(&dmabuf),
        Err(DmabufLayoutError::PlaneLayoutOverflow { plane: 0 })
    );
}
