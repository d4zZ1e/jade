use std::{
    collections::HashMap,
    net::IpAddr,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

const WINDOW: Duration = Duration::from_secs(60);
const ACCOUNT_LIMIT: u32 = 10;
const IP_LIMIT: u32 = 30;

#[derive(Clone)]
pub(crate) struct LoginLimiter {
    state: Arc<Mutex<State>>,
    capacity: usize,
}

struct State {
    entries: HashMap<Key, Bucket>,
}

#[derive(Clone, PartialEq, Eq, Hash)]
enum Key {
    Account(String),
    Ip(IpAddr),
}

struct Bucket {
    started_at: Instant,
    count: u32,
}

impl LoginLimiter {
    pub(crate) fn new(capacity: usize) -> Self {
        Self {
            state: Arc::new(Mutex::new(State {
                entries: HashMap::new(),
            })),
            capacity,
        }
    }

    pub(crate) fn check(&self, username: &str, client_ip: IpAddr) -> Result<(), u64> {
        self.check_at(username, client_ip, Instant::now())
    }

    fn check_at(&self, username: &str, client_ip: IpAddr, now: Instant) -> Result<(), u64> {
        let mut state = self.state.lock().map_err(|_| WINDOW.as_secs())?;
        state
            .entries
            .retain(|_, bucket| now.saturating_duration_since(bucket.started_at) < WINDOW);

        let account = Key::Account(username.to_owned());
        let ip = Key::Ip(client_ip);
        let account_block = blocked_retry(state.entries.get(&account), ACCOUNT_LIMIT, now);
        let ip_block = blocked_retry(state.entries.get(&ip), IP_LIMIT, now);
        if let Some(retry_after) = account_block.into_iter().chain(ip_block).max() {
            return Err(retry_after);
        }

        let new_entries = u8::from(!state.entries.contains_key(&account))
            + u8::from(!state.entries.contains_key(&ip));
        if state.entries.len().saturating_add(usize::from(new_entries)) > self.capacity {
            return Err(WINDOW.as_secs());
        }

        consume(&mut state.entries, account, now);
        consume(&mut state.entries, ip, now);
        Ok(())
    }

    #[cfg(test)]
    fn len_at(&self, now: Instant) -> usize {
        let mut state = self.state.lock().unwrap();
        state
            .entries
            .retain(|_, bucket| now.saturating_duration_since(bucket.started_at) < WINDOW);
        state.entries.len()
    }
}

fn blocked_retry(bucket: Option<&Bucket>, limit: u32, now: Instant) -> Option<u64> {
    let bucket = bucket.filter(|bucket| bucket.count >= limit)?;
    Some(retry_after(bucket.started_at, now))
}

fn retry_after(started_at: Instant, now: Instant) -> u64 {
    let remaining = WINDOW.saturating_sub(now.saturating_duration_since(started_at));
    if remaining.is_zero() {
        1
    } else {
        remaining.as_secs() + u64::from(remaining.subsec_nanos() > 0)
    }
}

fn consume(entries: &mut HashMap<Key, Bucket>, key: Key, now: Instant) {
    entries
        .entry(key)
        .and_modify(|bucket| bucket.count = bucket.count.saturating_add(1))
        .or_insert(Bucket {
            started_at: now,
            count: 1,
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(value: &str) -> IpAddr {
        value.parse().unwrap()
    }

    #[test]
    fn account_limit_rejects_eleventh_and_recovers_after_window() {
        let limiter = LoginLimiter::new(100);
        let start = Instant::now();
        for _ in 0..ACCOUNT_LIMIT {
            assert!(limiter.check_at("alice", ip("192.0.2.1"), start).is_ok());
        }
        let retry = limiter
            .check_at("alice", ip("192.0.2.1"), start)
            .unwrap_err();
        assert!((1..=60).contains(&retry));
        assert!(
            limiter
                .check_at("alice", ip("192.0.2.1"), start + WINDOW)
                .is_ok()
        );
    }

    #[test]
    fn ip_limit_uses_unknown_and_known_names_alike_without_partial_consume() {
        let limiter = LoginLimiter::new(100);
        let start = Instant::now();
        for index in 0..IP_LIMIT {
            let username = if index % 2 == 0 {
                format!("missing.account.{index}")
            } else {
                format!("existing.account.{index}")
            };
            assert!(limiter.check_at(&username, ip("192.0.2.2"), start).is_ok());
        }
        let before = limiter.len_at(start);
        assert!(
            limiter
                .check_at("another.account", ip("192.0.2.2"), start)
                .is_err()
        );
        assert_eq!(limiter.len_at(start), before);
        assert!(
            limiter
                .check_at("another.account", ip("192.0.2.2"), start + WINDOW)
                .is_ok()
        );
    }

    #[test]
    fn capacity_is_bounded_fails_closed_and_expired_keys_are_reused() {
        let limiter = LoginLimiter::new(3);
        let start = Instant::now();
        assert!(limiter.check_at("first", ip("192.0.2.3"), start).is_ok());
        assert!(limiter.check_at("second", ip("192.0.2.3"), start).is_ok());
        assert_eq!(limiter.len_at(start), 3);
        assert!(limiter.check_at("third", ip("192.0.2.3"), start).is_err());
        assert_eq!(limiter.len_at(start), 3);
        assert!(
            limiter
                .check_at("third", ip("192.0.2.4"), start + WINDOW)
                .is_ok()
        );
    }
}
