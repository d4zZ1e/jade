use iam_cli::{Cli, Command, MigrationCommand, SeedArgs};
use iam_config::{Overrides, Purpose, ServerOverrides};
use std::{path::Path, process::ExitCode, sync::Arc, time::Duration};
use tracing::Instrument;

#[tokio::main]
async fn main() -> ExitCode {
    let cli = match Cli::try_parse_redacted_from(std::env::args_os()) {
        Ok(cli) => cli,
        Err(error) => error.exit(),
    };
    match run(cli).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            if tracing::dispatcher::has_been_set() {
                tracing::error!(event="command.failed", message=%message);
            } else {
                eprintln!("{message}");
            }
            ExitCode::FAILURE
        }
    }
}
async fn run(cli: Cli) -> Result<(), String> {
    let purpose = match cli.command {
        Command::Serve(_) => Purpose::Serve,
        Command::Migrate { .. } => Purpose::Migrate,
        Command::Seed(_) => Purpose::Seed,
        Command::Config { .. } => Purpose::Check,
    };
    let overrides = match &cli.command {
        Command::Serve(a) => Overrides {
            server: Some(ServerOverrides {
                host: a.host,
                port: a.port,
            }),
        },
        _ => Overrides::default(),
    };
    let config = iam_config::load(&cli.config_dir, &cli.env, purpose, &overrides)
        .map_err(|e| e.to_string())?;
    if matches!(cli.command, Command::Config { .. }) {
        println!("configuration valid");
        return Ok(());
    }
    if let Command::Migrate {
        command:
            MigrationCommand::Down {
                confirm_production,
                recovery_plan,
                ..
            },
    } = &cli.command
        && cli.env == "production"
        && (!confirm_production || !recovery_plan.as_ref().is_some_and(|p| p.is_file()))
    {
        return Err("production rollback requires --confirm-production and --recovery-plan".into());
    }
    iam_observability::init(
        &config.log.level,
        config.log.format == "json",
        &cli.env,
        env!("CARGO_PKG_VERSION"),
    )
    .map_err(|e| e.to_string())?;
    let span = tracing::info_span!("service",service="iam-api",environment=%cli.env,version=env!("CARGO_PKG_VERSION"));
    async {
        let d = &config.database;
        let ssl = if d.ssl_mode == "verify_full" {
            iam_database::PgSslMode::VerifyFull
        } else {
            iam_database::PgSslMode::Disable
        };
        let options = iam_database::connection_options(
            d.url.as_deref().ok_or("missing database.url")?,
            ssl,
            d.ssl_root_cert.as_deref().map(Path::new),
        )
        .map_err(|e| e.to_string())?;
        let pool_options = iam_database::PgPoolOptions::new()
            .max_connections(d.max_connections)
            .min_connections(d.min_connections)
            .acquire_timeout(Duration::from_secs(d.acquire_timeout_secs))
            .idle_timeout(Duration::from_secs(d.idle_timeout_secs))
            .max_lifetime(Duration::from_secs(d.max_lifetime_secs));
        let pool = iam_database::connect(options, pool_options, d.statement_timeout_ms)
            .await
            .map_err(|e| e.to_string())?;
        let result = match cli.command {
            Command::Migrate {
                command: MigrationCommand::Up,
            } => iam_database::migrate_up(&pool)
                .await
                .map_err(|e| e.to_string()),
            Command::Migrate {
                command: MigrationCommand::Status,
            } => match iam_database::migration_status(&pool).await {
                Ok(status) => {
                    for (version, applied) in status {
                        println!("{version}: {}", if applied { "applied" } else { "pending" })
                    }
                    Ok(())
                }
                Err(e) => Err(e.to_string()),
            },
            Command::Migrate {
                command: MigrationCommand::Down { steps, .. },
            } => iam_database::migrate_down(&pool, steps)
                .await
                .map_err(|e| e.to_string()),
            Command::Serve(_) => return serve(&config, pool).await,
            Command::Seed(args) => seed(&config, &pool, args).await,
            _ => Ok(()),
        };
        pool.close().await;
        result
    }
    .instrument(span)
    .await
}

async fn seed(
    config: &iam_config::AppConfig,
    pool: &iam_database::PgPool,
    args: SeedArgs,
) -> Result<(), String> {
    iam_database::verify_schema(pool)
        .await
        .map_err(|e| e.to_string())?;
    let ids = Arc::new(
        iam_core::SnowflakeGenerator::new(
            config
                .snowflake
                .worker_id
                .ok_or("missing snowflake.worker_id")?,
        )
        .map_err(|e| e.to_string())?,
    );
    let audit = iam_api::AuditService::new(pool.clone());
    let tenants = iam_api::TenantService::new(pool.clone(), ids.clone(), audit.clone());
    let users = iam_api::UserService::new(pool.clone(), ids.clone(), audit.clone());
    let members = iam_api::MemberService::new(
        pool.clone(),
        ids.clone(),
        audit.clone(),
        tenants.clone(),
        users.clone(),
    );
    let catalog = iam_api::CatalogService::new(pool.clone(), ids.clone(), audit.clone());
    let roles = iam_api::RoleService::new(
        pool.clone(),
        ids.clone(),
        audit.clone(),
        catalog.clone(),
        tenants,
        members,
        users.clone(),
    );
    catalog
        .sync()
        .await
        .map_err(|error| format!("catalog sync failed: {}", error.code()))?;
    roles
        .sync_system_roles()
        .await
        .map_err(|error| format!("system role sync failed: {}", error.code()))?;
    if let Some(user_id) = args.platform_admin_user_id {
        roles
            .bootstrap_platform_admin(user_id)
            .await
            .map_err(|error| format!("platform admin bootstrap failed: {}", error.code()))?;
    }
    if let Some(secret) = args.initial_admin_password {
        let credentials = iam_api::CredentialService::new(pool.clone(), ids, audit, users);
        let (metadata, created) = credentials
            .initialize_initial_admin_password(secret)
            .await
            .map_err(|error| format!("initial credential failed: {}", error.code()))?;
        println!(
            "initial credential {} user_id={} credential_id={}",
            if created { "created" } else { "already-exists" },
            metadata.user_id,
            metadata.id
        );
    }
    println!("authorization catalog and system roles synchronized");
    Ok(())
}

async fn serve(config: &iam_config::AppConfig, pool: iam_database::PgPool) -> Result<(), String> {
    iam_database::verify_schema(&pool)
        .await
        .map_err(|e| e.to_string())?;
    let ids = Arc::new(
        iam_core::SnowflakeGenerator::new(config.snowflake.worker_id.ok_or("missing worker")?)
            .map_err(|e| e.to_string())?,
    );
    let jwt_secret = config
        .auth
        .jwt_secret
        .clone()
        .ok_or("missing auth.jwt_secret")?;
    let services = Arc::new(iam_api::Services::new(
        pool.clone(),
        ids,
        jwt_secret,
        config.http.rate_limit_capacity,
    ));
    let http = &config.http;
    let router = iam_api::build_router(
        iam_api::AppState {
            services: services.clone(),
        },
        iam_http::HttpOptions {
            timeout: Duration::from_secs(http.timeout_secs),
            body_limit: http.body_limit_bytes,
            ip_rate: http.ip_requests_per_second,
            subject_rate: http.requests_per_second,
            rate_capacity: http.rate_limit_capacity,
            cors_origins: http.cors_origins.clone(),
            trusted_proxies: http.trusted_proxies.clone(),
            https: http.https_proxy,
        },
    )
    .map_err(|e| e.to_string())?;
    let listener = tokio::net::TcpListener::bind((config.server.host, config.server.port))
        .await
        .map_err(|_| "listener unavailable")?;
    services.set_ready(true);
    let closing = services.clone();
    let (result, deadline) = iam_cli::drain_http(
        listener,
        router,
        iam_cli::shutdown_signal(),
        Duration::from_secs(config.server.shutdown_timeout_secs),
        move || closing.set_ready(false),
    )
    .await;
    let result = result.map_err(|_| "HTTP server failed or shutdown deadline exceeded".to_owned());
    services.set_ready(false);
    services.ids.invalidate();
    if tokio::time::timeout_at(deadline, pool.close())
        .await
        .is_err()
    {
        return Err("shutdown deadline exceeded".into());
    }
    result
}
