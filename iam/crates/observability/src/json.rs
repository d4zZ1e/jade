use serde_json::{Map, Value};
use std::fmt;
use tracing::{
    Event, Subscriber,
    field::{Field, Visit},
};
use tracing_subscriber::{
    fmt::{FmtContext, FormatEvent, FormatFields, FormattedFields, format::Writer},
    registry::LookupSpan,
};
/// Static service metadata must survive spawned connection and background tasks.
pub(crate) struct JsonEvent {
    pub environment: String,
    pub version: String,
    pub json: bool,
}
fn allowed(name: &str) -> bool {
    matches!(
        name,
        "event"
            | "message"
            | "request_id"
            | "trace_id"
            | "tenant_id"
            | "user_id"
            | "member_id"
            | "method"
            | "route"
            | "status_code"
            | "duration_ms"
            | "error_code"
            | "error_message"
            | "validation_errors"
            | "stage"
            | "error_kind"
            | "source_chain"
            | "sql_state"
            | "constraint"
            | "file"
            | "line"
    )
}
struct Fields(Map<String, Value>);
impl Visit for Fields {
    fn record_i64(&mut self, field: &Field, value: i64) {
        if allowed(field.name()) {
            self.0.insert(field.name().into(), value.into());
        }
    }
    fn record_u64(&mut self, field: &Field, value: u64) {
        if allowed(field.name()) {
            self.0.insert(field.name().into(), value.into());
        }
    }
    fn record_bool(&mut self, field: &Field, value: bool) {
        if allowed(field.name()) {
            self.0.insert(field.name().into(), value.into());
        }
    }
    fn record_str(&mut self, field: &Field, value: &str) {
        if allowed(field.name()) {
            self.0
                .insert(field.name().into(), Value::String(value.into()));
        }
    }
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        if allowed(field.name()) {
            self.0
                .insert(field.name().into(), format!("{value:?}").into());
        }
    }
}
impl<S, N> FormatEvent<S, N> for JsonEvent
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    N: for<'a> FormatFields<'a> + 'static,
{
    fn format_event(
        &self,
        ctx: &FmtContext<'_, S, N>,
        mut writer: Writer<'_>,
        event: &Event<'_>,
    ) -> fmt::Result {
        let mut fields = Fields(Map::new());
        if let Some(scope) = ctx.event_scope() {
            for span in scope.from_root() {
                let ext = span.extensions();
                if let Some(span_fields) = ext.get::<FormattedFields<N>>()
                    && let Ok(values) =
                        serde_json::from_str::<Map<String, Value>>(span_fields.as_str())
                {
                    fields
                        .0
                        .extend(values.into_iter().filter(|(key, _)| allowed(key)));
                }
            }
        }
        if event.metadata().target().starts_with("iam_")
            || event.metadata().target() == "api_server"
        {
            event.record(&mut fields);
        } else {
            // Dependencies may report raw database notices or IO values. Keep
            // trusted request spans, but never forward their arbitrary fields.
            fields.0.insert("event".into(), "dependency.event".into());
            fields.0.insert("message".into(), "dependency event".into());
        }
        fields
            .0
            .entry("event")
            .or_insert_with(|| "application.log".into());
        fields
            .0
            .entry("message")
            .or_insert_with(|| "event recorded".into());
        fields.0.insert(
            "timestamp".into(),
            chrono::Utc::now()
                .to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
                .into(),
        );
        fields
            .0
            .insert("level".into(), event.metadata().level().to_string().into());
        fields.0.insert("service".into(), "iam-api".into());
        fields
            .0
            .insert("environment".into(), self.environment.clone().into());
        fields
            .0
            .insert("version".into(), self.version.clone().into());
        if !self.json {
            write!(
                writer,
                "{} {} ",
                fields.0["timestamp"].as_str().unwrap_or(""),
                event.metadata().level()
            )?;
        }
        writer.write_str(&serde_json::to_string(&fields.0).map_err(|_| fmt::Error)?)?;
        writer.write_char('\n')
    }
}
