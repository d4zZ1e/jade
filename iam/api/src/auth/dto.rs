use super::domain::TokenPair;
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
