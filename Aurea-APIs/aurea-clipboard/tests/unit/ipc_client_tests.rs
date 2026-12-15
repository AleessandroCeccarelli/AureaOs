// SPDX-License-Identifier: GPL-3.0-or-later
// Test module migrated from Aurea-APIs/aurea-clipboard/src/ipc/client.rs.
use super::*;
    use std::os::unix::net::UnixStream;

    #[test]
    fn response_cursor_decodes_big_endian_fields_and_utf8() {
        let bytes = [0x12, 0x34, 0x00, 0x03, b'a', b'b', b'c'];
        let mut cursor = ResponseCursor::new(&bytes);
        assert_eq!(cursor.read_u16().unwrap(), 0x1234);
        assert_eq!(cursor.read_string().unwrap(), "abc");
        assert!(cursor.finish().is_ok());
    }

    #[test]
    fn response_cursor_rejects_truncated_fields() {
        let mut cursor = ResponseCursor::new(&[0x00, 0x04, b'a']);
        assert!(matches!(
            cursor.read_string(),
            Err(ClipboardIpcClientError::InvalidResponse)
        ));
    }

    #[test]
    fn response_cursor_rejects_invalid_utf8_and_trailing_bytes() {
        let mut invalid_utf8 = ResponseCursor::new(&[0x00, 0x01, 0xff]);
        assert!(matches!(
            invalid_utf8.read_string(),
            Err(ClipboardIpcClientError::InvalidResponse)
        ));

        let trailing = ResponseCursor::new(&[0xaa, 0xbb]);
        assert!(matches!(
            trailing.finish(),
            Err(ClipboardIpcClientError::InvalidResponse)
        ));
    }

    fn write_frame(stream: &mut UnixStream, status: u8, payload: &[u8]) {
        stream.write_all(&[status]).unwrap();
        stream
            .write_all(&(payload.len() as u32).to_be_bytes())
            .unwrap();
        stream.write_all(payload).unwrap();
    }

    #[test]
    fn read_to_streams_multiple_chunks_without_aggregating() {
        use aurea_desktop_api::clipboard::ClipboardMimeType;
        use std::os::unix::net::UnixStream;

        let (mut peer, client_stream) = UnixStream::pair().unwrap();
        write_frame(&mut peer, RESPONSE_STREAM_CHUNK, b"hello ");
        write_frame(&mut peer, RESPONSE_STREAM_CHUNK, b"world");
        write_frame(&mut peer, RESPONSE_STREAM_FINISHED, &[]);

        let mut client = ClipboardIpcClient {
            stream: client_stream,
        };
        let mut output = Vec::new();
        let total = client
            .read_to(
                ClipboardIpcRequest::ReadCurrent {
                    mime_type: ClipboardMimeType::new("text/plain").unwrap(),
                },
                &mut output,
            )
            .unwrap();

        assert_eq!(total, 11);
        assert_eq!(output, b"hello world");
    }

    #[test]
    fn read_to_accepts_an_empty_stream() {
        use aurea_desktop_api::clipboard::ClipboardMimeType;

        let (mut peer, client_stream) = UnixStream::pair().unwrap();
        write_frame(&mut peer, RESPONSE_STREAM_FINISHED, &[]);

        let mut client = ClipboardIpcClient {
            stream: client_stream,
        };
        let mut output = Vec::new();
        let total = client
            .read_to(
                ClipboardIpcRequest::ReadCurrent {
                    mime_type: ClipboardMimeType::new("text/plain").unwrap(),
                },
                &mut output,
            )
            .unwrap();

        assert_eq!(total, 0);
        assert!(output.is_empty());
    }

    #[test]
    fn read_to_closes_connection_after_partial_stream_failure() {
        use aurea_desktop_api::clipboard::ClipboardMimeType;
        use std::os::unix::net::UnixStream;

        let (mut peer, client_stream) = UnixStream::pair().unwrap();
        write_frame(&mut peer, RESPONSE_STREAM_CHUNK, b"partial");
        write_frame(&mut peer, RESPONSE_FAILED, &[]);

        let mut client = ClipboardIpcClient {
            stream: client_stream,
        };
        let mut output = Vec::new();
        assert!(matches!(
            client.read_to(
                ClipboardIpcRequest::ReadCurrent {
                    mime_type: ClipboardMimeType::new("text/plain").unwrap(),
                },
                &mut output,
            ),
            Err(ClipboardIpcClientError::Unavailable)
        ));
        assert_eq!(output, b"partial");
        // The client has sent a request before receiving the terminal
        // failure. Drain those bytes and require EOF to verify shutdown.
        let mut request = Vec::new();
        peer.read_to_end(&mut request).unwrap();
        assert!(!request.is_empty());
    }

    #[test]
    fn response_cursor_rejects_zero_identifiers() {
        let mut cursor = ResponseCursor::new(&[0; 8]);
        assert!(matches!(
            cursor.read_nonzero_u64(),
            Err(ClipboardIpcClientError::InvalidResponse)
        ));
    }

    #[test]
    fn client_rejects_unknown_and_malformed_response_statuses() {
        use std::os::unix::net::UnixStream;

        for frame in [
            vec![9, 0, 0, 0, 0],
            vec![RESPONSE_STREAM_CHUNK, 0, 0, 0, 0],
            vec![RESPONSE_STREAM_FINISHED, 0, 0, 0, 1, b'x'],
            vec![RESPONSE_REJECTED, 0, 0, 0, 1, b'x'],
        ] {
            let (mut writer, reader) = UnixStream::pair().unwrap();
            writer.write_all(&frame).unwrap();
            let mut client = ClipboardIpcClient { stream: reader };
            assert!(matches!(
                client.read_response(),
                Err(ClipboardIpcClientError::InvalidResponse)
            ));
        }
    }

    #[test]
    fn response_cursor_validates_mime_types() {
        let mut valid = ResponseCursor::new(&[
            0x00, 0x0a, b't', b'e', b'x', b't', b'/', b'p', b'l', b'a', b'i', b'n',
        ]);
        assert!(valid.read_mime().is_ok());

        let mut invalid = ResponseCursor::new(&[0x00, 0x00]);
        assert!(matches!(
            invalid.read_mime(),
            Err(ClipboardIpcClientError::InvalidResponse)
        ));
    }
