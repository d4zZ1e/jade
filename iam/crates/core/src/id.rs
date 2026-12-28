use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use std::{
    fmt,
    str::FromStr,
    sync::atomic::{AtomicBool, Ordering},
};

pub const EPOCH_MS: u64 = 1_767_225_600_000;
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct SnowflakeId(i64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum IdError {
    #[error("invalid positive decimal identifier")]
    Invalid,
    #[error("worker must be between 0 and 1023")]
    Worker,
    #[error("clock outside supported range")]
    Clock,
    #[error("clock moved backwards")]
    Rollback,
    #[error("sequence exhausted for this millisecond")]
    Exhausted,
    #[error("identifier generator unavailable")]
    Unavailable,
}
impl SnowflakeId {
    pub fn get(self) -> i64 {
        self.0
    }
}
impl TryFrom<i64> for SnowflakeId {
    type Error = IdError;
    fn try_from(value: i64) -> Result<Self, IdError> {
        if value > 0 {
            Ok(Self(value))
        } else {
            Err(IdError::Invalid)
        }
    }
}
impl FromStr for SnowflakeId {
    type Err = IdError;
    fn from_str(s: &str) -> Result<Self, IdError> {
        if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
            return Err(IdError::Invalid);
        }
        Self::try_from(s.parse::<i64>().map_err(|_| IdError::Invalid)?)
    }
}
impl fmt::Display for SnowflakeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
impl Serialize for SnowflakeId {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}
impl<'de> Deserialize<'de> for SnowflakeId {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Visitor;
        impl de::Visitor<'_> for Visitor {
            type Value = SnowflakeId;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a positive decimal string")
            }
            fn visit_str<E: de::Error>(self, s: &str) -> Result<Self::Value, E> {
                s.parse().map_err(|_| E::custom("invalid identifier"))
            }
        }
        d.deserialize_str(Visitor)
    }
}
/// One shared generator per issuing process. Deployment owns worker uniqueness
/// and safe restart timing; this adapter persists no state across restarts.
pub struct SnowflakeGenerator {
    inner: flakemint::Snowflake,
    active: AtomicBool,
}
impl SnowflakeGenerator {
    pub fn new(worker: u16) -> Result<Self, IdError> {
        Self::with_builder(worker, flakemint::Snowflake::builder())
    }
    fn with_builder(worker: u16, builder: flakemint::Builder<'_>) -> Result<Self, IdError> {
        if worker > 1023 {
            return Err(IdError::Worker);
        }
        let inner = builder
            .start_time(EPOCH_MS as i64)
            .bit_len_time(41)
            .bit_len_sequence(12)
            .bit_len_data_center_id(0)
            .bit_len_machine_id(10)
            .data_center_id(&|| Ok(0))
            .machine_id(&|| Ok(worker))
            .clock_drift_strategy(flakemint::ClockDriftStrategy::Error)
            .finalize()?;
        Ok(Self {
            inner,
            active: AtomicBool::new(true),
        })
    }
    pub fn next_id(&self) -> Result<SnowflakeId, IdError> {
        if !self.active.load(Ordering::Acquire) {
            return Err(IdError::Unavailable);
        }
        // Never wait for the clock on a Tokio worker. A clock failure requires
        // operator attention; leave the process unready until it is restarted.
        let id = match self.inner.try_next_id() {
            Ok(id) => id.ok_or(IdError::Exhausted)?,
            Err(error) => {
                self.invalidate();
                return Err(error.into());
            }
        };
        SnowflakeId::try_from(i64::try_from(id.as_u64()).map_err(|_| IdError::Clock)?)
    }
    pub fn invalidate(&self) {
        self.active.store(false, Ordering::Release)
    }
    pub fn is_available(&self) -> bool {
        self.active.load(Ordering::Acquire)
    }
}
impl From<flakemint::Error> for IdError {
    fn from(error: flakemint::Error) -> Self {
        match error {
            flakemint::Error::ClockDrift { .. } | flakemint::Error::ClockDriftExceeded { .. } => {
                Self::Rollback
            }
            flakemint::Error::BeforeEpoch { .. }
            | flakemint::Error::StartTimeAheadOfCurrentTime(_)
            | flakemint::Error::OverTimeLimit => Self::Clock,
            flakemint::Error::WaitTimeout => Self::Exhausted,
            _ => Self::Unavailable,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        collections::HashSet,
        sync::{Arc, atomic::AtomicU64},
    };

    fn fixed_generator(worker: u16, now: u64) -> (SnowflakeGenerator, Arc<AtomicU64>) {
        let clock = Arc::new(AtomicU64::new(now));
        let source = clock.clone();
        let builder = flakemint::Snowflake::builder()
            .clock_source(move || source.load(Ordering::Relaxed) as i64);
        (
            SnowflakeGenerator::with_builder(worker, builder).unwrap(),
            clock,
        )
    }
    #[test]
    fn strict_decimal_and_precision() {
        for raw in [
            "0",
            "-1",
            "+1",
            " 1",
            "1 ",
            "1.0",
            "1e2",
            "",
            "9223372036854775808",
            "１２",
        ] {
            assert!(raw.parse::<SnowflakeId>().is_err(), "{raw}");
        }
        let id = SnowflakeId::try_from(i64::MAX).unwrap();
        let s = serde_json::to_string(&id).unwrap();
        assert_eq!(s, "\"9223372036854775807\"");
        assert_eq!(serde_json::from_str::<SnowflakeId>(&s).unwrap(), id);
        assert!(serde_json::from_str::<SnowflakeId>("123").is_err());
    }
    #[test]
    fn exhaustion_rollback_and_ranges() {
        let t = EPOCH_MS + 1;
        let (g, clock) = fixed_generator(0, t);
        for _ in 0..4096 {
            g.next_id().unwrap();
        }
        assert_eq!(g.next_id(), Err(IdError::Exhausted));
        clock.store(t + 1, Ordering::Relaxed);
        g.next_id().unwrap();
        clock.store(t, Ordering::Relaxed);
        assert_eq!(g.next_id(), Err(IdError::Rollback));
        assert!(!g.is_available());
        clock.store(t + 1, Ordering::Relaxed);
        assert_eq!(g.next_id(), Err(IdError::Unavailable));
        assert!(SnowflakeGenerator::new(1024).is_err());
        let builder = flakemint::Snowflake::builder().clock_source(|| EPOCH_MS as i64 - 1);
        assert!(matches!(
            SnowflakeGenerator::with_builder(0, builder),
            Err(IdError::Clock)
        ));
        let (g, clock) = fixed_generator(0, t);
        clock.store(EPOCH_MS - 1, Ordering::Relaxed);
        assert_eq!(g.next_id(), Err(IdError::Clock));
        let (g, clock) = fixed_generator(0, t);
        clock.store(EPOCH_MS + (1 << 41), Ordering::Relaxed);
        assert_eq!(g.next_id(), Err(IdError::Clock));
    }
    #[test]
    fn concurrent_and_workers() {
        let t = EPOCH_MS + 100;
        let mut all = HashSet::new();
        for worker in [0, 1023] {
            let (g, _clock) = fixed_generator(worker, t);
            let g = Arc::new(g);
            let handles: Vec<_> = (0..8)
                .map(|_| {
                    let g = g.clone();
                    std::thread::spawn(move || {
                        (0..512).map(|_| g.next_id().unwrap()).collect::<Vec<_>>()
                    })
                })
                .collect();
            for h in handles {
                for id in h.join().unwrap() {
                    let parts = g
                        .inner
                        .decompose(flakemint::SnowflakeId::new(id.get() as u64));
                    assert_eq!(parts.machine_id, u64::from(worker));
                    assert_eq!(parts.absolute_millis(EPOCH_MS as i64), t as i64);
                    assert!(all.insert(id));
                }
            }
        }
        assert_eq!(all.len(), 8192);
    }
    #[test]
    fn restart_history_is_a_deployment_responsibility() {
        let t = EPOCH_MS + 100;
        let (old, _) = fixed_generator(1, t);
        let id = old.next_id().unwrap();
        old.invalidate();
        let (new, clock) = fixed_generator(1, t);
        // No database or file high watermark: restarting in the same
        // millisecond can repeat an ID, even if the processes never overlap.
        assert_eq!(id, new.next_id().unwrap());
        clock.store(t + 1, Ordering::Relaxed);
        assert_ne!(id, new.next_id().unwrap());
    }
}
