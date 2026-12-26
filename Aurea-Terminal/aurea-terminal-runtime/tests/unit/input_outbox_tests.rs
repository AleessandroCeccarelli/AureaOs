use aurea_terminal_core::SessionError;

use super::InputOutbox;

#[test]
fn input_is_handed_over_in_order_and_in_bounded_chunks() {
    let mut outbox = InputOutbox::default();
    let data: Vec<u8> = (0..250_000u32).map(|value| (value % 251) as u8).collect();
    assert!(outbox.push(&data));
    let mut sent = Vec::new();
    outbox
        .flush(64 * 1024, |chunk| {
            assert!(chunk.len() <= 64 * 1024);
            sent.extend_from_slice(chunk);
            Ok(())
        })
        .unwrap();
    assert_eq!(sent, data);
    assert!(outbox.is_empty());
    assert_eq!(outbox.pending(), 0);
}

#[test]
fn a_full_queue_pauses_the_flush_and_nothing_is_lost_or_repeated() {
    let mut outbox = InputOutbox::default();
    let data: Vec<u8> = (0..300_000u32).map(|value| (value % 199) as u8).collect();
    assert!(outbox.push(&data));
    let mut sent = Vec::new();
    let mut rounds = 0;
    while !outbox.is_empty() {
        let mut room = 2;
        outbox
            .flush(64 * 1024, |chunk| {
                if room == 0 {
                    return Err(SessionError::InputQueueFull);
                }
                room -= 1;
                sent.extend_from_slice(chunk);
                Ok(())
            })
            .unwrap();
        rounds += 1;
        assert!(rounds < 100);
    }
    assert!(rounds > 1);
    assert_eq!(sent, data);
}

#[test]
fn text_typed_during_a_paste_queues_behind_it() {
    let mut outbox = InputOutbox::default();
    assert!(outbox.push(b"paste-"));
    assert!(outbox.push(b"typed"));
    let mut sent = Vec::new();
    outbox
        .flush(4, |chunk| {
            sent.extend_from_slice(chunk);
            Ok(())
        })
        .unwrap();
    assert_eq!(sent, b"paste-typed");
}

#[test]
fn a_hard_error_is_reported_and_clear_drops_the_rest() {
    let mut outbox = InputOutbox::default();
    assert!(outbox.push(b"abc"));
    let result = outbox.flush(2, |_| Err(SessionError::SessionClosed));
    assert!(matches!(result, Err(SessionError::SessionClosed)));
    assert_eq!(outbox.pending(), 3);
    outbox.clear();
    assert!(outbox.is_empty());
}
