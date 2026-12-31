use std::io;

use bezotcorp_site_common::{CalendarDate, invalid_input, today_yyyy_mm_dd};

mod administrative_act;
mod assignment_kind;
mod assignment_operations;
mod authorization_operations;
mod collaborator_access;
mod collaborator_operations;
mod contract_operations;
mod decision_operations;
mod hierarchy_operations;
mod justification;
mod organization_operations;
mod organizational_operations;
mod reporting_context;
mod structural_revocation;
mod suspension_operations;
mod validity_period;

pub use administrative_act::AdministrativeAct;
pub use assignment_kind::AssignmentKind;
pub use assignment_operations::AssignmentOperations;
pub use authorization_operations::AuthorizationOperations;
pub use collaborator_access::CollaboratorAccess;
pub use collaborator_operations::CollaboratorOperations;
pub use contract_operations::ContractOperations;
pub use decision_operations::DecisionOperations;
pub use hierarchy_operations::HierarchyOperations;
pub use justification::Justification;
pub use organization_operations::OrganizationOperations;
pub use organizational_operations::OrganizationalOperations;
pub use reporting_context::ReportingContext;
pub(crate) use structural_revocation::StructuralRevocation;
pub use suspension_operations::SuspensionOperations;
pub use validity_period::ValidityPeriod;

/// Rejects an effective date before the current UTC calendar day.
pub(crate) fn require_no_retroactive_date(date: &CalendarDate) -> io::Result<()> {
    if date < &CalendarDate::parse(&today_yyyy_mm_dd())? {
        return Err(invalid_input("The effective date cannot be in the past"));
    }
    Ok(())
}
