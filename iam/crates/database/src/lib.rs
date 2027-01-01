//! PostgreSQL infrastructure; no IAM business rules live in this crate.
pub use sqlx::postgres::PgConnectOptions;
use sqlx::{
    ConnectOptions, SqlSafeStr,
    migrate::{Migrate, Migration, MigrationType, Migrator},
};
pub use sqlx::{
    PgConnection, PgPool,
    postgres::{PgPoolOptions, PgSslMode},
};
use std::{borrow::Cow, path::Path, str::FromStr, sync::LazyLock};

const LEGACY_INITIAL_DATA_VERSION: i64 = 202612290002;
const LEGACY_INITIAL_DATA_CHECKSUM: &str = "31d55b14760737cceffc353bd13a11c34d658d3af040e9c72a9b44ac37ec0faa961b30950fb07e81fbc6962915111609";

pub static MIGRATOR: LazyLock<Migrator> = LazyLock::new(|| Migrator {
    migrations: Cow::Owned(vec![
        migration(
            202612280001,
            "foundation",
            MigrationType::ReversibleUp,
            include_str!("../../../migrations/202612280001_foundation.up.sql"),
        ),
        migration(
            202612280001,
            "foundation",
            MigrationType::ReversibleDown,
            include_str!("../../../migrations/202612280001_foundation.down.sql"),
        ),
        migration(
            202612280002,
            "remove worker coordination",
            MigrationType::ReversibleUp,
            include_str!("../../../migrations/202612280002_remove_worker_coordination.up.sql"),
        ),
        migration(
            202612280002,
            "remove worker coordination",
            MigrationType::ReversibleDown,
            include_str!("../../../migrations/202612280002_remove_worker_coordination.down.sql"),
        ),
        migration(
            202612280003,
            "user credentials",
            MigrationType::ReversibleUp,
            include_str!("../../../migrations/202612280003_user_credentials.up.sql"),
        ),
        migration(
            202612280003,
            "user credentials",
            MigrationType::ReversibleDown,
            include_str!("../../../migrations/202612280003_user_credentials.down.sql"),
        ),
        migration(
            202612280004,
            "request id uuid",
            MigrationType::ReversibleUp,
            include_str!("../../../migrations/202612280004_request_id_uuid.up.sql"),
        ),
        migration(
            202612280004,
            "request id uuid",
            MigrationType::ReversibleDown,
            include_str!("../../../migrations/202612280004_request_id_uuid.down.sql"),
        ),
        migration(
            202612280005,
            "tenant membership",
            MigrationType::ReversibleUp,
            include_str!("../../../migrations/202612280005_tenant_membership.up.sql"),
        ),
        migration(
            202612280005,
            "tenant membership",
            MigrationType::ReversibleDown,
            include_str!("../../../migrations/202612280005_tenant_membership.down.sql"),
        ),
        migration(
            202612290001,
            "unified authorization",
            MigrationType::ReversibleUp,
            include_str!("../../../migrations/202612290001_unified_authorization.up.sql"),
        ),
        migration(
            202612290001,
            "unified authorization",
            MigrationType::ReversibleDown,
            include_str!("../../../migrations/202612290001_unified_authorization.down.sql"),
        ),
        migration(
            202612310001,
            "initial data",
            MigrationType::Simple,
            include_str!("../../../migrations/initial_data.sql"),
        ),
        migration(
            202701010001,
            "tenant overview permission",
            MigrationType::Simple,
            include_str!("../../../migrations/202701010001_tenant_overview_permission.sql"),
        ),
    ]),
    ignore_missing: true,
    ..Migrator::DEFAULT
});

fn migration(
    version: i64,
    description: &'static str,
    migration_type: MigrationType,
    sql: &'static str,
) -> Migration {
    Migration::new(
        version,
        Cow::Borrowed(description),
        migration_type,
        sql.into_sql_str(),
        false,
    )
}
#[derive(Debug, Clone, Copy, thiserror::Error, PartialEq, Eq)]
pub enum DbError {
    #[error("resource conflict")]
    Conflict,
    #[error("invalid association")]
    Reference,
    #[error("database unavailable")]
    Unavailable,
    #[error("database operation failed")]
    Internal,
    #[error("migration failed")]
    Migration,
    #[error("invalid database configuration")]
    Configuration,
}
impl From<sqlx::Error> for DbError {
    fn from(e: sqlx::Error) -> Self {
        match e {
            sqlx::Error::PoolTimedOut
            | sqlx::Error::PoolClosed
            | sqlx::Error::Io(_)
            | sqlx::Error::Tls(_) => Self::Unavailable,
            _ => Self::Internal,
        }
    }
}
/// Constraint rules belong to the owning application's repository. Both the
/// SQLSTATE and exact known name must match; unregistered errors remain internal.
pub fn map_known_constraints(error: sqlx::Error, rules: &[(&str, &str, DbError)]) -> DbError {
    if let sqlx::Error::Database(database) = &error
        && let Some((_, _, mapped)) = rules.iter().find(|(state, name, _)| {
            database.code().as_deref() == Some(*state) && database.constraint() == Some(*name)
        })
    {
        return *mapped;
    }
    error.into()
}
pub fn connection_options(
    url: &str,
    ssl_mode: PgSslMode,
    ca: Option<&Path>,
) -> Result<PgConnectOptions, DbError> {
    let mut opts = PgConnectOptions::from_str(url)
        .map_err(|_| DbError::Configuration)?
        .ssl_mode(ssl_mode)
        .disable_statement_logging();
    if let Some(ca) = ca {
        opts = opts.ssl_root_cert(ca)
    }
    Ok(opts)
}
pub async fn connect(
    options: PgConnectOptions,
    pool: PgPoolOptions,
    statement_ms: u32,
) -> Result<PgPool, DbError> {
    pool.after_connect(move |conn, _| {
        Box::pin(async move {
            sqlx::query("SELECT set_config('statement_timeout', $1, false)")
                .bind(statement_ms.to_string())
                .execute(conn)
                .await?;
            Ok(())
        })
    })
    .connect_with(options)
    .await
    .map_err(Into::into)
}
pub async fn health(pool: &PgPool) -> Result<(), DbError> {
    sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(pool)
        .await
        .map(|_| ())
        .map_err(Into::into)
}
pub async fn migrate_up(pool: &PgPool) -> Result<(), DbError> {
    // SQLx returns early on failed SQL/checksums; a physical dedicated connection
    // guarantees any session migration lock is released on every error path.
    let mut connection = pool.acquire().await?.detach();
    preflight_applied_migrations(&mut connection).await?;
    let result = MIGRATOR
        .run(&mut connection)
        .await
        .map_err(|_| DbError::Migration);
    drop(connection);
    result
}
pub async fn migration_status(pool: &PgPool) -> Result<Vec<(i64, bool)>, DbError> {
    let mut connection = pool.acquire().await?;
    connection
        .ensure_migrations_table("_sqlx_migrations")
        .await
        .map_err(|_| DbError::Migration)?;
    status_connection(&mut connection).await
}
/// Read-only startup check. An empty, pending, dirty or incompatible schema
/// fails before listening; serve never creates the migration metadata table.
pub async fn verify_schema(pool: &PgPool) -> Result<(), DbError> {
    let mut connection = pool.acquire().await?;
    let status = status_connection(&mut connection).await?;
    if status.iter().all(|(_, applied)| *applied) {
        Ok(())
    } else {
        Err(DbError::Migration)
    }
}
async fn status_connection(c: &mut PgConnection) -> Result<Vec<(i64, bool)>, DbError> {
    if c.dirty_version("_sqlx_migrations")
        .await
        .map_err(|_| DbError::Migration)?
        .is_some()
    {
        return Err(DbError::Migration);
    }
    let applied = c
        .list_applied_migrations("_sqlx_migrations")
        .await
        .map_err(|_| DbError::Migration)?;
    for applied_migration in &applied {
        if let Some(migration) = MIGRATOR.iter().find(|migration| {
            migration.migration_type.is_up_migration()
                && migration.version == applied_migration.version
        }) {
            if applied_migration.checksum.as_ref() != migration.checksum.as_ref() {
                return Err(DbError::Migration);
            }
        } else if !legacy_migration_matches(applied_migration.version, &applied_migration.checksum)
        {
            return Err(DbError::Migration);
        }
    }
    let mut result = Vec::new();
    for migration in MIGRATOR
        .iter()
        .filter(|m| m.migration_type.is_up_migration())
    {
        let a = applied.iter().find(|a| a.version == migration.version);
        result.push((migration.version, a.is_some()));
    }
    if applied.iter().any(|a| {
        !result.iter().any(|(v, _)| *v == a.version)
            && !legacy_migration_matches(a.version, &a.checksum)
    }) {
        return Err(DbError::Migration);
    }
    Ok(result)
}
async fn preflight_applied_migrations(c: &mut PgConnection) -> Result<(), DbError> {
    let exists: bool = sqlx::query_scalar("SELECT to_regclass('_sqlx_migrations') IS NOT NULL")
        .fetch_one(&mut *c)
        .await
        .map_err(|_| DbError::Migration)?;
    if !exists {
        return Ok(());
    }
    let applied: Vec<(i64, Vec<u8>)> =
        sqlx::query_as("SELECT version, checksum FROM _sqlx_migrations ORDER BY version")
            .fetch_all(&mut *c)
            .await
            .map_err(|_| DbError::Migration)?;
    for (version, checksum) in applied {
        if let Some(migration) = MIGRATOR.iter().find(|migration| {
            migration.migration_type.is_up_migration() && migration.version == version
        }) {
            if checksum.as_slice() != migration.checksum.as_ref() {
                return Err(DbError::Migration);
            }
        } else if !legacy_migration_matches(version, &checksum) {
            return Err(DbError::Migration);
        }
    }
    Ok(())
}
fn legacy_migration_matches(version: i64, checksum: &[u8]) -> bool {
    version == LEGACY_INITIAL_DATA_VERSION
        && checksum.len() == LEGACY_INITIAL_DATA_CHECKSUM.len() / 2
        && checksum.iter().enumerate().all(|(index, byte)| {
            LEGACY_INITIAL_DATA_CHECKSUM
                .as_bytes()
                .get(index * 2..index * 2 + 2)
                .is_some_and(|pair| {
                    u8::from_str_radix(std::str::from_utf8(pair).unwrap_or_default(), 16)
                        .is_ok_and(|expected| &expected == byte)
                })
        })
}
fn rollback_target(
    applied: &[(i64, bool)],
    steps: u32,
    reversible: &std::collections::HashSet<i64>,
) -> Result<i64, DbError> {
    if steps == 0 {
        return Err(DbError::Configuration);
    }
    let versions: Vec<_> = applied
        .iter()
        .filter(|(_, done)| *done)
        .map(|(v, _)| *v)
        .collect();
    if steps as usize > versions.len() {
        return Err(DbError::Migration);
    }
    for version in versions.iter().rev().take(steps as usize) {
        if !reversible.contains(version) {
            return Err(DbError::Migration);
        }
    }
    versions[versions.len() - steps as usize]
        .checked_sub(1)
        .ok_or(DbError::Migration)
}
pub async fn migrate_down(pool: &PgPool, steps: u32) -> Result<(), DbError> {
    let mut connection = pool.acquire().await?.detach();
    let result = async {
        // Keep SQLx's default lock while selecting the step target. undo uses the
        // same session (its lock is reentrant), so concurrent up cannot race it.
        connection.lock().await.map_err(|_| DbError::Migration)?;
        let applied = status_connection(&mut connection).await?;
        let reversible = MIGRATOR
            .iter()
            .filter(|m| m.migration_type.is_down_migration())
            .map(|m| m.version)
            .collect();
        let target = rollback_target(&applied, steps, &reversible)?;
        MIGRATOR
            .undo(&mut connection, target)
            .await
            .map_err(|_| DbError::Migration)
    }
    .await;
    drop(connection);
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn irreversible_and_invalid_rollback_is_rejected_before_sql() {
        let applied = vec![(1, true), (5, true), (9, true)];
        assert_eq!(
            rollback_target(&applied, 1, &[9].into_iter().collect()).unwrap(),
            8
        );
        assert_eq!(
            rollback_target(&applied, 2, &[5, 9].into_iter().collect()).unwrap(),
            4
        );
        assert_eq!(
            rollback_target(&applied, 2, &[9].into_iter().collect()),
            Err(DbError::Migration)
        );
        assert_eq!(
            rollback_target(&applied, 0, &Default::default()),
            Err(DbError::Configuration)
        );
        assert_eq!(
            rollback_target(&applied, 4, &Default::default()),
            Err(DbError::Migration)
        );
    }
    #[test]
    fn production_tls_override_and_invalid_url_redaction() {
        let opts = connection_options(
            "postgres://user:secret@localhost/db?sslmode=disable",
            PgSslMode::VerifyFull,
            None,
        )
        .unwrap();
        assert!(matches!(opts.get_ssl_mode(), PgSslMode::VerifyFull));
        let err =
            connection_options("INVALID_SECRET_SENTINEL", PgSslMode::VerifyFull, None).unwrap_err();
        assert!(!format!("{err:?} {err}").contains("SECRET_SENTINEL"));
    }
}
