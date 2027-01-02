use crate::audit::domain::{AuditEvent, AuditWriteError, AuditWriter, redacted};
use iam_database::{DbError, PgConnection};
pub(super) async fn append(
    connection: &mut PgConnection,
    event: &AuditEvent,
) -> Result<(), DbError> {
    if !event.valid() {
        return Err(DbError::Configuration);
    }
    let id = event.id.get();
    let request_id = event.request_id.as_uuid();
    let tenant = event.tenant_id.map(|id| id.get());
    let actor = event.actor_id.map(|id| id.get());
    let resource = event.resource_id.map(|id| id.get());
    let before = redacted(event.before_data.as_ref());
    let after = redacted(event.after_data.as_ref());
    let result = event.result.as_str();
    let actor_type = event.actor_type.as_str();
    let failure = event.failure_reason.map(|r| r.as_str());
    sqlx::query!("INSERT INTO audit_events (id,request_id,tenant_id,actor_type,actor_id,action,resource_type,resource_id,before_data,after_data,result,failure_reason,created_at) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)",
        id,request_id,tenant,actor_type,actor,&event.action,&event.resource_type,resource,before,after,result,failure,event.created_at)
        .execute(connection).await.map_err(|error| DbError::from(crate::error::sql_error("audit.append", error)))?;
    Ok(())
}

pub(crate) struct Repository<'a> {
    pub connection: &'a mut PgConnection,
}
impl AuditWriter for Repository<'_> {
    async fn append(&mut self, event: &AuditEvent) -> Result<(), AuditWriteError> {
        if !event.valid() {
            return Err(AuditWriteError::Invalid);
        }
        append(self.connection, event)
            .await
            .map_err(|_| AuditWriteError::Persistence)
    }
}
