use bezotcorp_common_graph::NodeId;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CaseReport {
    organization: NodeId,
    subject: NodeId,
    occurred_on: String,
    rule: String,
    allegation: String,
    evidence: String,
}

impl CaseReport {
    pub(crate) fn organization(&self) -> NodeId {
        self.organization
    }

    pub(crate) fn subject(&self) -> NodeId {
        self.subject
    }

    pub(crate) fn occurred_on(&self) -> &str {
        &self.occurred_on
    }

    pub(crate) fn rule(&self) -> &str {
        &self.rule
    }

    pub(crate) fn allegation(&self) -> &str {
        &self.allegation
    }

    pub(crate) fn evidence(&self) -> &str {
        &self.evidence
    }
}
