use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

pub(super) struct RateLimiter {
    entries: Mutex<HashMap<String, (Instant, u32)>>,
    limit: u32,
    capacity: usize,
}
impl RateLimiter {
    pub(super) fn new(limit: u32, capacity: usize) -> Self {
        Self {
            entries: Mutex::new(HashMap::new()),
            limit,
            capacity,
        }
    }
    pub(super) fn check(&self, key: String) -> bool {
        self.check_at(key, Instant::now())
    }
    fn check_at(&self, key: String, now: Instant) -> bool {
        let Ok(mut entries) = self.entries.lock() else {
            return false;
        };
        if !entries.contains_key(&key) {
            entries.retain(|_, (start, _)| {
                now.saturating_duration_since(*start) < Duration::from_secs(1)
            });
            if entries.len() >= self.capacity {
                return false;
            }
        }
        let (start, count) = entries.entry(key).or_insert((now, 0));
        if now.saturating_duration_since(*start) >= Duration::from_secs(1) {
            *start = now;
            *count = 0;
        }
        if *count >= self.limit {
            return false;
        }
        *count += 1;
        true
    }
}
#[derive(Clone)]
pub(super) struct SubjectBudget(pub(super) Arc<RateLimiter>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_limits_and_recovery() {
        let l = RateLimiter::new(2, 2);
        let now = Instant::now();
        assert!(l.check_at("a".into(), now));
        assert!(l.check_at("a".into(), now));
        assert!(!l.check_at("a".into(), now));
        assert!(l.check_at("b".into(), now));
        assert!(!l.check_at("c".into(), now));
        assert!(l.check_at("c".into(), now + Duration::from_secs(1)));
    }
}
