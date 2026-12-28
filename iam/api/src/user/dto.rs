use super::{
    domain::{NewUser, User, UserChanges, UserStatus},
    error::UserError,
};
use chrono::{DateTime, Utc};
use iam_core::{RequestId, SnowflakeId};
use iam_http::{PageRequest, Pagination, PatchField};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CreateUserRequest {
    pub username: String,
    pub email: String,
    #[serde(default)]
    pub display_name: Option<String>,
}

impl From<CreateUserRequest> for NewUser {
    fn from(request: CreateUserRequest) -> Self {
        Self {
            username: request.username,
            email: request.email,
            display_name: request.display_name,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct UpdateUserRequest {
    #[serde(default)]
    pub email: PatchField<String>,
    #[serde(default)]
    pub display_name: PatchField<String>,
    #[serde(default)]
    pub status: PatchField<String>,
}

impl UpdateUserRequest {
    pub(super) fn into_changes(self) -> Result<UserChanges, UserError> {
        let email = match self.email {
            PatchField::Missing => None,
            PatchField::Null => {
                return Err(UserError::Validation(vec![
                    super::domain::ValidationIssue::new(
                        "email",
                        "NULL_NOT_ALLOWED",
                        "Email cannot be null",
                    ),
                ]));
            }
            PatchField::Value(value) => Some(value),
        };
        let display_name = match self.display_name {
            PatchField::Missing => None,
            PatchField::Null => Some(None),
            PatchField::Value(value) => Some(Some(value)),
        };
        let status = match self.status {
            PatchField::Missing => None,
            PatchField::Null => {
                return Err(UserError::Validation(vec![
                    super::domain::ValidationIssue::new(
                        "status",
                        "INVALID_STATUS",
                        "Status must be active or disabled",
                    ),
                ]));
            }
            PatchField::Value(value) => Some(UserStatus::parse(&value).ok_or_else(|| {
                UserError::Validation(vec![super::domain::ValidationIssue::new(
                    "status",
                    "INVALID_STATUS",
                    "Status must be active or disabled",
                )])
            })?),
        };
        Ok(UserChanges {
            email,
            display_name,
            status,
        })
    }
}

#[derive(Debug, Deserialize)]
#[serde(default)]
pub(super) struct ListUsersQuery {
    pub page: u64,
    pub page_size: u32,
    pub sort: Option<String>,
    pub status: Option<String>,
}

impl Default for ListUsersQuery {
    fn default() -> Self {
        Self {
            page: 1,
            page_size: 20,
            sort: None,
            status: None,
        }
    }
}

impl ListUsersQuery {
    pub(super) fn page_request(&self) -> PageRequest {
        PageRequest {
            page: self.page,
            page_size: self.page_size,
            sort: self.sort.clone(),
        }
    }
}

#[derive(Serialize)]
pub(super) struct UserResponse {
    pub id: SnowflakeId,
    pub username: String,
    pub email: String,
    pub display_name: Option<String>,
    pub status: UserStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<User> for UserResponse {
    fn from(user: User) -> Self {
        Self {
            id: user.id,
            username: user.username,
            email: user.email,
            display_name: user.display_name,
            status: user.status,
            created_at: user.created_at,
            updated_at: user.updated_at,
        }
    }
}

#[derive(Serialize)]
pub(super) struct UserListResponse {
    pub data: Vec<UserResponse>,
    pub pagination: Pagination,
    pub request_id: RequestId,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patch_dto_preserves_display_name_tri_state_and_rejects_null_email() {
        let missing: UpdateUserRequest =
            serde_json::from_str(r#"{"display_name":"  Sample  "}"#).unwrap();
        assert_eq!(
            missing.into_changes().unwrap().display_name,
            Some(Some("  Sample  ".into()))
        );
        let null: UpdateUserRequest = serde_json::from_str(r#"{"display_name":null}"#).unwrap();
        assert_eq!(null.into_changes().unwrap().display_name, Some(None));
        let missing_all: UpdateUserRequest = serde_json::from_str("{}").unwrap();
        assert_eq!(missing_all.into_changes().unwrap().display_name, None);
        let email_null: UpdateUserRequest = serde_json::from_str(r#"{"email":null}"#).unwrap();
        assert!(matches!(
            email_null.into_changes(),
            Err(UserError::Validation(_))
        ));
    }

    #[test]
    fn response_serializes_only_public_user_fields() {
        let user: User = User {
            id: "9007199254740993".parse().unwrap(),
            username: "alice".into(),
            email: "alice@example.com".into(),
            display_name: Some("Sample User".into()),
            status: UserStatus::Active,
            created_at: "2026-01-01T00:00:00Z".parse().unwrap(),
            updated_at: "2026-01-01T00:00:00Z".parse().unwrap(),
        };
        let response = serde_json::to_value(UserResponse::from(user)).unwrap();
        let object = response.as_object().unwrap();
        assert_eq!(object.len(), 7);
        assert_eq!(response["id"], "9007199254740993");
        assert_eq!(response["status"], "active");
        assert!(response.get("credential_hash").is_none());
        assert!(response.get("password").is_none());
    }
}
