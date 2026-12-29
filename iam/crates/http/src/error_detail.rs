#[derive(Clone, Debug)]
pub struct ErrorDetail {
    stage: &'static str,
    error_kind: &'static str,
    source_chain: Vec<&'static str>,
    sql_state: Option<String>,
    constraint: Option<String>,
}

impl ErrorDetail {
    pub fn new(stage: &'static str, error_kind: &'static str) -> Self {
        Self {
            stage,
            error_kind,
            source_chain: vec![],
            sql_state: None,
            constraint: None,
        }
    }

    pub fn with_source(mut self, source: &'static str) -> Self {
        self.source_chain.push(source);
        self
    }

    pub fn with_database(mut self, sql_state: Option<String>, constraint: Option<String>) -> Self {
        self.sql_state = sql_state.filter(|value| {
            value.len() == 5
                && value
                    .bytes()
                    .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
        });
        self.constraint = constraint.filter(|value| {
            !value.is_empty()
                && value.len() <= 63
                && value
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        });
        self
    }

    pub fn record(&self, level: tracing::Level) {
        let source_chain = serde_json::to_string(&self.source_chain).unwrap_or_default();
        let sql_state = self.sql_state.as_deref();
        let constraint = self.constraint.as_deref();
        if level == tracing::Level::ERROR {
            tracing::error!(event="http.error.detail", stage=self.stage, error_kind=self.error_kind, %source_chain, sql_state, constraint, "operation failed");
        } else {
            tracing::warn!(event="http.error.detail", stage=self.stage, error_kind=self.error_kind, %source_chain, sql_state, constraint, "operation rejected");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn database_metadata_rejects_unstructured_text() {
        let detail = ErrorDetail::new("user.insert", "database")
            .with_source("sqlx.database")
            .with_database(Some("23505".into()), Some("users_username_key".into()));
        assert_eq!(detail.sql_state.as_deref(), Some("23505"));
        assert_eq!(detail.constraint.as_deref(), Some("users_username_key"));
        assert_eq!(detail.source_chain, vec!["sqlx.database"]);
        let invalid = detail.with_database(
            Some("SECRET SQL ERROR".into()),
            Some("password=SECRET".into()),
        );
        assert!(invalid.sql_state.is_none());
        assert!(invalid.constraint.is_none());
    }
}
