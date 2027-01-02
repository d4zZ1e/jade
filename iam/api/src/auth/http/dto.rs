use crate::auth::domain::{LoginSession, Workspace, WorkspaceScope, WorkspaceUser};
use iam_http::SnowflakeId;
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct LoginRequest {
    pub username: String,
    pub password: SecretString,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RefreshRequest {
    pub refresh_token: SecretString,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SwitchTenantRequest {
    pub tenant_id: SnowflakeId,
}

#[derive(Serialize)]
pub(super) struct LoginResponse {
    pub token_type: &'static str,
    pub access_token: String,
    pub expires_in: u64,
    pub refresh_token: String,
    pub refresh_expires_in: u64,
    pub user: WorkspaceUserResponse,
    pub workspaces: Vec<WorkspaceResponse>,
    #[serde(rename = "defaultWorkspaceId")]
    pub default_workspace_id: Option<String>,
    pub permissions: Vec<String>,
}

impl From<LoginSession> for LoginResponse {
    fn from(session: LoginSession) -> Self {
        let (access, refresh) = session.tokens.into_secrets();
        Self {
            token_type: "Bearer",
            access_token: access.expose_secret().to_owned(),
            expires_in: crate::auth::domain::ACCESS_TOKEN_TTL_SECS,
            refresh_token: refresh.expose_secret().to_owned(),
            refresh_expires_in: crate::auth::domain::REFRESH_TOKEN_TTL_SECS,
            user: WorkspaceUserResponse::from(session.context.user),
            workspaces: session
                .context
                .workspaces
                .into_iter()
                .map(WorkspaceResponse::from)
                .collect(),
            default_workspace_id: session.context.default_workspace_id,
            permissions: session.permissions,
        }
    }
}

#[derive(Serialize)]
pub(super) struct WorkspaceUserResponse {
    pub id: SnowflakeId,
    pub name: String,
}

impl From<WorkspaceUser> for WorkspaceUserResponse {
    fn from(user: WorkspaceUser) -> Self {
        Self {
            id: user.id,
            name: user.name,
        }
    }
}

#[derive(Serialize)]
pub(super) struct WorkspaceResponse {
    pub id: String,
    pub scope: &'static str,
    #[serde(rename = "tenantId", skip_serializing_if = "Option::is_none")]
    pub tenant_id: Option<SnowflakeId>,
    pub name: String,
}

impl From<Workspace> for WorkspaceResponse {
    fn from(workspace: Workspace) -> Self {
        Self {
            id: workspace.id,
            scope: match workspace.scope {
                WorkspaceScope::Platform => "PLATFORM",
                WorkspaceScope::Tenant => "TENANT",
            },
            tenant_id: workspace.tenant_id,
            name: workspace.name,
        }
    }
}

#[derive(Serialize)]
pub(super) struct RefreshResponse {
    pub token_type: &'static str,
    pub access_token: String,
    pub expires_in: u64,
}

impl RefreshResponse {
    pub(super) fn new(access: SecretString) -> Self {
        Self {
            token_type: "Bearer",
            access_token: access.expose_secret().to_owned(),
            expires_in: crate::auth::domain::ACCESS_TOKEN_TTL_SECS,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_request_accepts_only_credentials() {
        let request: LoginRequest =
            serde_json::from_str(r#"{"username":"alice","password":"secret"}"#).unwrap();
        assert_eq!(request.username, "alice");

        assert!(
            serde_json::from_str::<LoginRequest>(
                r#"{"username":"alice","password":"secret","tenant_id":"not-an-id"}"#
            )
            .is_err()
        );
        assert!(
            serde_json::from_str::<LoginRequest>(
                r#"{"username":"alice","password":"secret","tenant_id":"9007199254740993","role":"admin"}"#
            )
            .is_err()
        );
    }

    #[test]
    fn switch_tenant_request_accepts_only_a_snowflake_tenant() {
        let request: SwitchTenantRequest =
            serde_json::from_str(r#"{"tenant_id":"9007199254740993"}"#).unwrap();
        assert_eq!(request.tenant_id, "9007199254740993".parse().unwrap());
        assert!(serde_json::from_str::<SwitchTenantRequest>(r#"{"tenant_id":"bad"}"#).is_err());
        assert!(
            serde_json::from_str::<SwitchTenantRequest>(
                r#"{"tenant_id":"9007199254740993","extra":true}"#
            )
            .is_err()
        );
    }
}
