use std::{collections::BTreeSet, io};

use bezotcorp_common_graph::NodeId;
use bezotcorp_site_common::{CalendarDate, invalid_data, new_uuid};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::direct_contact::governance::case_report::CaseReport;

use crate::direct_contact::governance::{
    case_event::CaseEvent, case_receipt::CaseReceipt, case_state::CaseState,
    regulation::Regulation, regulation_policy::RegulationPolicy,
};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DisciplinaryCase {
    id: String,
    organization: NodeId,
    subject: NodeId,
    opened_by: NodeId,
    opened_at: String,
    occurred_on: String,
    regulation_id: String,
    rule: String,
    allegation: String,
    evidence: String,
    events: Vec<CaseEvent>,
    receipts: Vec<CaseReceipt>,
}

impl DisciplinaryCase {
    pub(crate) fn new(
        report: &CaseReport,
        opened_by: NodeId,
        today: &CalendarDate,
        version: &Regulation,
    ) -> io::Result<Self> {
        let case = Self {
            id: new_uuid(),
            organization: report.organization(),
            subject: report.subject(),
            opened_by,
            opened_at: today.as_str().to_owned(),
            occurred_on: report.occurred_on().to_owned(),
            regulation_id: version.id().to_owned(),
            rule: report.rule().to_owned(),
            allegation: report.allegation().to_owned(),
            evidence: report.evidence().to_owned(),
            events: Vec::new(),
            receipts: Vec::new(),
        };
        case.validate(version)?;
        Ok(case)
    }

    pub(crate) fn validate(&self, version: &Regulation) -> io::Result<()> {
        let occurred = CalendarDate::parse(&self.occurred_on)?;
        let opened = CalendarDate::parse(&self.opened_at)?;
        if self.id.is_empty()
            || self.id.len() > 64
            || self.subject == self.opened_by
            || self.organization != version.organization()
            || self.regulation_id != version.id()
            || occurred > opened
            || occurred < CalendarDate::parse(version.effective_from())?
            || !version.has_rule(&self.rule)
            || !RegulationPolicy::valid_text(&self.allegation, 2048)
            || !RegulationPolicy::valid_text(&self.evidence, 4096)
            || self.events.len() > 24
        {
            return Err(invalid_data("Invalid disciplinary case"));
        }
        let mut state = CaseState::AwaitingResponse;
        let mut last_date = opened;
        let mut proposed_severity = 0;
        let mut reviewer = None;
        let mut assigned_reviewers = BTreeSet::new();
        let mut replacements = 0;
        let mut appeal_replacements = 0;
        for event in &self.events {
            let date = CalendarDate::parse(event.date())?;
            if date < last_date {
                return Err(invalid_data("Case events cannot be backdated"));
            }
            last_date = date;
            state = match event {
                CaseEvent::Response { actor, text, .. }
                    if state == CaseState::AwaitingResponse
                        && *actor == self.subject
                        && Self::valid_statement(text) =>
                {
                    CaseState::Responded
                }
                CaseEvent::Proposal {
                    actor,
                    sanction,
                    reason,
                    ..
                } if state == CaseState::Responded
                    && *actor == self.opened_by
                    && Self::valid_statement(reason)
                    && version.allows(&self.rule, sanction.as_deref()) =>
                {
                    proposed_severity = version
                        .severity(sanction.as_deref())
                        .ok_or_else(Self::invalid_transition)?;
                    CaseState::Proposed
                }
                CaseEvent::SubjectReview {
                    actor,
                    contest,
                    text,
                    ..
                } if state == CaseState::Proposed
                    && *actor == self.subject
                    && Self::valid_statement(text) =>
                {
                    if *contest {
                        CaseState::Contested
                    } else {
                        CaseState::Acknowledged
                    }
                }
                CaseEvent::AssignReviewer {
                    actor,
                    reviewer: assigned,
                    ..
                } if state == CaseState::Contested
                    && *actor == self.opened_by
                    && *assigned != self.subject
                    && *assigned != self.opened_by =>
                {
                    assigned_reviewers.insert(*assigned);
                    reviewer = Some(*assigned);
                    CaseState::ReviewerAssigned
                }
                CaseEvent::ReplaceReviewer {
                    actor,
                    reviewer: assigned,
                    reason,
                    ..
                } if state == CaseState::ReviewerAssigned
                    && *actor == self.opened_by
                    && *assigned != self.subject
                    && *assigned != self.opened_by
                    && !assigned_reviewers.contains(assigned)
                    && replacements < 4
                    && Self::valid_statement(reason) =>
                {
                    replacements += 1;
                    assigned_reviewers.insert(*assigned);
                    reviewer = Some(*assigned);
                    CaseState::ReviewerAssigned
                }
                CaseEvent::IndependentReview {
                    actor,
                    sanction,
                    reason,
                    ..
                } if state == CaseState::ReviewerAssigned
                    && reviewer == Some(*actor)
                    && Self::valid_statement(reason)
                    && version.allows(&self.rule, sanction.as_deref())
                    && version
                        .severity(sanction.as_deref())
                        .is_some_and(|severity| severity <= proposed_severity) =>
                {
                    proposed_severity = version
                        .severity(sanction.as_deref())
                        .ok_or_else(Self::invalid_transition)?;
                    CaseState::Reviewed
                }
                CaseEvent::Finalized { actor, reason, .. }
                    if matches!(state, CaseState::Acknowledged | CaseState::Reviewed)
                        && *actor == self.opened_by
                        && Self::valid_statement(reason) =>
                {
                    CaseState::Finalized
                }
                CaseEvent::Appeal { actor, text, .. }
                    if state == CaseState::Finalized
                        && *actor == self.subject
                        && Self::valid_statement(text) =>
                {
                    reviewer = None;
                    CaseState::Appealed
                }
                CaseEvent::AssignAppealReviewer {
                    actor,
                    reviewer: assigned,
                    reason,
                    ..
                } if state == CaseState::Appealed
                    && *actor == self.opened_by
                    && *assigned != self.subject
                    && *assigned != self.opened_by
                    && !assigned_reviewers.contains(assigned)
                    && Self::valid_statement(reason) =>
                {
                    assigned_reviewers.insert(*assigned);
                    reviewer = Some(*assigned);
                    CaseState::AppealReviewerAssigned
                }
                CaseEvent::ReplaceAppealReviewer {
                    actor,
                    reviewer: assigned,
                    reason,
                    ..
                } if state == CaseState::AppealReviewerAssigned
                    && *actor == self.opened_by
                    && *assigned != self.subject
                    && *assigned != self.opened_by
                    && !assigned_reviewers.contains(assigned)
                    && appeal_replacements < 4
                    && Self::valid_statement(reason) =>
                {
                    appeal_replacements += 1;
                    assigned_reviewers.insert(*assigned);
                    reviewer = Some(*assigned);
                    CaseState::AppealReviewerAssigned
                }
                CaseEvent::AppealReview {
                    actor,
                    sanction,
                    reason,
                    ..
                } if state == CaseState::AppealReviewerAssigned
                    && reviewer == Some(*actor)
                    && Self::valid_statement(reason)
                    && version.allows(&self.rule, sanction.as_deref())
                    && version
                        .severity(sanction.as_deref())
                        .is_some_and(|severity| severity <= proposed_severity) =>
                {
                    CaseState::AppealResolved
                }
                CaseEvent::Dismissed { actor, reason, .. }
                    if !matches!(
                        state,
                        CaseState::Finalized | CaseState::Dismissed | CaseState::AppealResolved
                    ) && *actor == self.opened_by
                        && Self::valid_statement(reason) =>
                {
                    CaseState::Dismissed
                }
                _ => return Err(Self::invalid_transition()),
            };
        }
        let mut receipt_actors = BTreeSet::new();
        for receipt in &self.receipts {
            if receipt.revision == 0
                || receipt.revision > self.revision()
                || !receipt_actors.insert(receipt.actor)
                || (receipt.actor != self.subject
                    && receipt.actor != self.opened_by
                    && !assigned_reviewers.contains(&receipt.actor))
            {
                return Err(invalid_data("Invalid case acknowledgement"));
            }
        }
        if serde_json::to_vec(self).map_err(invalid_data)?.len() > 96 * 1024 {
            return Err(invalid_data("Case exceeds size limit"));
        }
        Ok(())
    }

    fn valid_statement(text: &str) -> bool {
        RegulationPolicy::valid_text(text, 2048)
    }

    fn invalid_transition() -> io::Error {
        invalid_data("Invalid case transition, actor or proposed outcome")
    }

    pub(crate) fn id(&self) -> &str {
        &self.id
    }
    pub(crate) fn organization(&self) -> NodeId {
        self.organization
    }
    pub(crate) fn subject(&self) -> NodeId {
        self.subject
    }
    pub(crate) fn opened_by(&self) -> NodeId {
        self.opened_by
    }
    pub(crate) fn regulation_id(&self) -> &str {
        &self.regulation_id
    }
    pub(crate) fn occurred_on(&self) -> &str {
        &self.occurred_on
    }

    pub(crate) fn reviewer(&self) -> Option<NodeId> {
        self.events
            .iter()
            .rev()
            .find_map(|event| match event {
                CaseEvent::AssignReviewer { reviewer, .. }
                | CaseEvent::ReplaceReviewer { reviewer, .. }
                | CaseEvent::AssignAppealReviewer { reviewer, .. }
                | CaseEvent::ReplaceAppealReviewer { reviewer, .. } => Some(Some(*reviewer)),
                CaseEvent::Appeal { .. } => Some(None),
                _ => None,
            })
            .flatten()
    }

    pub(crate) fn revision(&self) -> usize {
        self.events.len() + 1
    }

    pub(crate) fn unread(&self, actor: NodeId) -> bool {
        self.receipts
            .iter()
            .find(|receipt| receipt.actor == actor)
            .is_none_or(|receipt| receipt.revision < self.revision())
    }

    pub(crate) fn acknowledge(&mut self, actor: NodeId, revision: usize) -> io::Result<()> {
        if revision == 0 || revision > self.revision() {
            return Err(invalid_data("Unknown case revision"));
        }
        if let Some(receipt) = self
            .receipts
            .iter_mut()
            .find(|receipt| receipt.actor == actor)
        {
            receipt.revision = receipt.revision.max(revision);
        } else {
            self.receipts.push(CaseReceipt { actor, revision });
        }
        Ok(())
    }

    pub(crate) fn append(&mut self, event: CaseEvent) {
        self.events.push(event);
    }

    fn state(&self) -> CaseState {
        match self.events.last() {
            None => CaseState::AwaitingResponse,
            Some(CaseEvent::Response { .. }) => CaseState::Responded,
            Some(CaseEvent::Proposal { .. }) => CaseState::Proposed,
            Some(CaseEvent::SubjectReview { contest: true, .. }) => CaseState::Contested,
            Some(CaseEvent::SubjectReview { contest: false, .. }) => CaseState::Acknowledged,
            Some(CaseEvent::AssignReviewer { .. } | CaseEvent::ReplaceReviewer { .. }) => {
                CaseState::ReviewerAssigned
            }
            Some(CaseEvent::IndependentReview { .. }) => CaseState::Reviewed,
            Some(CaseEvent::Finalized { .. }) => CaseState::Finalized,
            Some(CaseEvent::Dismissed { .. }) => CaseState::Dismissed,
            Some(CaseEvent::Appeal { .. }) => CaseState::Appealed,
            Some(
                CaseEvent::AssignAppealReviewer { .. } | CaseEvent::ReplaceAppealReviewer { .. },
            ) => CaseState::AppealReviewerAssigned,
            Some(CaseEvent::AppealReview { .. }) => CaseState::AppealResolved,
        }
    }

    pub(crate) fn action_expected(&self, actor: NodeId) -> bool {
        match self.state() {
            CaseState::AwaitingResponse | CaseState::Proposed => actor == self.subject,
            CaseState::Responded
            | CaseState::Acknowledged
            | CaseState::Contested
            | CaseState::Reviewed
            | CaseState::Appealed => actor == self.opened_by,
            CaseState::ReviewerAssigned | CaseState::AppealReviewerAssigned => {
                self.reviewer() == Some(actor)
            }
            CaseState::Finalized | CaseState::Dismissed | CaseState::AppealResolved => false,
        }
    }

    fn reviewed_proposal(&self) -> Option<&str> {
        if self.state() == CaseState::Dismissed {
            return None;
        }
        self.events
            .iter()
            .rev()
            .find_map(|event| match event {
                CaseEvent::AppealReview { sanction, .. }
                | CaseEvent::IndependentReview { sanction, .. }
                | CaseEvent::Proposal { sanction, .. } => Some(sanction.as_deref()),
                _ => None,
            })
            .flatten()
    }

    pub(crate) fn summary(&self, actor: NodeId) -> Value {
        json!({
            "id": self.id, "organization": self.organization, "subject": self.subject,
            "opened_by": self.opened_by, "opened_at": self.opened_at, "occurred_on": self.occurred_on,
            "regulation_id": self.regulation_id, "rule": self.rule, "state": self.state().as_str(),
            "recorded_proposal": self.reviewed_proposal(),
            "revision": self.revision(), "unread": self.unread(actor),
            "action_expected": self.action_expected(actor),
            "appeal_available": actor == self.subject && self.state() == CaseState::Finalized,
        })
    }

    pub(crate) fn value(&self, actor: NodeId) -> io::Result<Value> {
        let mut value = serde_json::to_value(self).map_err(invalid_data)?;
        value
            .as_object_mut()
            .ok_or_else(|| invalid_data("Invalid case document"))?
            .remove("receipts");
        value["revision"] = json!(self.revision());
        value["unread"] = json!(self.unread(actor));
        value["action_expected"] = json!(self.action_expected(actor));
        value["appeal_available"] =
            json!(actor == self.subject && self.state() == CaseState::Finalized);
        value["state"] = json!(self.state().as_str());
        value["recorded_proposal"] = json!(self.reviewed_proposal());
        Ok(value)
    }
}
