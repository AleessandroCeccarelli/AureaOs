use std::time::{Duration, Instant};

use super::blink_phase_on;

#[test]
fn blink_alternates_every_half_period() {
    let epoch = Instant::now();
    assert!(blink_phase_on(epoch, epoch));
    assert!(blink_phase_on(epoch, epoch + Duration::from_millis(500)));
    assert!(!blink_phase_on(epoch, epoch + Duration::from_millis(600)));
    assert!(blink_phase_on(epoch, epoch + Duration::from_millis(1100)));
}
