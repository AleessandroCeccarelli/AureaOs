use super::{CaptureFrame, CapturePixelFormat, CaptureTimestamp};
use crate::CaptureFrameError;

#[test]
fn constructs_tightly_packed_rgba_and_bgra_frames() {
    for format in [CapturePixelFormat::Rgba8, CapturePixelFormat::Bgra8] {
        let frame = CaptureFrame::new(
            2,
            1,
            8,
            format,
            CaptureTimestamp::from_nanos(123),
            vec![1, 2, 3, 4, 5, 6, 7, 8],
        )
        .unwrap();

        assert_eq!(frame.width(), 2);
        assert_eq!(frame.height(), 1);
        assert_eq!(frame.stride(), 8);
        assert_eq!(frame.format(), format);
        assert_eq!(frame.timestamp().as_nanos(), 123);
        assert_eq!(frame.byte_len(), 8);
    }
}

#[test]
fn rejects_zero_width_and_zero_height() {
    assert_eq!(
        CaptureFrame::new(
            0,
            1,
            4,
            CapturePixelFormat::Rgba8,
            CaptureTimestamp::from_nanos(1),
            vec![0; 4]
        ),
        Err(CaptureFrameError::InvalidDimensions)
    );
    assert_eq!(
        CaptureFrame::new(
            1,
            0,
            4,
            CapturePixelFormat::Rgba8,
            CaptureTimestamp::from_nanos(1),
            vec![]
        ),
        Err(CaptureFrameError::InvalidDimensions)
    );
}

#[test]
fn rejects_stride_smaller_than_one_row_of_pixels() {
    assert_eq!(
        CaptureFrame::new(
            2,
            1,
            7,
            CapturePixelFormat::Rgba8,
            CaptureTimestamp::from_nanos(1),
            vec![0; 7]
        ),
        Err(CaptureFrameError::InvalidStride)
    );
}

#[test]
fn rejects_buffers_that_do_not_match_stride_times_height() {
    assert_eq!(
        CaptureFrame::new(
            2,
            2,
            8,
            CapturePixelFormat::Rgba8,
            CaptureTimestamp::from_nanos(1),
            vec![0; 15]
        ),
        Err(CaptureFrameError::InvalidBufferLength)
    );
    assert_eq!(
        CaptureFrame::new(
            2,
            2,
            12,
            CapturePixelFormat::Rgba8,
            CaptureTimestamp::from_nanos(1),
            vec![0; 16]
        ),
        Err(CaptureFrameError::InvalidBufferLength)
    );
}

#[test]
fn accepts_explicit_row_padding_when_buffer_length_matches() {
    let frame = CaptureFrame::new(
        1,
        2,
        8,
        CapturePixelFormat::Rgba8,
        CaptureTimestamp::from_nanos(2),
        vec![0; 16],
    )
    .unwrap();

    assert_eq!(frame.stride(), 8);
    assert_eq!(frame.byte_len(), 16);
}

#[test]
fn rejects_dimension_and_buffer_size_arithmetic_overflow() {
    assert_eq!(
        CaptureFrame::new(
            u32::MAX,
            u32::MAX,
            usize::MAX,
            CapturePixelFormat::Rgba8,
            CaptureTimestamp::from_nanos(3),
            Vec::new(),
        ),
        Err(CaptureFrameError::SizeOverflow)
    );
}
