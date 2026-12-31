//! Command parsing validates secret inputs without rendering their values.
use clap::{Args, Parser, Subcommand};
use iam_http::SnowflakeId;
use secrecy::SecretString;
use std::{net::IpAddr, path::PathBuf};
#[derive(Parser)]
#[command(
    name = "api-server",
    version,
    about = "Multi-tenant IAM infrastructure"
)]
pub struct Cli {
    #[arg(long, global = true, default_value = "development")]
    pub env: String,
    #[arg(long, global = true, default_value = "configs")]
    pub config_dir: PathBuf,
    #[command(subcommand)]
    pub command: Command,
}
impl Cli {
    /// Clap's ordinary diagnostic may echo unknown arguments or invalid values.
    /// Keep help/version, but render all parse failures from fixed text only.
    pub fn try_parse_redacted_from<I, T>(args: I) -> Result<Self, clap::Error>
    where
        I: IntoIterator<Item = T>,
        T: Into<std::ffi::OsString> + Clone,
    {
        Self::try_parse_from(args).map_err(|error| match error.kind() {
            clap::error::ErrorKind::DisplayHelp | clap::error::ErrorKind::DisplayVersion => error,
            kind => clap::Error::raw(kind, "invalid command line arguments; use --help"),
        })
    }
}
#[derive(Subcommand)]
pub enum Command {
    Serve(ServeArgs),
    Migrate {
        #[command(subcommand)]
        command: MigrationCommand,
    },
    Seed(SeedArgs),
    Config {
        #[command(subcommand)]
        command: ConfigCommand,
    },
}
#[derive(Args)]
pub struct ServeArgs {
    #[arg(long)]
    pub host: Option<IpAddr>,
    #[arg(long)]
    pub port: Option<u16>,
}
#[derive(Args)]
pub struct SeedArgs {
    #[arg(long)]
    pub platform_admin_user_id: Option<SnowflakeId>,
    /// Existing active tenant that receives its first trusted tenant administrator.
    #[arg(long, requires = "tenant_admin_user_id")]
    pub tenant_admin_tenant_id: Option<SnowflakeId>,
    /// Existing active global user to establish as the tenant's first administrator.
    #[arg(long, requires = "tenant_admin_tenant_id")]
    pub tenant_admin_user_id: Option<SnowflakeId>,
    /// Initialize only a missing credential for the active SQL-created administrator.
    #[arg(long, value_name = "PASSWORD", value_parser = parse_initial_admin_password,
          conflicts_with = "platform_admin_user_id")]
    pub initial_admin_password: Option<SecretString>,
}

fn parse_initial_admin_password(raw: &str) -> Result<SecretString, &'static str> {
    if !(iam_api::PASSWORD_MIN_BYTES..=iam_api::PASSWORD_MAX_BYTES).contains(&raw.len()) {
        return Err("initial administrator password must be 12-128 UTF-8 bytes");
    }
    Ok(SecretString::from(raw.to_owned()))
}
#[derive(Subcommand)]
pub enum MigrationCommand {
    Up,
    Status,
    Down {
        #[arg(long,default_value="1",value_parser=clap::value_parser!(u32).range(1..))]
        steps: u32,
        #[arg(long)]
        confirm_production: bool,
        #[arg(long)]
        recovery_plan: Option<PathBuf>,
    },
}
#[derive(Subcommand)]
pub enum ConfigCommand {
    Check,
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn commands_and_global_arguments() {
        for args in [
            vec!["serve"],
            vec!["migrate", "up"],
            vec!["migrate", "status"],
            vec!["migrate", "down", "--steps", "2"],
            vec!["seed"],
            vec!["config", "check"],
        ] {
            let mut argv = vec!["api-server"];
            argv.extend(args);
            argv.extend(["--env", "production"]);
            assert_eq!(Cli::try_parse_from(argv).unwrap().env, "production");
        }
        assert!(Cli::try_parse_from(["api-server", "migrate", "down", "--steps", "0"]).is_err());
        assert!(Cli::try_parse_from(["api-server", "serve", "--password", "secret"]).is_err());
        let parsed = Cli::try_parse_from([
            "api-server",
            "seed",
            "--platform-admin-user-id",
            "9007199254740993",
        ])
        .unwrap();
        match parsed.command {
            Command::Seed(args) => assert_eq!(
                args.platform_admin_user_id.unwrap().get(),
                9_007_199_254_740_993
            ),
            _ => panic!("expected seed"),
        }
        let parsed = Cli::try_parse_from([
            "api-server",
            "seed",
            "--tenant-admin-tenant-id",
            "100",
            "--tenant-admin-user-id",
            "200",
        ])
        .unwrap();
        let Command::Seed(args) = parsed.command else {
            panic!("expected seed")
        };
        assert_eq!(args.tenant_admin_tenant_id.unwrap().get(), 100);
        assert_eq!(args.tenant_admin_user_id.unwrap().get(), 200);
        assert!(
            Cli::try_parse_from(["api-server", "seed", "--tenant-admin-tenant-id", "100"]).is_err()
        );
    }
    #[test]
    fn every_help_level() {
        for args in [
            vec![],
            vec!["serve"],
            vec!["migrate"],
            vec!["migrate", "up"],
            vec!["migrate", "status"],
            vec!["migrate", "down"],
            vec!["seed"],
            vec!["config"],
            vec!["config", "check"],
        ] {
            let mut argv = vec!["api-server"];
            argv.extend(args);
            argv.push("--help");
            assert_eq!(
                Cli::try_parse_from(argv).err().unwrap().kind(),
                clap::error::ErrorKind::DisplayHelp
            );
        }
    }

    #[test]
    fn initial_secret_uses_raw_utf8_bytes_and_parser_errors_are_redacted() {
        use secrecy::ExposeSecret;
        for input in [" ".repeat(12), "a".repeat(128), "界".repeat(4)] {
            let parsed = Cli::try_parse_redacted_from([
                "api-server",
                "seed",
                "--initial-admin-password",
                &input,
            ])
            .unwrap();
            let Command::Seed(args) = parsed.command else {
                panic!("expected seed")
            };
            assert_eq!(args.initial_admin_password.unwrap().expose_secret(), &input);
        }
        for input in ["a".repeat(11), "a".repeat(129), "界".repeat(43)] {
            assert!(
                Cli::try_parse_redacted_from([
                    "api-server",
                    "seed",
                    "--initial-admin-password",
                    &input
                ])
                .is_err()
            );
        }
        let sentinel = "sensitive-cli-unique-sentinel";
        for tail in [
            vec!["seed", sentinel],
            vec!["seed", "--initial-admin-password"],
            vec![
                "seed",
                "--initial-admin-password",
                sentinel,
                "--initial-admin-password",
                sentinel,
            ],
            vec![
                "seed",
                "--initial-admin-password",
                sentinel,
                "--platform-admin-user-id",
                "123",
            ],
            vec!["seed", "--platform-admin-user-id", sentinel],
            vec![
                "seed",
                "--initial-admin-password",
                sentinel,
                "--unknown",
                sentinel,
            ],
            vec!["serve", "--initial-admin-password", sentinel],
        ] {
            let args = std::iter::once("api-server").chain(tail);
            let error = Cli::try_parse_redacted_from(args).err().unwrap();
            assert!(!error.to_string().contains(sentinel));
            assert!(!format!("{error:?}").contains(sentinel));
        }
    }
}

mod lifecycle;
pub use lifecycle::{drain_http, shutdown_signal};
