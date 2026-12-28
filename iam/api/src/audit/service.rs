use super::{
    domain::{AuditEvent, AuditResult, AuditWriteError, AuditWriter},
    repository,
};
use iam_database::{DbError, PgConnection, PgPool};
#[derive(Clone)]
pub struct AuditService {
    pool: PgPool,
}
impl AuditService {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
    /// Caller supplies the SAME transaction connection as the critical operation.
    pub async fn record_success(
        &self,
        connection: &mut PgConnection,
        event: &AuditEvent,
    ) -> Result<(), DbError> {
        if event.result != AuditResult::Success {
            return Err(DbError::Configuration);
        }
        repository::Repository { connection }
            .append(event)
            .await
            .map_err(map_write_error)
    }
    /// Invoke only after the failed business transaction has rolled back.
    pub async fn record_failure(&self, event: &AuditEvent) -> Result<(), DbError> {
        if event.result != AuditResult::Failure {
            return Err(DbError::Configuration);
        }
        let result = async {
            let mut tx = self.pool.begin().await.map_err(DbError::from)?;
            repository::Repository {
                connection: &mut tx,
            }
            .append(event)
            .await
            .map_err(map_write_error)?;
            tx.commit().await.map_err(DbError::from)
        }
        .await;
        if result.is_err() {
            tracing::error!(event="audit.persistence_failed",request_id=%event.request_id,"failed audit event could not be persisted");
        }
        result
    }
}

fn map_write_error(error: AuditWriteError) -> DbError {
    match error {
        AuditWriteError::Invalid => DbError::Configuration,
        AuditWriteError::Persistence => DbError::Internal,
    }
}
