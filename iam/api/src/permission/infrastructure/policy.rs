use crate::permission::domain::RBAC_WITH_DOMAINS_MODEL;
use crate::permission::domain::repository::SnapshotPolicy;
use casbin::{CoreApi, DefaultModel, Enforcer, MemoryAdapter, MgmtApi};
use iam_http::SnowflakeId;

fn role_subject(role_id: SnowflakeId) -> String {
    format!("role:{}", role_id.get())
}

pub(crate) async fn evaluate_snapshot(
    subject: &str,
    domain: &str,
    role_ids: &[SnowflakeId],
    policies: &[SnapshotPolicy],
    resource_code: &str,
    action: &str,
) -> casbin::Result<bool> {
    let model = DefaultModel::from_str(RBAC_WITH_DOMAINS_MODEL).await?;
    let mut enforcer = Enforcer::new(model, MemoryAdapter::default()).await?;
    for role_id in role_ids {
        enforcer
            .add_grouping_policy(vec![
                subject.to_owned(),
                role_subject(*role_id),
                domain.to_owned(),
            ])
            .await?;
    }
    for policy in policies {
        enforcer
            .add_policy(vec![
                role_subject(policy.role_id),
                policy.domain.clone(),
                policy.resource_code.clone(),
                policy.action.clone(),
            ])
            .await?;
    }
    enforcer.enforce((subject, domain, resource_code, action))
}
