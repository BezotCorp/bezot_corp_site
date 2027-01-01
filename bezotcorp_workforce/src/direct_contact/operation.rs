use bezotcorp_common_graph::NodeId;
use serde::Deserialize;

use crate::direct_contact::{
    document::Document, governance::GovernanceOperation, individual_operation::IndividualOperation,
    professional_operation::ProfessionalOperation,
};

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Operation {
    Governance {
        operation: GovernanceOperation,
    },
    Professional {
        organization: NodeId,
        operation: ProfessionalOperation,
    },
    Individual {
        operation: IndividualOperation,
    },
    NotificationStamp,
    OfferNotificationDelivery,
    CompleteNotificationDelivery {
        ticket: String,
        success: bool,
    },
    ReadDocumentPage {
        document: Document,
        offset: usize,
        stamp: Option<String>,
    },
    List {
        offset: usize,
    },
    ListUpdates {
        offset: usize,
    },
    ListActive {
        offset: usize,
    },
    ListArchived {
        offset: usize,
    },
    Acknowledge {
        id: String,
        status: String,
    },
    Read {
        id: String,
    },
    Submit {
        subject: String,
        message: String,
    },
    Cancel {
        id: String,
        reason: String,
    },
    Respond {
        id: String,
        accepted: bool,
        response: String,
    },
}
