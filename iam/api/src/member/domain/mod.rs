pub(crate) mod error;
pub(crate) mod repository;

use chrono::{DateTime, Utc};
use iam_http::SnowflakeId;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MemberStatus {
    Active,
    Disabled,
    Removed,
}

impl MemberStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Disabled => "disabled",
            Self::Removed => "removed",
        }
    }

    pub(super) fn parse(value: &str) -> Option<Self> {
        match value {
            "active" => Some(Self::Active),
            "disabled" => Some(Self::Disabled),
            "removed" => Some(Self::Removed),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    pub id: SnowflakeId,
    pub tenant_id: SnowflakeId,
    pub user_id: SnowflakeId,
    pub status: MemberStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewMember {
    pub user_id: SnowflakeId,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MemberChanges {
    pub status: Option<MemberStatus>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MemberFilter {
    pub status: Option<MemberStatus>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidationIssue {
    pub field: String,
    pub code: String,
    pub message: String,
}

impl ValidationIssue {
    pub fn new(field: &str, code: &str, message: &str) -> Self {
        Self {
            field: field.into(),
            code: code.into(),
            message: message.into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TransitionOutcome {
    Unchanged,
    Changed(MemberStatus),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("invalid member state transition")]
pub(super) struct InvalidMemberTransition;

impl Member {
    pub(super) fn transition(
        &self,
        target: MemberStatus,
    ) -> Result<TransitionOutcome, InvalidMemberTransition> {
        if self.status == target {
            return Ok(TransitionOutcome::Unchanged);
        }
        match (self.status, target) {
            (MemberStatus::Active, MemberStatus::Disabled | MemberStatus::Removed)
            | (MemberStatus::Disabled, MemberStatus::Active | MemberStatus::Removed) => {
                Ok(TransitionOutcome::Changed(target))
            }
            (MemberStatus::Removed, _) => Err(InvalidMemberTransition),
            _ => Ok(TransitionOutcome::Unchanged),
        }
    }

    pub(super) fn restore(&self) -> Result<TransitionOutcome, InvalidMemberTransition> {
        match self.status {
            MemberStatus::Removed => Ok(TransitionOutcome::Changed(MemberStatus::Active)),
            MemberStatus::Active | MemberStatus::Disabled => Err(InvalidMemberTransition),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn member(status: MemberStatus) -> Member {
        Member {
            id: "9007199254740993".parse().unwrap(),
            tenant_id: "9007199254740994".parse().unwrap(),
            user_id: "9007199254740995".parse().unwrap(),
            status,
            created_at: "2026-01-01T00:00:00Z".parse().unwrap(),
            updated_at: "2026-01-01T00:00:00Z".parse().unwrap(),
        }
    }

    #[test]
    fn status_wire_values_are_stable() {
        for status in [
            MemberStatus::Active,
            MemberStatus::Disabled,
            MemberStatus::Removed,
        ] {
            let serialized = serde_json::to_string(&status).unwrap();
            assert_eq!(serialized, format!("\"{}\"", status.as_str()));
            assert_eq!(MemberStatus::parse(status.as_str()), Some(status));
        }
        assert_eq!(MemberStatus::parse("paused"), None);
    }

    #[test]
    fn transition_matrix_allows_only_declared_changes() {
        use MemberStatus::{Active, Disabled, Removed};
        use TransitionOutcome::{Changed, Unchanged};

        let cases = [
            (Active, Active, Ok(Unchanged)),
            (Active, Disabled, Ok(Changed(Disabled))),
            (Active, Removed, Ok(Changed(Removed))),
            (Disabled, Active, Ok(Changed(Active))),
            (Disabled, Disabled, Ok(Unchanged)),
            (Disabled, Removed, Ok(Changed(Removed))),
            (Removed, Active, Err(InvalidMemberTransition)),
            (Removed, Disabled, Err(InvalidMemberTransition)),
            (Removed, Removed, Ok(Unchanged)),
        ];
        for (current, target, expected) in cases {
            assert_eq!(member(current).transition(target), expected);
        }
    }

    #[test]
    fn restore_is_only_valid_for_removed_members() {
        assert_eq!(
            member(MemberStatus::Removed).restore(),
            Ok(TransitionOutcome::Changed(MemberStatus::Active))
        );
        for status in [MemberStatus::Active, MemberStatus::Disabled] {
            assert_eq!(member(status).restore(), Err(InvalidMemberTransition));
        }
    }
}
