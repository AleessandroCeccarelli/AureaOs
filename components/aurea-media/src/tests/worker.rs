    use super::{DecodeWorker, DECODE_QUEUE_CAPACITY};
    use crate::{DecodeError, DecodeLimits, ImageFormat};

    fn png_1x1() -> Vec<u8> {
        use image::{DynamicImage, ImageBuffer, Rgba};
        let image = DynamicImage::ImageRgba8(ImageBuffer::from_pixel(
            1,
            1,
            Rgba([90, 80, 70, 255]),
        ));
        let mut encoded = std::io::Cursor::new(Vec::new());
        image.write_to(&mut encoded, image::ImageFormat::Png).unwrap();
        encoded.into_inner()
    }

    #[test]
    fn worker_queue_has_one_waiting_request_by_contract() {
        assert_eq!(DECODE_QUEUE_CAPACITY, 1);
    }

    #[test]
    fn oversized_request_returns_an_input_limit_error_without_queueing() {
        let worker = DecodeWorker::new().unwrap();
        let receiver = worker.try_submit(
            ImageFormat::Png,
            vec![0; 5],
            DecodeLimits::new(4, 16, 256, 1024),
        ).unwrap();

        assert_eq!(receiver.recv().unwrap(), Err(DecodeError::InputTooLarge));
    }

    #[test]
    fn worker_returns_decode_errors_through_the_request_receiver() {
        let worker = DecodeWorker::new().unwrap();
        let receiver = worker.try_submit(
            ImageFormat::Png,
            b"not a PNG".to_vec(),
            DecodeLimits::default(),
        ).unwrap();

        assert_eq!(receiver.recv().unwrap(), Err(DecodeError::InvalidImage));
    }

    #[test]
    fn worker_decodes_owned_input_and_returns_rgba_image() {
        let worker = DecodeWorker::new().unwrap();
        let receiver = worker.try_submit(
            ImageFormat::Png,
            png_1x1(),
            DecodeLimits::default(),
        ).unwrap();

        let decoded = receiver.recv().unwrap().unwrap();
        assert_eq!((decoded.width(), decoded.height()), (1, 1));
        assert_eq!(decoded.pixels(), &[90, 80, 70, 255]);
    }

    #[test]
    fn cloned_worker_handles_share_the_same_service_endpoint() {
        let worker = DecodeWorker::new().unwrap();
        let second_handle = worker.clone();
        let first = worker.try_submit(
            ImageFormat::Png,
            png_1x1(),
            DecodeLimits::default(),
        ).unwrap();
        let second = second_handle.try_submit(
            ImageFormat::Png,
            png_1x1(),
            DecodeLimits::default(),
        );

        assert!(first.recv().unwrap().is_ok());
        // The second submission may be queued or rejected if the single-slot
        // waiting queue is momentarily occupied; either outcome is bounded.
        match second {
            Ok(receiver) => assert!(receiver.recv().unwrap().is_ok()),
            Err(error) => assert_eq!(error, super::DecodeWorkerError::QueueFull),
        }
    }