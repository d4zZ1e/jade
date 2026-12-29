use iam_http::ErrorDetail;

pub(crate) fn sql_error(stage: &'static str, error: sqlx::Error) -> sqlx::Error {
    let conflict = match (&error, stage) {
        (sqlx::Error::Database(database), "user.repository.write") => {
            database.code().as_deref() == Some("23505")
                && matches!(
                    database.constraint(),
                    Some("users_username_key" | "users_email_key")
                )
        }
        (sqlx::Error::Database(database), "tenant.repository.write") => {
            database.code().as_deref() == Some("23505")
                && database.constraint() == Some("tenants_code_key")
        }
        (sqlx::Error::Database(database), "member.repository.write") => {
            database.code().as_deref() == Some("23505")
                && database.constraint() == Some("tenant_members_tenant_user_key")
        }
        (sqlx::Error::Database(database), "role.repository.write") => {
            database.code().as_deref() == Some("23505")
                && database.constraint() == Some("roles_domain_code_key")
        }
        (sqlx::Error::Database(database), "resource.repository.write") => {
            database.code().as_deref() == Some("23505")
                && matches!(
                    database.constraint(),
                    Some(
                        "resources_code_key"
                            | "permissions_code_key"
                            | "permissions_resource_action_key"
                    )
                )
        }
        _ => false,
    };
    database_detail(stage, &error).record(if conflict {
        tracing::Level::WARN
    } else {
        tracing::Level::ERROR
    });
    error
}

fn database_detail(stage: &'static str, error: &sqlx::Error) -> ErrorDetail {
    let (kind, state, constraint) = match error {
        sqlx::Error::Database(database) => (
            "database",
            database.code().map(|value| value.into_owned()),
            database.constraint().map(str::to_owned),
        ),
        sqlx::Error::PoolTimedOut => ("pool_timeout", None, None),
        sqlx::Error::PoolClosed => ("pool_closed", None, None),
        sqlx::Error::Io(_) => ("io", None, None),
        sqlx::Error::Tls(_) => ("tls", None, None),
        _ => ("database_internal", None, None),
    };
    ErrorDetail::new(stage, kind)
        .with_source("sqlx")
        .with_database(state, constraint)
}

pub(crate) fn internal(stage: &'static str) {
    ErrorDetail::new(stage, "internal")
        .with_source(stage)
        .record(tracing::Level::ERROR);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connection_error_does_not_format_sensitive_source() {
        let error = sqlx::Error::Io(std::io::Error::other("SECRET_CONNECTION_SENTINEL"));
        let detail = database_detail("user.acquire", &error);
        let text = format!("{detail:?}");
        assert!(text.contains("user.acquire"));
        assert!(text.contains("io"));
        assert!(!text.contains("SECRET_CONNECTION_SENTINEL"));
    }

    #[sqlx::test]
    async fn database_details_keep_sqlstate_and_constraint_without_server_message(
        pool: iam_database::PgPool,
    ) {
        let error = sqlx::query("DO $$ BEGIN RAISE EXCEPTION USING ERRCODE = '23505', CONSTRAINT = 'users_username_key', MESSAGE = 'SECRET_DATABASE_SENTINEL'; END $$").execute(&pool).await.unwrap_err();
        let detail = database_detail("user.repository.write", &error);
        let text = format!("{detail:?}");
        assert!(text.contains("23505"));
        assert!(text.contains("users_username_key"));
        assert!(!text.contains("SECRET_DATABASE_SENTINEL"));
        sql_error("user.repository.write", error);
    }
}
