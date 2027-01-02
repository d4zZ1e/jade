use crate::auth::domain::error::TokenError;
use crate::auth::domain::{JWT_ISSUER, TokenClaims, TokenKind, TokenPair};
use chrono::Utc;
use iam_http::SnowflakeId;
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
use secrecy::{ExposeSecret, SecretString};
use uuid::Uuid;

#[derive(Clone)]
pub(crate) struct JwtCodec {
    encoding: EncodingKey,
    decoding: DecodingKey,
}

impl JwtCodec {
    pub(crate) fn new(secret: &SecretString) -> Self {
        let bytes = secret.expose_secret().as_bytes();
        Self {
            encoding: EncodingKey::from_secret(bytes),
            decoding: DecodingKey::from_secret(bytes),
        }
    }

    pub(crate) fn issue_pair(
        &self,
        user_id: SnowflakeId,
        tenant_id: Option<SnowflakeId>,
    ) -> Result<TokenPair, TokenError> {
        let now = unix_now()?;
        let access = self.issue(user_id, tenant_id, TokenKind::Access, now)?;
        let refresh = self.issue(user_id, tenant_id, TokenKind::Refresh, now)?;
        Ok(TokenPair::new(access, refresh))
    }

    pub(crate) fn issue_access(
        &self,
        user_id: SnowflakeId,
        tenant_id: Option<SnowflakeId>,
    ) -> Result<SecretString, TokenError> {
        self.issue(user_id, tenant_id, TokenKind::Access, unix_now()?)
    }

    pub(crate) fn verify_access(
        &self,
        token: &str,
    ) -> Result<(SnowflakeId, Option<SnowflakeId>), TokenError> {
        self.verify(token, TokenKind::Access)
    }

    pub(crate) fn verify_refresh(
        &self,
        token: &str,
    ) -> Result<(SnowflakeId, Option<SnowflakeId>), TokenError> {
        self.verify(token, TokenKind::Refresh)
    }

    fn issue(
        &self,
        user_id: SnowflakeId,
        tenant_id: Option<SnowflakeId>,
        kind: TokenKind,
        now: u64,
    ) -> Result<SecretString, TokenError> {
        let claims = TokenClaims::new(user_id, tenant_id, kind, now, Uuid::now_v7().to_string());
        let token = encode(&Header::new(Algorithm::HS256), &claims, &self.encoding)
            .map_err(|_| TokenError::Signing)?;
        Ok(SecretString::from(token))
    }

    fn verify(
        &self,
        token: &str,
        expected_kind: TokenKind,
    ) -> Result<(SnowflakeId, Option<SnowflakeId>), TokenError> {
        let mut validation = Validation::new(Algorithm::HS256);
        validation.leeway = 0;
        validation.validate_exp = true;
        validation.validate_aud = true;
        validation.set_issuer(&[JWT_ISSUER]);
        validation.set_audience(&[expected_kind.audience()]);
        validation.set_required_spec_claims(&["exp", "iss", "aud", "sub"]);
        let claims = decode::<TokenClaims>(token, &self.decoding, &validation)
            .map_err(|_| TokenError::Invalid)?
            .claims;
        if claims.token_type != expected_kind
            || claims.iss != JWT_ISSUER
            || claims.aud != expected_kind.audience()
            || claims.jti.is_empty()
            || claims.iat == 0
        {
            return Err(TokenError::Invalid);
        }
        let user_id = claims.sub.parse().map_err(|_| TokenError::Invalid)?;
        let tenant_id = claims
            .tenant_id
            .as_deref()
            .map(str::parse)
            .transpose()
            .map_err(|_| TokenError::Invalid)?;
        Ok((user_id, tenant_id))
    }
}

fn unix_now() -> Result<u64, TokenError> {
    u64::try_from(Utc::now().timestamp()).map_err(|_| TokenError::Signing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::domain::{ACCESS_TOKEN_TTL_SECS, REFRESH_TOKEN_TTL_SECS};
    use std::{
        collections::HashSet,
        io,
        sync::{Arc, Mutex},
    };
    use tracing_subscriber::fmt::MakeWriter;

    #[derive(Clone)]
    struct Capture(Arc<Mutex<Vec<u8>>>);

    impl<'a> MakeWriter<'a> for Capture {
        type Writer = Capture;

        fn make_writer(&'a self) -> Self::Writer {
            self.clone()
        }
    }

    impl io::Write for Capture {
        fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buffer);
            Ok(buffer.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn secret(value: &str) -> SecretString {
        SecretString::from(value.to_owned())
    }

    fn codec(value: &str) -> JwtCodec {
        JwtCodec::new(&secret(value))
    }

    fn claims(user_id: SnowflakeId, kind: TokenKind, iat: u64, exp: u64) -> TokenClaims {
        TokenClaims {
            iss: JWT_ISSUER.to_owned(),
            aud: kind.audience().to_owned(),
            sub: user_id.to_string(),
            tenant_id: None,
            jti: "test-jti".into(),
            iat,
            exp,
            token_type: kind,
        }
    }

    fn decode_claims(codec: &JwtCodec, token: &str, kind: TokenKind) -> TokenClaims {
        let mut validation = Validation::new(Algorithm::HS256);
        validation.leeway = 0;
        validation.set_issuer(&[JWT_ISSUER]);
        validation.set_audience(&[kind.audience()]);
        decode::<TokenClaims>(token, &codec.decoding, &validation)
            .unwrap()
            .claims
    }

    #[test]
    fn issues_and_verifies_only_the_requested_token_kind() {
        let codec = codec("5537005c5a6c6d6e6f707172737475767778797a7b7c7d7e");
        let user_id: SnowflakeId = "9007199254740993".parse().unwrap();
        let pair = codec.issue_pair(user_id, None).unwrap();
        assert_eq!(
            codec
                .verify_access(pair.access_secret().expose_secret())
                .unwrap(),
            (user_id, None)
        );
        assert_eq!(
            codec
                .verify_refresh(pair.refresh_secret().expose_secret())
                .unwrap(),
            (user_id, None)
        );
        assert_eq!(
            codec.verify_access(pair.refresh_secret().expose_secret()),
            Err(TokenError::Invalid)
        );
        assert_eq!(
            codec.verify_refresh(pair.access_secret().expose_secret()),
            Err(TokenError::Invalid)
        );
    }

    #[test]
    fn claims_match_exact_ttls_and_have_unique_jti() {
        let codec = codec("5537005c5a6c6d6e6f707172737475767778797a7b7c7d7e");
        let user_id: SnowflakeId = "9007199254740993".parse().unwrap();
        let first = codec.issue_pair(user_id, None).unwrap();
        let second = codec.issue_pair(user_id, None).unwrap();
        let header = jsonwebtoken::decode_header(first.access_secret().expose_secret()).unwrap();
        assert_eq!(header.alg, Algorithm::HS256);
        let decoded = decode_claims(
            &codec,
            first.access_secret().expose_secret(),
            TokenKind::Access,
        );
        assert_eq!(decoded.exp - decoded.iat, ACCESS_TOKEN_TTL_SECS);
        let refresh_decoded = decode_claims(
            &codec,
            first.refresh_secret().expose_secret(),
            TokenKind::Refresh,
        );
        assert_eq!(
            refresh_decoded.exp - refresh_decoded.iat,
            REFRESH_TOKEN_TTL_SECS
        );
        let mut ids = HashSet::new();
        for (token, kind) in [
            (first.access_secret().expose_secret(), TokenKind::Access),
            (first.refresh_secret().expose_secret(), TokenKind::Refresh),
            (second.access_secret().expose_secret(), TokenKind::Access),
            (second.refresh_secret().expose_secret(), TokenKind::Refresh),
        ] {
            assert!(ids.insert(decode_claims(&codec, token, kind).jti));
        }
    }

    #[test]
    fn rejects_tampering_wrong_alg_issuer_audience_and_expiry() {
        let codec = codec("5537005c5a6c6d6e6f707172737475767778797a7b7c7d7e");
        let user_id: SnowflakeId = "9007199254740993".parse().unwrap();
        let now = unix_now().unwrap();
        let pair = codec.issue_pair(user_id, None).unwrap();
        let access = pair.access_secret().expose_secret();
        let signature_start = access.rfind('.').unwrap() + 1;
        let mut tampered = access.as_bytes().to_vec();
        tampered[signature_start] = if tampered[signature_start] == b'A' {
            b'B'
        } else {
            b'A'
        };
        assert_eq!(
            codec.verify_access(std::str::from_utf8(&tampered).unwrap()),
            Err(TokenError::Invalid)
        );

        let wrong_alg = encode(
            &Header::new(Algorithm::HS384),
            &claims(user_id, TokenKind::Access, now, now + 100),
            &codec.encoding,
        )
        .unwrap();
        assert_eq!(codec.verify_access(&wrong_alg), Err(TokenError::Invalid));

        let wrong_issuer = encode(
            &Header::new(Algorithm::HS256),
            &TokenClaims {
                iss: "other".into(),
                ..claims(user_id, TokenKind::Access, now, now + 100)
            },
            &codec.encoding,
        )
        .unwrap();
        assert_eq!(codec.verify_access(&wrong_issuer), Err(TokenError::Invalid));

        let wrong_audience = encode(
            &Header::new(Algorithm::HS256),
            &TokenClaims {
                aud: "other".into(),
                ..claims(user_id, TokenKind::Access, now, now + 100)
            },
            &codec.encoding,
        )
        .unwrap();
        assert_eq!(
            codec.verify_access(&wrong_audience),
            Err(TokenError::Invalid)
        );

        let expired = encode(
            &Header::new(Algorithm::HS256),
            &claims(user_id, TokenKind::Access, 1, 2),
            &codec.encoding,
        )
        .unwrap();
        assert_eq!(codec.verify_access(&expired), Err(TokenError::Invalid));
    }

    #[test]
    fn tenant_scope_round_trips_and_rejects_invalid_claims() {
        let codec = codec("5537005c5a6c6d6e6f707172737475767778797a7b7c7d7e");
        let user_id: SnowflakeId = "9007199254740993".parse().unwrap();
        let tenant_id: SnowflakeId = "9007199254740994".parse().unwrap();
        let now = unix_now().unwrap();

        let pair = codec.issue_pair(user_id, Some(tenant_id)).unwrap();
        assert_eq!(
            codec
                .verify_access(pair.access_secret().expose_secret())
                .unwrap(),
            (user_id, Some(tenant_id))
        );
        assert_eq!(
            codec
                .verify_refresh(pair.refresh_secret().expose_secret())
                .unwrap(),
            (user_id, Some(tenant_id))
        );
        let access_claims = decode_claims(
            &codec,
            pair.access_secret().expose_secret(),
            TokenKind::Access,
        );
        let refresh_claims = decode_claims(
            &codec,
            pair.refresh_secret().expose_secret(),
            TokenKind::Refresh,
        );
        assert_eq!(access_claims.tenant_id.as_deref(), Some("9007199254740994"));
        assert_eq!(
            refresh_claims.tenant_id.as_deref(),
            Some("9007199254740994")
        );

        let unscoped = codec.issue_pair(user_id, None).unwrap();
        assert_eq!(
            codec
                .verify_access(unscoped.access_secret().expose_secret())
                .unwrap(),
            (user_id, None)
        );
        let unscoped_claims = decode_claims(
            &codec,
            unscoped.access_secret().expose_secret(),
            TokenKind::Access,
        );
        assert!(unscoped_claims.tenant_id.is_none());

        let invalid_tenant = encode(
            &Header::new(Algorithm::HS256),
            &TokenClaims {
                tenant_id: Some("not-an-id".into()),
                ..claims(user_id, TokenKind::Access, now, now + 100)
            },
            &codec.encoding,
        )
        .unwrap();
        assert_eq!(
            codec.verify_access(&invalid_tenant),
            Err(TokenError::Invalid)
        );
    }

    #[test]
    fn token_errors_do_not_echo_tokens_or_secrets() {
        let secret_sentinel = "0123456789abcdef0123456789abcdef-sentinel-secret";
        let token_sentinel = "sentinel-token-value-that-must-never-appear";
        let codec = codec(secret_sentinel);
        let error = codec.verify_access(token_sentinel).unwrap_err();
        let rendered = format!("{error} {error:?}");
        assert!(!rendered.contains(secret_sentinel));
        assert!(!rendered.contains(token_sentinel));

        let capture = Capture(Arc::new(Mutex::new(Vec::new())));
        let subscriber = tracing_subscriber::fmt()
            .with_env_filter("trace")
            .with_ansi(false)
            .with_writer(capture.clone())
            .finish();
        tracing::subscriber::with_default(subscriber, || {
            tracing::warn!(error = ?error, "token rejected");
        });
        let logged = String::from_utf8(capture.0.lock().unwrap().clone()).unwrap();
        assert!(!logged.contains(secret_sentinel));
        assert!(!logged.contains(token_sentinel));
    }
}
