//! Layered configuration. Errors never include values or connection strings.

use figment::{
    Figment,
    providers::{Env, Format, Serialized, Toml},
};
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use std::{net::IpAddr, path::Path};

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AppConfig {
    pub server: ServerConfig,
    pub database: DatabaseConfig,
    pub snowflake: SnowflakeConfig,
    pub log: LogConfig,
    pub http: HttpConfig,
    pub auth: AuthConfig,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AuthConfig {
    #[serde(skip_serializing)]
    pub jwt_secret: Option<SecretString>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ServerConfig {
    pub host: IpAddr,
    pub port: u16,
    pub shutdown_timeout_secs: u64,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DatabaseConfig {
    pub url: Option<String>,
    pub max_connections: u32,
    pub min_connections: u32,
    pub acquire_timeout_secs: u64,
    pub idle_timeout_secs: u64,
    pub max_lifetime_secs: u64,
    pub statement_timeout_ms: u32,
    pub ssl_mode: String,
    pub ssl_root_cert: Option<String>,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SnowflakeConfig {
    pub worker_id: Option<u16>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LogConfig {
    pub level: String,
    pub format: String,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct HttpConfig {
    pub timeout_secs: u64,
    pub body_limit_bytes: usize,
    pub requests_per_second: u32,
    pub ip_requests_per_second: u32,
    pub rate_limit_capacity: usize,
    pub max_offset: u64,
    pub cors_origins: Vec<String>,
    pub trusted_proxies: Vec<ipnet::IpNet>,
    pub https_proxy: bool,
}
impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: IpAddr::from([0, 0, 0, 0]),
            port: 8080,
            shutdown_timeout_secs: 15,
        }
    }
}
impl Default for DatabaseConfig {
    fn default() -> Self {
        Self {
            url: None,
            max_connections: 25,
            min_connections: 0,
            acquire_timeout_secs: 5,
            idle_timeout_secs: 300,
            max_lifetime_secs: 1800,
            statement_timeout_ms: 25000,
            ssl_mode: "disable".into(),
            ssl_root_cert: None,
        }
    }
}
impl Default for LogConfig {
    fn default() -> Self {
        Self {
            level: "info".into(),
            format: "json".into(),
        }
    }
}
impl Default for HttpConfig {
    fn default() -> Self {
        Self {
            timeout_secs: 30,
            body_limit_bytes: 2 * 1024 * 1024,
            requests_per_second: 100,
            ip_requests_per_second: 100,
            rate_limit_capacity: 10000,
            max_offset: 100000,
            cors_origins: vec![],
            trusted_proxies: vec![],
            https_proxy: false,
        }
    }
}
/// Only explicit non-sensitive CLI values enter the highest-priority provider.
#[derive(Default, Serialize)]
pub struct Overrides {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server: Option<ServerOverrides>,
}
#[derive(Default, Serialize)]
pub struct ServerOverrides {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host: Option<IpAddr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
}
#[derive(Clone, Copy)]
pub enum Purpose {
    Serve,
    Migrate,
    Seed,
    Check,
}
#[derive(Debug, thiserror::Error)]
#[error("invalid configuration: {field}")]
pub struct ConfigError {
    pub field: &'static str,
}
fn invalid(field: &'static str) -> ConfigError {
    ConfigError { field }
}

pub fn load(
    dir: &Path,
    environment: &str,
    purpose: Purpose,
    overrides: &Overrides,
) -> Result<AppConfig, ConfigError> {
    if environment.is_empty()
        || !environment
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
    {
        return Err(invalid("environment"));
    }
    let defaults = dir.join("default.toml");
    let profile = dir.join(format!("{environment}.toml"));
    if !defaults.is_file() || !profile.is_file() {
        return Err(invalid("config files"));
    }
    let figment = Figment::from(Serialized::defaults(AppConfig::default()))
        .merge(Toml::file(defaults))
        .merge(Toml::file(profile))
        .merge(Env::prefixed("APP_").split("__"))
        .merge(Serialized::defaults(overrides));
    let config: AppConfig = figment
        .extract()
        .map_err(|_| invalid("field type or unknown field"))?;
    config.validate(environment, purpose)?;
    Ok(config)
}
impl AppConfig {
    pub fn validate(&self, environment: &str, purpose: Purpose) -> Result<(), ConfigError> {
        if self.server.port == 0 {
            return Err(invalid("server.port"));
        }
        if self.server.shutdown_timeout_secs == 0 {
            return Err(invalid("server.shutdown_timeout_secs"));
        }
        let d = &self.database;
        if d.url.as_deref().is_none_or(str::is_empty) {
            return Err(invalid("database.url"));
        }
        if d.max_connections == 0 || d.min_connections > d.max_connections {
            return Err(invalid("database connections"));
        }
        if [
            d.acquire_timeout_secs,
            d.idle_timeout_secs,
            d.max_lifetime_secs,
            u64::from(d.statement_timeout_ms),
        ]
        .contains(&0)
        {
            return Err(invalid("database timeout"));
        }
        if !["disable", "verify_full"].contains(&d.ssl_mode.as_str()) {
            return Err(invalid("database.ssl_mode"));
        }
        if matches!(purpose, Purpose::Serve | Purpose::Seed | Purpose::Check)
            && self.snowflake.worker_id.is_none()
        {
            return Err(invalid("snowflake.worker_id"));
        }
        if self.snowflake.worker_id.is_some_and(|w| w > 1023) {
            return Err(invalid("snowflake.worker_id"));
        }
        if matches!(purpose, Purpose::Serve | Purpose::Check) {
            let valid_secret = self
                .auth
                .jwt_secret
                .as_ref()
                .is_some_and(|secret| secret.expose_secret().len() >= 32);
            if !valid_secret {
                return Err(invalid("auth.jwt_secret"));
            }
        }
        if !["json", "pretty"].contains(&self.log.format.as_str()) || self.log.level.is_empty() {
            return Err(invalid("log"));
        }
        let h = &self.http;
        if h.timeout_secs == 0
            || h.body_limit_bytes == 0
            || h.requests_per_second == 0
            || h.ip_requests_per_second == 0
            || h.rate_limit_capacity == 0
        {
            return Err(invalid("http limits"));
        }
        if h.cors_origins.iter().any(|origin| {
            url::Url::parse(origin).map_or(true, |u| {
                !matches!(u.scheme(), "http" | "https")
                    || u.host_str().is_none()
                    || !u.username().is_empty()
                    || u.password().is_some()
                    || u.query().is_some()
                    || u.fragment().is_some()
                    || u.path() != "/"
                    || origin.ends_with('/')
            })
        }) {
            return Err(invalid("http.cors_origins"));
        }
        if tracing_subscriber::EnvFilter::try_new(&self.log.level).is_err() {
            return Err(invalid("log.level"));
        }
        if environment == "production" {
            if d.ssl_mode != "verify_full" {
                return Err(invalid("database.ssl_mode"));
            }
            if self.log.format != "json" {
                return Err(invalid("log.format"));
            }
            if !h.https_proxy || h.trusted_proxies.is_empty() {
                return Err(invalid("http HTTPS proxy"));
            }
        }
        Ok(())
    }
}

// Figment Jail requires its own unboxed Error in the test callback.
#[cfg(test)]
#[allow(clippy::result_large_err)]
mod tests {
    use super::*;
    #[test]
    fn priority_and_nested_environment() {
        figment::Jail::expect_with(|jail| {
            jail.create_file("default.toml", "[database]\nurl='postgres://unused'\nmax_connections=20\n[snowflake]\nworker_id=1\n[server]\nport=8000\n[auth]\njwt_secret='file-secret-0123456789abcdef0123456789'")?;
            jail.create_file(
                "development.toml",
                "[database]\nmax_connections=30\n[server]\nport=8001",
            )?;
            jail.set_env("APP_DATABASE__MAX_CONNECTIONS", 40);
            jail.set_env(
                "APP_AUTH__JWT_SECRET",
                "environment-secret-0123456789abcdef0123",
            );
            let c = load(
                Path::new("."),
                "development",
                Purpose::Check,
                &Overrides::default(),
            )
            .unwrap();
            assert_eq!(c.database.max_connections, 40);
            assert_eq!(c.server.port, 8001);
            assert_eq!(
                c.auth.jwt_secret.as_ref().unwrap().expose_secret(),
                "environment-secret-0123456789abcdef0123"
            );
            let c = load(
                Path::new("."),
                "development",
                Purpose::Check,
                &Overrides {
                    server: Some(ServerOverrides {
                        port: Some(9000),
                        host: None,
                    }),
                },
            )
            .unwrap();
            assert_eq!(c.server.port, 9000);
            assert_eq!(c.database.max_connections, 40);
            Ok(())
        });
    }
    #[test]
    fn validation_and_redaction() {
        let mut c = AppConfig::default();
        c.database.url = Some("SECRET_SENTINEL".into());
        assert_eq!(
            c.validate("development", Purpose::Serve).unwrap_err().field,
            "snowflake.worker_id"
        );
        assert!(c.validate("development", Purpose::Migrate).is_ok());
        assert!(c.validate("development", Purpose::Seed).is_err());
        c.snowflake.worker_id = Some(1024);
        assert!(c.validate("development", Purpose::Serve).is_err());
        c.snowflake.worker_id = Some(2);
        c.auth.jwt_secret = Some(SecretString::from(
            "0123456789abcdef0123456789abcdef".to_owned(),
        ));
        c.database.min_connections = 26;
        assert!(c.validate("development", Purpose::Serve).is_err());
        c.database.min_connections = 0;
        let e = c.validate("production", Purpose::Serve).unwrap_err();
        assert!(!format!("{e:?} {e}").contains("SECRET_SENTINEL"));
        assert!(
            load(
                Path::new("."),
                "../secrets",
                Purpose::Check,
                &Overrides::default()
            )
            .is_err()
        );
    }
    #[test]
    fn malformed_values_are_not_echoed() {
        figment::Jail::expect_with(|jail| {
            jail.create_file("default.toml", "[server]\nport='SECRET_SENTINEL'")?;
            jail.create_file("development.toml", "")?;
            let e = load(
                Path::new("."),
                "development",
                Purpose::Check,
                &Overrides::default(),
            )
            .err()
            .unwrap();
            assert!(!format!("{e:?} {e}").contains("SECRET_SENTINEL"));
            Ok(())
        });
    }
    #[test]
    fn configuration_limits_and_production_policy() {
        let mut c = AppConfig::default();
        c.database.url = Some("postgres://offline".into());
        c.snowflake.worker_id = Some(1);
        c.auth.jwt_secret = Some(SecretString::from(
            "0123456789abcdef0123456789abcdef".to_owned(),
        ));
        assert!(c.validate("development", Purpose::Serve).is_ok());
        c.server.port = 0;
        assert!(c.validate("development", Purpose::Serve).is_err());
        c.server.port = 8080;
        c.http.timeout_secs = 0;
        assert!(c.validate("development", Purpose::Serve).is_err());
        c.http.timeout_secs = 30;
        for origin in [
            "*",
            "http://",
            "https://host/path",
            "https://user:pass@host",
            "https://host?x=1",
        ] {
            c.http.cors_origins = vec![origin.into()];
            assert!(c.validate("development", Purpose::Serve).is_err());
        }
        c.http.cors_origins = vec!["https://example.com".into()];
        c.database.ssl_mode = "verify_full".into();
        c.http.https_proxy = true;
        c.http.trusted_proxies = vec!["127.0.0.1/32".parse().unwrap()];
        assert!(c.validate("production", Purpose::Serve).is_ok());
        c.log.format = "pretty".into();
        assert!(c.validate("production", Purpose::Serve).is_err());
    }
    #[test]
    fn jwt_secret_is_required_for_serving_and_redacted() {
        let mut c = AppConfig::default();
        c.database.url = Some("postgres://offline".into());
        c.snowflake.worker_id = Some(1);
        assert_eq!(
            c.validate("development", Purpose::Check).unwrap_err().field,
            "auth.jwt_secret"
        );
        assert_eq!(
            c.validate("development", Purpose::Serve).unwrap_err().field,
            "auth.jwt_secret"
        );
        assert!(c.validate("development", Purpose::Migrate).is_ok());
        c.auth.jwt_secret = Some(SecretString::from("short".to_owned()));
        assert_eq!(
            c.validate("development", Purpose::Check).unwrap_err().field,
            "auth.jwt_secret"
        );
        let sentinel = "sentinel-0123456789abcdef0123456789abcdef";
        c.auth.jwt_secret = Some(SecretString::from(sentinel.to_owned()));
        assert!(c.validate("development", Purpose::Check).is_ok());
        let debug = format!("{:?}", c.auth.jwt_secret);
        let serialized = serde_json::to_string(&c.auth).unwrap();
        assert!(!debug.contains(sentinel));
        assert!(!serialized.contains(sentinel));
    }
    #[test]
    fn required_files_are_not_optional() {
        figment::Jail::expect_with(|_| {
            assert!(
                load(
                    Path::new("missing"),
                    "development",
                    Purpose::Check,
                    &Overrides::default()
                )
                .is_err()
            );
            Ok(())
        });
    }
}
