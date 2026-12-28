use super::{
    domain::{Member, MemberChanges, MemberFilter, MemberStatus, NewMember, ValidationIssue},
    error::MemberError,
};
use chrono::{DateTime, Utc};
use iam_core::{RequestId, SnowflakeId};
use iam_http::{PageRequest, Pagination, PatchField};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CreateMemberRequest {
    pub user_id: SnowflakeId,
}

impl From<CreateMemberRequest> for NewMember {
    fn from(request: CreateMemberRequest) -> Self {
        Self {
            user_id: request.user_id,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct UpdateMemberRequest {
    #[serde(default)]
    pub status: PatchField<String>,
}

impl UpdateMemberRequest {
    pub(super) fn into_changes(self) -> Result<MemberChanges, MemberError> {
        let status = match self.status {
            PatchField::Missing => None,
            PatchField::Null => {
                return Err(MemberError::Validation(vec![ValidationIssue::new(
                    "status",
                    "INVALID_STATUS",
                    "Status must be active, disabled, or removed",
                )]));
            }
            PatchField::Value(value) => Some(MemberStatus::parse(&value).ok_or_else(|| {
                MemberError::Validation(vec![ValidationIssue::new(
                    "status",
                    "INVALID_STATUS",
                    "Status must be active, disabled, or removed",
                )])
            })?),
        };
        Ok(MemberChanges { status })
    }
}

#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct ListMembersQuery {
    pub page: u64,
    pub page_size: u32,
    pub sort: Option<String>,
    pub status: Option<String>,
}

impl Default for ListMembersQuery {
    fn default() -> Self {
        Self {
            page: 1,
            page_size: 20,
            sort: None,
            status: None,
        }
    }
}

impl ListMembersQuery {
    pub(super) fn filter(&self) -> Result<MemberFilter, MemberError> {
        let status = self
            .status
            .as_deref()
            .map(|status| {
                MemberStatus::parse(status).ok_or_else(|| {
                    MemberError::Validation(vec![ValidationIssue::new(
                        "status",
                        "INVALID_STATUS",
                        "Status must be active, disabled, or removed",
                    )])
                })
            })
            .transpose()?;
        Ok(MemberFilter { status })
    }

    pub(super) fn page_request(&self) -> PageRequest {
        PageRequest {
            page: self.page,
            page_size: self.page_size,
            sort: self.sort.clone(),
        }
    }
}

#[derive(Serialize)]
pub(super) struct MemberResponse {
    pub id: SnowflakeId,
    pub tenant_id: SnowflakeId,
    pub user_id: SnowflakeId,
    pub status: MemberStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<Member> for MemberResponse {
    fn from(member: Member) -> Self {
        Self {
            id: member.id,
            tenant_id: member.tenant_id,
            user_id: member.user_id,
            status: member.status,
            created_at: member.created_at,
            updated_at: member.updated_at,
        }
    }
}

#[derive(Serialize)]
pub(super) struct MemberListResponse {
    pub data: Vec<MemberResponse>,
    pub pagination: Pagination,
    pub request_id: RequestId,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patch_preserves_three_states_and_rejects_scope_fields() {
        let missing: UpdateMemberRequest = serde_json::from_str("{}").unwrap();
        assert_eq!(missing.into_changes().unwrap(), MemberChanges::default());
        let value: UpdateMemberRequest = serde_json::from_str(r#"{"status":"removed"}"#).unwrap();
        assert_eq!(
            value.into_changes().unwrap(),
            MemberChanges {
                status: Some(MemberStatus::Removed)
            }
        );
        let null: UpdateMemberRequest = serde_json::from_str(r#"{"status":null}"#).unwrap();
        assert!(matches!(
            null.into_changes(),
            Err(MemberError::Validation(_))
        ));
        let invalid: UpdateMemberRequest = serde_json::from_str(r#"{"status":"paused"}"#).unwrap();
        assert!(matches!(
            invalid.into_changes(),
            Err(MemberError::Validation(_))
        ));
        let scope: Result<UpdateMemberRequest, _> =
            serde_json::from_str(r#"{"status":"active","tenant_id":"1"}"#);
        assert!(scope.is_err());
        let immutable: Result<UpdateMemberRequest, _> = serde_json::from_str(r#"{"user_id":"1"}"#);
        assert!(immutable.is_err());
    }

    #[test]
    fn create_rejects_client_tenant_and_extra_fields() {
        let request: CreateMemberRequest =
            serde_json::from_str(r#"{"user_id":"9007199254740993"}"#).unwrap();
        let member = NewMember::from(request);
        assert_eq!(member.user_id.get(), 9007199254740993);
        for raw in [
            r#"{"user_id":"9007199254740993","tenant_id":"9007199254740994"}"#,
            r#"{"user_id":"9007199254740993","status":"active"}"#,
        ] {
            assert!(serde_json::from_str::<CreateMemberRequest>(raw).is_err());
        }
    }

    #[test]
    fn list_query_rejects_tenant_scope_and_invalid_status() {
        let query: ListMembersQuery =
            serde_json::from_str(r#"{"page":2,"page_size":10,"status":"removed"}"#).unwrap();
        assert_eq!(query.filter().unwrap().status, Some(MemberStatus::Removed));
        let bad_status: ListMembersQuery = serde_json::from_str(r#"{"status":"paused"}"#).unwrap();
        assert!(matches!(
            bad_status.filter(),
            Err(MemberError::Validation(_))
        ));
        let scope: Result<ListMembersQuery, _> =
            serde_json::from_str(r#"{"tenant_id":"9007199254740994"}"#);
        assert!(scope.is_err());
    }

    #[test]
    fn response_serializes_only_public_member_fields() {
        let member = Member {
            id: "9007199254740993".parse().unwrap(),
            tenant_id: "9007199254740994".parse().unwrap(),
            user_id: "9007199254740995".parse().unwrap(),
            status: MemberStatus::Removed,
            created_at: "2026-01-01T00:00:00Z".parse().unwrap(),
            updated_at: "2026-01-02T00:00:00Z".parse().unwrap(),
        };
        let response = serde_json::to_value(MemberResponse::from(member)).unwrap();
        let object = response.as_object().unwrap();
        assert_eq!(object.len(), 6);
        assert_eq!(response["id"], "9007199254740993");
        assert_eq!(response["tenant_id"], "9007199254740994");
        assert_eq!(response["user_id"], "9007199254740995");
        assert_eq!(response["status"], "removed");
        assert!(response.get("email").is_none());
        assert!(response.get("username").is_none());
    }
}
