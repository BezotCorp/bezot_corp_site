use bezotcorp_common_graph::NodeId;
use serde::Deserialize;

use crate::direct_contact::governance::case_report::CaseReport;

use crate::direct_contact::governance::{
    case_action::CaseAction, regulation_policy::RegulationPolicy,
};

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum GovernanceOperation {
    PublishRegulation {
        organization: NodeId,
        effective_from: String,
        policy: RegulationPolicy,
    },
    ListRegulations {
        organization: NodeId,
        offset: usize,
    },
    ReadRegulation {
        id: String,
    },
    OpenCase(CaseReport),
    ListCases {
        offset: usize,
    },
    ListActiveCases {
        offset: usize,
    },
    ListArchivedCases {
        offset: usize,
    },
    ReadCase {
        id: String,
    },
    ListUpdates {
        offset: usize,
    },
    AcknowledgeCase {
        id: String,
        revision: usize,
    },
    CaseAction {
        id: String,
        expected_revision: usize,
        action: CaseAction,
    },
}
