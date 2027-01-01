mod case_action;
mod case_event;
mod case_index;
mod case_receipt;
mod case_report;
mod case_state;
mod disciplinary_case;
mod governance_data;
mod governance_operation;
mod regulation;
mod regulation_policy;
mod regulation_rule;
mod sanction;

use std::{
    collections::BTreeMap,
    hash::{DefaultHasher, Hash, Hasher},
    io,
};

use bezotcorp_common_graph::{AuthorizationOperations, ContractOperations, NodeId};
use bezotcorp_site_common::{CalendarDate, Timestamp, invalid_data, today_yyyy_mm_dd};
use serde_json::{Value, json};

use crate::administration::Administration;
use crate::collaborators::Registry;
use crate::direct_contact::governance::{
    case_event::CaseEvent, case_index::CaseIndex, disciplinary_case::DisciplinaryCase,
    regulation::Regulation,
};
use crate::direct_contact::list_selection::ListSelection;

pub(crate) use governance_data::GovernanceData;
pub(crate) use governance_operation::GovernanceOperation;
const PAGE_SIZE: usize = 10;

/// Authenticated governance. It records internal rules, allegations and
/// deliberation, but cannot apply a sanction, alter a contract or revoke rights.
pub(crate) struct Governance;

impl Governance {
    pub(crate) fn execute(
        data: &mut GovernanceData,
        registry: &Registry,
        direction: NodeId,
        actor: NodeId,
        operation: GovernanceOperation,
    ) -> io::Result<Value> {
        let today = CalendarDate::parse(&today_yyyy_mm_dd())?;
        match operation {
            GovernanceOperation::PublishRegulation {
                organization,
                effective_from,
                policy,
            } => {
                Self::require_direction(registry, direction, actor, organization)?;
                let version =
                    Regulation::new(organization, actor, &today, &effective_from, policy)?;
                data.add_regulation(version)
            }
            GovernanceOperation::ListRegulations {
                organization,
                offset,
            } => {
                if !Self::member_at(registry, organization, actor, &today)? {
                    return Err(Self::denied());
                }
                let (count, regulations) =
                    data.list_regulations(organization, offset, PAGE_SIZE)?;
                Ok(json!({
                    "count": count, "offset": offset,
                    "regulations": regulations,
                }))
            }
            GovernanceOperation::ReadRegulation { id } => {
                let version = data.regulation(&id)?.ok_or_else(Self::denied)?;
                let case_access = data
                    .cases()
                    .values()
                    .any(|case| case.subject() == actor && case.regulation_id() == id);
                if !case_access
                    && !Self::member_at(registry, version.organization(), actor, &today)?
                {
                    return Err(Self::denied());
                }
                version.value()
            }
            GovernanceOperation::OpenCase(report) => {
                let organization = report.organization();
                let subject = report.subject();
                Self::require_direction(registry, direction, actor, organization)?;
                if subject == actor {
                    return Err(Self::denied());
                }
                let occurred = CalendarDate::parse(report.occurred_on())?;
                if occurred > today || !Self::member_at(registry, organization, subject, &occurred)?
                {
                    return Err(invalid_data(
                        "Invalid occurrence or organizational relationship",
                    ));
                }
                let version = data
                    .applicable(organization, &occurred)?
                    .ok_or_else(|| invalid_data("No regulation applied on the occurrence date"))?;
                let case = DisciplinaryCase::new(&report, actor, &today, &version)?;
                data.add_case(case)
            }
            GovernanceOperation::ListCases { offset } => {
                Self::list_cases(registry, data, direction, actor, offset, ListSelection::All)
            }
            GovernanceOperation::ListUpdates { offset } => Self::list_cases(
                registry,
                data,
                direction,
                actor,
                offset,
                ListSelection::Unread,
            ),
            GovernanceOperation::ListActiveCases { offset } => Self::list_cases(
                registry,
                data,
                direction,
                actor,
                offset,
                ListSelection::Active,
            ),
            GovernanceOperation::ListArchivedCases { offset } => Self::list_cases(
                registry,
                data,
                direction,
                actor,
                offset,
                ListSelection::Archived,
            ),
            GovernanceOperation::AcknowledgeCase { id, revision } => {
                let case = data.case(&id)?.ok_or_else(Self::denied)?;
                if !Self::can_read(registry, &case, direction, actor)? {
                    return Err(Self::denied());
                }
                data.acknowledge(case, actor, revision)
            }
            GovernanceOperation::ReadCase { id } => {
                let case = data.case(&id)?.ok_or_else(Self::denied)?;
                if !Self::can_read(registry, &case, direction, actor)? {
                    return Err(Self::denied());
                }
                case.value(actor)
            }
            GovernanceOperation::CaseAction {
                id,
                expected_revision,
                action,
            } => {
                let case = data.case(&id)?.ok_or_else(Self::denied)?;
                let organization = case.organization();
                let event = action.into_event(actor, today.as_str());
                match &event {
                    CaseEvent::Response { .. }
                    | CaseEvent::SubjectReview { .. }
                    | CaseEvent::Appeal { .. } => {
                        if case.subject() != actor {
                            return Err(Self::denied());
                        }
                    }
                    CaseEvent::IndependentReview { .. } | CaseEvent::AppealReview { .. } => {
                        if case.reviewer() != Some(actor) {
                            return Err(Self::denied());
                        }
                        Self::require_admin(registry, organization, actor)?;
                    }
                    CaseEvent::AssignReviewer { reviewer, .. }
                    | CaseEvent::ReplaceReviewer { reviewer, .. }
                    | CaseEvent::AssignAppealReviewer { reviewer, .. }
                    | CaseEvent::ReplaceAppealReviewer { reviewer, .. } => {
                        Self::require_direction(registry, direction, actor, organization)?;
                        if case.opened_by() != actor
                            || *reviewer == actor
                            || *reviewer == case.subject()
                        {
                            return Err(Self::denied());
                        }
                        Self::require_admin(registry, organization, *reviewer)?;
                    }
                    _ => {
                        Self::require_direction(registry, direction, actor, organization)?;
                        if case.opened_by() != actor {
                            return Err(Self::denied());
                        }
                    }
                }
                data.append(case, actor, expected_revision, event)
            }
        }
    }

    /// A bounded change signal over unread cases visible to the authenticated actor.
    /// No case identifier, allegation, subject or content leaves this operation.
    pub(crate) fn notification_stamp(
        data: &GovernanceData,
        registry: &Registry,
        direction: NodeId,
        actor: NodeId,
    ) -> io::Result<Option<u64>> {
        let mut permissions = BTreeMap::new();
        let mut digest = DefaultHasher::new();
        let mut count = 0usize;
        for (id, case) in data.cases().iter().filter(|(_, case)| case.unread(actor)) {
            if Self::can_list(registry, case, direction, actor, &mut permissions)? {
                (id, case.revision()).hash(&mut digest);
                count += 1;
            }
        }
        Ok((count != 0).then(|| digest.finish()))
    }

    fn list_cases(
        registry: &Registry,
        data: &GovernanceData,
        direction: NodeId,
        actor: NodeId,
        offset: usize,
        selection: ListSelection,
    ) -> io::Result<Value> {
        let mut permissions = BTreeMap::new();
        let mut count = 0;
        let mut entries = Vec::new();
        for case in data.cases().values().rev() {
            if !selection.includes(case.unread(actor), case.archived()) {
                continue;
            }
            if Self::can_list(registry, case, direction, actor, &mut permissions)? {
                if count >= offset && entries.len() < PAGE_SIZE {
                    entries.push(case.summary(actor));
                }
                count += 1;
            }
        }
        Ok(json!({ "count": count, "offset": offset, "cases": entries }))
    }

    fn can_list(
        registry: &Registry,
        case: &CaseIndex,
        direction: NodeId,
        actor: NodeId,
        permissions: &mut BTreeMap<NodeId, bool>,
    ) -> io::Result<bool> {
        if case.subject() == actor {
            return Ok(true);
        }
        if (actor == direction && case.opened_by() == actor) || case.reviewer() == Some(actor) {
            let organization = case.organization();
            if let Some(allowed) = permissions.get(&organization) {
                return Ok(*allowed);
            }
            let allowed = Self::is_admin(registry, organization, actor)?;
            permissions.insert(organization, allowed);
            return Ok(allowed);
        }
        Ok(false)
    }

    fn can_read(
        registry: &Registry,
        case: &DisciplinaryCase,
        direction: NodeId,
        actor: NodeId,
    ) -> io::Result<bool> {
        if case.subject() == actor {
            return Ok(true);
        }
        if (actor == direction && case.opened_by() == actor) || case.reviewer() == Some(actor) {
            return Self::is_admin(registry, case.organization(), actor);
        }
        Ok(false)
    }

    fn member_at(
        registry: &Registry,
        organization: NodeId,
        actor: NodeId,
        date: &CalendarDate,
    ) -> io::Result<bool> {
        registry.graph()?.read(async |transaction| {
            let access = AuthorizationOperations::new(transaction)
                .resolve(Some(organization), Some(actor), date, Timestamp::now())
                .await?;
            if !access.is_empty() {
                return Ok(true);
            }

            for contract in ContractOperations::new(transaction)
                .list(Some(actor))
                .await?
            {
                if contract.organization_id() == organization
                    && contract.is_effective_at(date.as_str())?
                {
                    return Ok(true);
                }
            }
            Ok(false)
        })
    }

    fn is_admin(registry: &Registry, organization: NodeId, actor: NodeId) -> io::Result<bool> {
        registry.graph()?.read(async |transaction| {
            let permissions = AuthorizationOperations::new(transaction)
                .effective_permissions(
                    organization,
                    actor,
                    &Administration::today()?,
                    Timestamp::now(),
                )
                .await?;
            Ok(permissions
                .iter()
                .any(|permission| permission == Administration::PERMISSION))
        })
    }

    fn require_admin(registry: &Registry, organization: NodeId, actor: NodeId) -> io::Result<()> {
        if Self::is_admin(registry, organization, actor)? {
            Ok(())
        } else {
            Err(Self::denied())
        }
    }

    fn require_direction(
        registry: &Registry,
        direction: NodeId,
        actor: NodeId,
        organization: NodeId,
    ) -> io::Result<()> {
        if actor != direction {
            return Err(Self::denied());
        }
        Self::require_admin(registry, organization, actor)
    }

    fn denied() -> io::Error {
        io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Governance operation denied",
        )
    }
}
