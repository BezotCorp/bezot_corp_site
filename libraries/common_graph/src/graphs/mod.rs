mod edges;
mod nodes;

pub use edges::{
    Contract, ContractEvent, ContractStatus, EdgeId, OrganizationService, PositionResponsibility,
    ServicePosition,
};
pub use nodes::{
    Collaborator, CollaboratorKind, NodeId, Organization, Position, Responsibility, Service,
};

pub const SCHEMA: &str = include_str!("schema.tql");
pub use edges::ResponsibilityPermission;
pub use nodes::Permission;
