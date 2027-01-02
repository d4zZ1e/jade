pub(crate) mod error;

use iam_http::SnowflakeId;
use secrecy::SecretString;
use serde::{Deserialize, Serialize};

pub(crate) const ACCESS_TOKEN_TTL_SECS: u64 = 86_400;
pub(crate) const REFRESH_TOKEN_TTL_SECS: u64 = 1_296_000;
pub(crate) const JWT_ISSUER: &str = "iam-api";
pub(crate) const ACCESS_TOKEN_AUDIENCE: &str = "iam-api";
pub(crate) const REFRESH_TOKEN_AUDIENCE: &str = "iam-refresh";

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TokenKind {
    Access,
    Refresh,
}

impl TokenKind {
    pub(crate) fn audience(self) -> &'static str {
        match self {
            Self::Access => ACCESS_TOKEN_AUDIENCE,
            Self::Refresh => REFRESH_TOKEN_AUDIENCE,
        }
    }

    pub(crate) fn ttl_secs(self) -> u64 {
        match self {
            Self::Access => ACCESS_TOKEN_TTL_SECS,
            Self::Refresh => REFRESH_TOKEN_TTL_SECS,
        }
    }
}

#[derive(Clone, Deserialize, Serialize)]
pub(crate) struct TokenClaims {
    pub(crate) iss: String,
    pub(crate) aud: String,
    pub(crate) sub: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) tenant_id: Option<String>,
    pub(crate) jti: String,
    pub(crate) iat: u64,
    pub(crate) exp: u64,
    pub(crate) token_type: TokenKind,
}

impl TokenClaims {
    pub(crate) fn new(
        user_id: SnowflakeId,
        tenant_id: Option<SnowflakeId>,
        kind: TokenKind,
        now: u64,
        jti: String,
    ) -> Self {
        Self {
            iss: JWT_ISSUER.to_owned(),
            aud: kind.audience().to_owned(),
            sub: user_id.to_string(),
            tenant_id: tenant_id.map(|id| id.to_string()),
            jti,
            iat: now,
            exp: now + kind.ttl_secs(),
            token_type: kind,
        }
    }
}

pub(crate) struct TokenPair {
    access: SecretString,
    refresh: SecretString,
}

impl TokenPair {
    pub(crate) fn new(access: SecretString, refresh: SecretString) -> Self {
        Self { access, refresh }
    }

    #[cfg(test)]
    pub(crate) fn access_secret(&self) -> &SecretString {
        &self.access
    }

    #[cfg(test)]
    pub(crate) fn refresh_secret(&self) -> &SecretString {
        &self.refresh
    }

    pub(crate) fn into_secrets(self) -> (SecretString, SecretString) {
        (self.access, self.refresh)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct WorkspaceUser {
    pub(crate) id: SnowflakeId,
    pub(crate) name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WorkspaceScope {
    Platform,
    Tenant,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Workspace {
    pub(crate) id: String,
    pub(crate) scope: WorkspaceScope,
    pub(crate) tenant_id: Option<SnowflakeId>,
    pub(crate) name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct WorkspaceContext {
    pub(crate) user: WorkspaceUser,
    pub(crate) workspaces: Vec<Workspace>,
    pub(crate) default_workspace_id: Option<String>,
}

pub(crate) struct LoginSession {
    pub(crate) tokens: TokenPair,
    pub(crate) context: WorkspaceContext,
    /// 会话面向工作空间的有效权限码快照：登录为平台工作空间，租户切换为本次目标租户。
    pub(crate) permissions: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use secrecy::ExposeSecret;

    #[test]
    fn claims_have_exact_timing_and_protocol_fields() {
        let user_id: SnowflakeId = "9007199254740993".parse().unwrap();
        let access = TokenClaims::new(user_id, None, TokenKind::Access, 100, "access-jti".into());
        let refresh =
            TokenClaims::new(user_id, None, TokenKind::Refresh, 100, "refresh-jti".into());
        assert_eq!(access.iss, JWT_ISSUER);
        assert_eq!(access.aud, ACCESS_TOKEN_AUDIENCE);
        assert_eq!(refresh.aud, REFRESH_TOKEN_AUDIENCE);
        assert_eq!(access.token_type, TokenKind::Access);
        assert_eq!(refresh.token_type, TokenKind::Refresh);
        assert_eq!(access.exp - access.iat, ACCESS_TOKEN_TTL_SECS);
        assert_eq!(refresh.exp - refresh.iat, REFRESH_TOKEN_TTL_SECS);
        let value = serde_json::to_value(&access).unwrap();
        assert_eq!(
            value.as_object().unwrap().keys().collect::<Vec<_>>(),
            vec!["aud", "exp", "iat", "iss", "jti", "sub", "token_type"]
        );
        assert_eq!(value["sub"], "9007199254740993");
        assert_eq!(value["token_type"], "access");
        assert!(value.get("tenant_id").is_none());
    }

    #[test]
    fn tenant_scope_is_optional_and_serialized_when_present() {
        let user_id: SnowflakeId = "9007199254740993".parse().unwrap();
        let tenant_id: SnowflakeId = "9007199254740994".parse().unwrap();
        let access = TokenClaims::new(
            user_id,
            Some(tenant_id),
            TokenKind::Access,
            100,
            "jti".into(),
        );
        let refresh = TokenClaims::new(
            user_id,
            Some(tenant_id),
            TokenKind::Refresh,
            100,
            "jti".into(),
        );
        let access_value = serde_json::to_value(&access).unwrap();
        let refresh_value = serde_json::to_value(&refresh).unwrap();
        assert_eq!(access_value["tenant_id"], "9007199254740994");
        assert_eq!(refresh_value["tenant_id"], "9007199254740994");
        assert_eq!(
            access_value.as_object().unwrap().keys().collect::<Vec<_>>(),
            vec![
                "aud",
                "exp",
                "iat",
                "iss",
                "jti",
                "sub",
                "tenant_id",
                "token_type"
            ]
        );
    }

    #[test]
    fn token_pair_keeps_tokens_in_secret_containers() {
        let access = "access-sentinel";
        let refresh = "refresh-sentinel";
        let pair = TokenPair::new(
            SecretString::from(access.to_owned()),
            SecretString::from(refresh.to_owned()),
        );
        assert_eq!(pair.access_secret().expose_secret(), access);
        assert_eq!(pair.refresh_secret().expose_secret(), refresh);
    }
}
