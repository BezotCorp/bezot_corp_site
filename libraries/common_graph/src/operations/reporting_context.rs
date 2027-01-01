use serde::Serialize;
use serde_json::Value;

/// Organizational reporting relationships between actual position holders.
/// They carry no technical permission and may coexist for distinct posts.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ReportingContext {
    pub(crate) reports_to: Vec<Value>,
    pub(crate) direct_reports: Vec<Value>,
}
