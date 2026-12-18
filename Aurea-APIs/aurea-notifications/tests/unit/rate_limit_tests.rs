use std::time::{Duration, Instant};

use super::RateLimiter;

#[test]
fn limit_applies_per_key_inside_the_window() {
    let mut limiter = RateLimiter::new(2, Duration::from_secs(10));
    let t0 = Instant::now();
    assert!(limiter.allow("a", t0));
    assert!(limiter.allow("a", t0 + Duration::from_secs(1)));
    assert!(!limiter.allow("a", t0 + Duration::from_secs(2)));
    assert!(limiter.allow("b", t0 + Duration::from_secs(2)));
    assert!(limiter.allow("a", t0 + Duration::from_secs(11)));
}
