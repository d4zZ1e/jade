use super::domain::TokenPair;
use iam_http::SnowflakeId;
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct LoginRequest {
    pub username: String,
    pub password: SecretString,
    #[serde(default)]
    pub tenant_id: Option<SnowflakeId>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RefreshRequest {
    pub refresh_token: SecretString,
}

#[derive(Serialize)]
pub(super) struct LoginResponse {
    pub token_type: &'static str,
    pub access_token: String,
    pub expires_in: u64,
    pub refresh_token: String,
    pub refresh_expires_in: u64,
}

impl From<TokenPair> for LoginResponse {
    fn from(pair: TokenPair) -> Self {
        let (access, refresh) = pair.into_secrets();
        Self {
            token_type: "Bearer",
            access_token: access.expose_secret().to_owned(),
            expires_in: super::domain::ACCESS_TOKEN_TTL_SECS,
            refresh_token: refresh.expose_secret().to_owned(),
            refresh_expires_in: super::domain::REFRESH_TOKEN_TTL_SECS,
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
    fn login_request_accepts_an_optional_tenant_scope() {
        let request: LoginRequest =
            serde_json::from_str(r#"{"username":"alice","password":"secret"}"#).unwrap();
        assert_eq!(request.tenant_id, None);

        let request: LoginRequest = serde_json::from_str(
            r#"{"username":"alice","password":"secret","tenant_id":"9007199254740993"}"#,
        )
        .unwrap();
        assert_eq!(request.tenant_id, Some("9007199254740993".parse().unwrap()));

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
}
