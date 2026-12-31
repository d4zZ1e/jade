use super::domain::{AccessibleTenant, AuthContext, LoginSession};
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
    pub auth_context: AuthContextResponse,
}

impl From<LoginSession> for LoginResponse {
    fn from(session: LoginSession) -> Self {
        let (access, refresh) = session.tokens.into_secrets();
        Self {
            token_type: "Bearer",
            access_token: access.expose_secret().to_owned(),
            expires_in: super::domain::ACCESS_TOKEN_TTL_SECS,
            refresh_token: refresh.expose_secret().to_owned(),
            refresh_expires_in: super::domain::REFRESH_TOKEN_TTL_SECS,
            auth_context: AuthContextResponse::from(session.context),
        }
    }
}

#[derive(Serialize)]
pub(super) struct AuthContextResponse {
    pub user_id: SnowflakeId,
    pub username: String,
    pub display_name: Option<String>,
    pub is_platform_admin: bool,
    pub current_tenant_id: Option<SnowflakeId>,
    pub tenants: Vec<AccessibleTenantResponse>,
}

impl From<AuthContext> for AuthContextResponse {
    fn from(context: AuthContext) -> Self {
        Self {
            user_id: context.user_id,
            username: context.username,
            display_name: context.display_name,
            is_platform_admin: context.is_platform_admin,
            current_tenant_id: context.current_tenant_id,
            tenants: context
                .tenants
                .into_iter()
                .map(AccessibleTenantResponse::from)
                .collect(),
        }
    }
}

#[derive(Serialize)]
pub(super) struct AccessibleTenantResponse {
    pub id: SnowflakeId,
    pub code: String,
    pub name: String,
}

impl From<AccessibleTenant> for AccessibleTenantResponse {
    fn from(tenant: AccessibleTenant) -> Self {
        Self {
            id: tenant.id,
            code: tenant.code,
            name: tenant.name,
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
            expires_in: super::domain::ACCESS_TOKEN_TTL_SECS,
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
