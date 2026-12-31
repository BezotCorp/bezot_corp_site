mod edge_base;
mod edge_id;
mod legal;
mod organizational;

pub(crate) use edge_base::EdgeBase;
pub use edge_id::EdgeId;
pub use legal::{
    Contract, ContractEvent, ContractStatus,
};
pub use organizational::{
    OrganizationService, PositionResponsibility, ServicePosition,
};
pub use organizational::ResponsibilityPermission;
