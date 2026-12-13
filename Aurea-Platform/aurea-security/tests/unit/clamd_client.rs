use super::*;
    use std::sync::Arc;

    #[test]
    fn read_reply_rejects_eof_without_protocol_terminator() {
        let (mut reader, mut writer) = UnixStream::pair().expect("socket pair");
        writer
            .write_all(b"stream: OK")
            .expect("write truncated reply");
        drop(writer);

        let error = read_reply(
            &mut reader,
            &AtomicBool::new(false),
            Instant::now() + Duration::from_secs(1),
        )
        .expect_err("unterminated reply must fail");

        assert!(matches!(
            error,
            ClamdClientError::Protocol(ClamdProtocolError::MissingTerminator)
        ));
    }

    #[test]
    fn read_reply_accepts_the_exact_protocol_size_limit() {
        let (mut reader, mut writer) = UnixStream::pair().expect("socket pair");
        let expected = vec![b'x'; MAX_REPLY_BYTES];
        writer.write_all(&expected).expect("write bounded reply");
        writer.write_all(&[0]).expect("write terminator");
        drop(writer);

        let reply = read_reply(
            &mut reader,
            &AtomicBool::new(false),
            Instant::now() + Duration::from_secs(1),
        )
        .expect("reply at the limit is validly framed");

        assert_eq!(reply, expected);
    }

    #[test]
    fn read_reply_rejects_a_reply_one_byte_over_the_limit() {
        let (mut reader, mut writer) = UnixStream::pair().expect("socket pair");
        writer
            .write_all(&vec![b'x'; MAX_REPLY_BYTES + 1])
            .expect("write oversized reply");
        writer.write_all(&[0]).expect("write terminator");
        drop(writer);

        let error = read_reply(
            &mut reader,
            &AtomicBool::new(false),
            Instant::now() + Duration::from_secs(1),
        )
        .expect_err("oversized reply must fail");

        assert!(matches!(
            error,
            ClamdClientError::Protocol(ClamdProtocolError::ReplyTooLarge)
        ));
    }

    #[test]
    fn read_reply_deadline_expires_when_daemon_stalls_after_partial_verdict() {
        let (mut reader, mut writer) = UnixStream::pair().expect("socket pair");
        writer
            .write_all(b"stream: ")
            .expect("write partial verdict");
        let started = Instant::now();
        let error = read_reply(
            &mut reader,
            &AtomicBool::new(false),
            started + Duration::from_millis(180),
        )
        .expect_err("partial verdict without terminator must time out");

        assert!(matches!(error, ClamdClientError::DeadlineExceeded));
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "stalled verdict must not hold the worker indefinitely"
        );
    }

    #[test]
    fn read_reply_observes_cancellation_while_waiting_for_daemon() {
        let (mut reader, _writer) = UnixStream::pair().expect("socket pair");
        let cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = Arc::clone(&cancelled);
        let worker = std::thread::spawn(move || {
            read_reply(
                &mut reader,
                &worker_cancelled,
                Instant::now() + Duration::from_secs(5),
            )
        });

        std::thread::sleep(Duration::from_millis(30));
        cancelled.store(true, Ordering::Release);
        let error = worker
            .join()
            .expect("reply reader thread")
            .expect_err("cancelled wait must stop without a verdict");

        assert!(matches!(error, ClamdClientError::Cancelled));
    }

    #[test]
    fn read_reply_stops_immediately_when_cancelled() {
        let (mut reader, _writer) = UnixStream::pair().expect("socket pair");
        let cancelled = AtomicBool::new(true);

        let error = read_reply(
            &mut reader,
            &cancelled,
            Instant::now() + Duration::from_secs(1),
        )
        .expect_err("cancelled read must stop");

        assert!(matches!(error, ClamdClientError::Cancelled));
    }

    #[test]
    fn upload_write_fails_when_clamd_closes_the_socket() {
        let (mut writer, reader) = UnixStream::pair().expect("socket pair");
        drop(reader);

        let error = write_all_cancellable(
            &mut writer,
            b"zINSTREAM\0",
            &AtomicBool::new(false),
            Instant::now() + Duration::from_secs(1),
        )
        .expect_err("closed peer must fail upload");

        assert!(matches!(error, ClamdClientError::Io(_)));
    }

    #[test]
    fn upload_write_observes_cancellation_before_sending() {
        let (mut writer, mut reader) = UnixStream::pair().expect("socket pair");
        let cancelled = AtomicBool::new(true);

        let error = write_all_cancellable(
            &mut writer,
            b"zINSTREAM\0",
            &cancelled,
            Instant::now() + Duration::from_secs(1),
        )
        .expect_err("cancelled upload must stop");

        assert!(matches!(error, ClamdClientError::Cancelled));
        reader
            .set_nonblocking(true)
            .expect("enable nonblocking read");
        let mut received = [0_u8; 16];
        assert!(
            matches!(reader.read(&mut received), Err(ref error) if error.kind() == io::ErrorKind::WouldBlock),
            "cancelled upload must not send any bytes"
        );
    }

    #[test]
    fn upload_deadline_expires_when_peer_stops_consuming_partial_stream() {
        let path =
            std::env::temp_dir().join(format!("aurea-clamd-stalled-upload-{}", std::process::id()));
        let mut file = File::create(&path).expect("create upload fixture");
        file.set_len(16 * 1024 * 1024).expect("size upload fixture");
        let file = File::open(&path).expect("open upload fixture");
        let (mut writer, _reader) = UnixStream::pair().expect("socket pair");

        let error = send_instream(
            &mut writer,
            &file,
            16 * 1024 * 1024,
            16 * 1024 * 1024,
            &AtomicBool::new(false),
            Instant::now() + Duration::from_millis(150),
        )
        .expect_err("stalled peer must exhaust the upload deadline");

        assert!(matches!(error, ClamdClientError::DeadlineExceeded));
        drop(file);
        std::fs::remove_file(path).expect("remove upload fixture");
    }

    #[test]
    fn metadata_identity_changes_when_scanned_file_is_modified() {
        let path =
            std::env::temp_dir().join(format!("aurea-clamd-mutated-object-{}", std::process::id()));
        std::fs::write(&path, b"before").expect("create object fixture");
        let file = File::open(&path).expect("open object fixture");
        let before = metadata_identity(&fstat(file.as_fd()).expect("initial metadata"));

        std::fs::write(&path, b"after-with-different-size")
            .expect("modify object while scan is in progress");
        let after = metadata_identity(&fstat(file.as_fd()).expect("final metadata"));

        assert_ne!(
            before, after,
            "metadata identity must detect an object whose contents changed"
        );
        drop(file);
        std::fs::remove_file(path).expect("remove object fixture");
    }
