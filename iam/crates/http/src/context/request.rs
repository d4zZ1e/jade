use super::identity::Principal;
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use std::{fmt, net::IpAddr, str::FromStr, time::Instant};
use uuid::Uuid;

/// Server-generated request correlation identifier (RFC 9562 UUID version 7).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct RequestId(Uuid);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RequestIdError {
    #[error("invalid uuid version 7 request identifier")]
    Invalid,
}

impl RequestId {
    pub fn now_v7() -> Self {
        Self(Uuid::now_v7())
    }
    pub fn as_uuid(self) -> Uuid {
        self.0
    }
}

impl FromStr for RequestId {
    type Err = RequestIdError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let uuid = Uuid::parse_str(s).map_err(|_| RequestIdError::Invalid)?;
        if uuid.get_version_num() != 7 || uuid.to_string() != s {
            return Err(RequestIdError::Invalid);
        }
        Ok(Self(uuid))
    }
}

impl fmt::Display for RequestId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl Serialize for RequestId {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for RequestId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visitor;
        impl de::Visitor<'_> for Visitor {
            type Value = RequestId;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a canonical uuid version 7 string")
            }
            fn visit_str<E: de::Error>(self, s: &str) -> Result<Self::Value, E> {
                s.parse()
                    .map_err(|_| E::custom("invalid request identifier"))
            }
        }
        deserializer.deserialize_str(Visitor)
    }
}

#[derive(Clone)]
pub struct RequestContext {
    pub request_id: RequestId,
    pub trace_id: Option<String>,
    pub principal: Option<Principal>,
    pub client_ip: IpAddr,
    pub started_at: Instant,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn v7_is_rfc9562_and_strictly_parsed() {
        let id = RequestId::now_v7();
        let text = id.to_string();
        assert_eq!(text.len(), 36);
        assert_eq!(id.as_uuid().get_version_num(), 7);
        assert_eq!(text.parse::<RequestId>().unwrap(), id);
        let json = serde_json::to_string(&id).unwrap();
        assert_eq!(json, format!("\"{text}\""));
        assert_eq!(serde_json::from_str::<RequestId>(&json).unwrap(), id);
        let legacy_v4 = "f47ac10b-58cc-4372-a567-0e02b2c3d479";
        for raw in [
            legacy_v4,
            text.to_uppercase().as_str(),
            format!("{{{text}}}").as_str(),
            text.replace('-', "").as_str(),
            "not-a-uuid",
        ] {
            assert!(raw.parse::<RequestId>().is_err(), "{raw}");
        }
        assert!(serde_json::from_str::<RequestId>(r#""not-a-uuid""#).is_err());
        assert!(serde_json::from_str::<RequestId>("123").is_err());
    }

    #[test]
    fn concurrent_v7_values_are_unique_and_versioned() {
        let ids: HashSet<RequestId> = (0..256).map(|_| RequestId::now_v7()).collect();
        assert_eq!(ids.len(), 256);
        assert!(ids.iter().all(|id| id.as_uuid().get_version_num() == 7));
    }
}
