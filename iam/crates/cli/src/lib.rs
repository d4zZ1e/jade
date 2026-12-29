//! Command parsing contains no business logic or secret CLI parameters.
use clap::{Args, Parser, Subcommand};
use iam_core::SnowflakeId;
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
}

mod lifecycle;
pub use lifecycle::{drain_http, shutdown_signal};
