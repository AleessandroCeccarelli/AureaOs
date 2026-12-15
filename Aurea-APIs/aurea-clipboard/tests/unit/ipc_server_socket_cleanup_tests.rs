// SPDX-License-Identifier: GPL-3.0-or-later
// Test module migrated from Aurea-APIs/aurea-clipboard/src/ipc/server.rs.
use super::*;
    use std::os::unix::net::UnixListener;

    #[test]
    fn connection_guard_removes_control_stream_and_releases_capacity() {
        let (stream, _peer) = UnixStream::pair().unwrap();
        let streams = Arc::new(Mutex::new(HashMap::from([(41, stream)])));
        let active = Arc::new(AtomicUsize::new(1));

        let guard = ActiveConnectionGuard {
            active_connections: Arc::clone(&active),
            active_streams: Arc::clone(&streams),
            connection_id: 41,
        };
        drop(guard);

        assert!(streams.lock().unwrap().is_empty());
        assert_eq!(active.load(Ordering::Acquire), 0);
    }

    #[test]
    fn shutdown_of_registered_control_stream_interrupts_peer_read() {
        let (stream, mut peer) = UnixStream::pair().unwrap();
        let control = stream.try_clone().unwrap();
        let streams = HashMap::from([(7, control)]);

        streams
            .get(&7)
            .unwrap()
            .shutdown(std::net::Shutdown::Both)
            .unwrap();

        let mut byte = [0_u8; 1];
        assert_eq!(peer.read(&mut byte).unwrap(), 0);
    }

    #[test]
    fn cleanup_does_not_remove_a_replacement_path() {
        let directory = std::env::temp_dir().join(format!(
            "ac-{}-{}",
            std::process::id(),
            std::thread::current()
                .name()
                .unwrap_or("t")
                .chars()
                .take(8)
                .collect::<String>()
        ));
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir(&directory).unwrap();

        let path = directory.join("clipboard.sock");
        let listener = UnixListener::bind(&path).unwrap();
        let original = fs::symlink_metadata(&path).unwrap();
        fs::rename(&path, directory.join("original.sock")).unwrap();
        fs::write(&path, b"replacement").unwrap();

        remove_owned_socket(&path, original.dev(), original.ino()).unwrap();

        assert_eq!(fs::read(&path).unwrap(), b"replacement");
        drop(listener);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn cleanup_removes_the_original_socket() {
        let directory = std::env::temp_dir().join(format!(
            "aurea-clipboard-socket-owned-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir(&directory).unwrap();

        let path = directory.join("clipboard.sock");
        let listener = UnixListener::bind(&path).unwrap();
        let metadata = fs::symlink_metadata(&path).unwrap();

        remove_owned_socket(&path, metadata.dev(), metadata.ino()).unwrap();

        assert!(!path.exists());
        drop(listener);
        fs::remove_dir_all(directory).unwrap();
    }
