//! PostgreSQL infrastructure; no IAM business rules live in this crate.
pub use sqlx::postgres::PgConnectOptions;
use sqlx::{
    ConnectOptions,
    migrate::{Migrate, Migrator},
};
pub use sqlx::{
    PgConnection, PgPool,
    postgres::{PgPoolOptions, PgSslMode},
};
use std::{path::Path, str::FromStr};

pub static MIGRATOR: Migrator = sqlx::migrate!("../../migrations");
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
    let mut result = Vec::new();
    for migration in MIGRATOR
        .iter()
        .filter(|m| m.migration_type.is_up_migration())
    {
        let a = applied.iter().find(|a| a.version == migration.version);
        if a.is_some_and(|a| a.checksum != migration.checksum) {
            return Err(DbError::Migration);
        }
        result.push((migration.version, a.is_some()));
    }
    if applied
        .iter()
        .any(|a| !result.iter().any(|(v, _)| *v == a.version))
    {
        return Err(DbError::Migration);
    }
    Ok(result)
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
