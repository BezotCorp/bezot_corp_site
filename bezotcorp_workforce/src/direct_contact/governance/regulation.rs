use std::io;

use bezotcorp_common_graph::NodeId;
use bezotcorp_site_common::{CalendarDate, invalid_data, new_uuid};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::direct_contact::governance::regulation_policy::RegulationPolicy;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Regulation {
    id: String,
    organization: NodeId,
    published_by: NodeId,
    published_at: String,
    effective_from: String,
    policy: RegulationPolicy,
}

impl Regulation {
    pub(crate) fn new(
        organization: NodeId,
        published_by: NodeId,
        today: &CalendarDate,
        effective_from: &str,
        policy: RegulationPolicy,
    ) -> io::Result<Self> {
        let version = Self {
            id: new_uuid(),
            organization,
            published_by,
            published_at: today.as_str().to_owned(),
            effective_from: effective_from.to_owned(),
            policy,
        };
        version.validate()?;
        Ok(version)
    }

    pub(crate) fn validate(&self) -> io::Result<()> {
        if self.id.is_empty()
            || self.id.len() > 64
            || CalendarDate::parse(&self.effective_from)?
                <= CalendarDate::parse(&self.published_at)?
        {
            return Err(invalid_data(
                "A regulation must take effect after publication",
            ));
        }
        self.policy.validate()?;
        if serde_json::to_vec(self).map_err(invalid_data)?.len() > 16 * 1024 {
            return Err(invalid_data("Regulation exceeds size limit"));
        }
        Ok(())
    }

    pub(crate) fn id(&self) -> &str {
        &self.id
    }
    pub(crate) fn organization(&self) -> NodeId {
        self.organization
    }
    pub(crate) fn effective_from(&self) -> &str {
        &self.effective_from
    }
    pub(crate) fn has_rule(&self, code: &str) -> bool {
        self.policy.has_rule(code)
    }
    pub(crate) fn allows(&self, rule: &str, sanction: Option<&str>) -> bool {
        self.policy.allows(rule, sanction)
    }
    pub(crate) fn severity(&self, sanction: Option<&str>) -> Option<usize> {
        self.policy.severity(sanction)
    }

    pub(crate) fn summary(&self) -> Value {
        json!({"id": self.id, "organization": self.organization, "published_by": self.published_by, "published_at": self.published_at, "effective_from": self.effective_from})
    }

    pub(crate) fn value(&self) -> io::Result<Value> {
        serde_json::to_value(self).map_err(invalid_data)
    }
}
