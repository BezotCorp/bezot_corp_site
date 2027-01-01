use std::io;

use bezotcorp_common_graph::NodeId;
use serde_json::Value;

use crate::collaborators::{AccessSnapshot, HumanResources, Registry, ToolRequests};
use crate::invalid_input::invalid_input;
use crate::tools::ToolCatalog;

/// Organizational requests made on one's own behalf. Membership, not a
/// position or collaborator kind, establishes access to these operations.
pub(crate) struct ProfessionalSelfService<'a> {
    registry: &'a Registry,
    organization: NodeId,
}

impl<'a> ProfessionalSelfService<'a> {
    pub(crate) fn new(registry: &'a Registry, organization: NodeId) -> Self {
        Self {
            registry,
            organization,
        }
    }

    pub(crate) fn execute(&self, key: &str, action: &Value) -> io::Result<Value> {
        let name = Self::field(action, "type")?;
        if !ToolCatalog::is_professional_self_service(name) {
            return Err(invalid_input("Unknown professional self-service operation"));
        }

        let actor = self.registry.collaborator_id(key)?;
        let directory = self.registry.individual_directory(actor)?;
        let access = AccessSnapshot::load(self.registry.graph()?, self.organization, actor)?;
        if !access.is_member() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Not a member of this organization",
            ));
        }

        match name {
            "list_tool_requests" => {
                let offset = Self::offset(action)?;
                ToolRequests::reconcile(&directory, self.organization, &access.effective())?;
                let mut context = access.context();
                context["requests"] =
                    ToolRequests::load(&directory)?.page(&directory, self.organization, offset)?;
                Ok(context)
            }
            "request_tool" => ToolRequests::submit(
                &directory,
                self.organization,
                &access.effective(),
                Self::field(action, "name")?,
                Self::field(action, "reason")?,
            ),
            _ => {
                let professional = Registry::partition(&directory, self.organization)?;
                let hr = HumanResources::open(&professional)?;
                match name {
                    "list_hr_requests" => hr.list(Self::offset(action)?),
                    "read_hr_request" => hr.read(Self::field(action, "id")?),
                    "request_hr_interview" => hr.request(
                        Self::field(action, "subject")?,
                        Self::field(action, "message")?,
                    ),
                    "cancel_hr_request" => hr.resolve(
                        Self::field(action, "id")?,
                        "cancelled",
                        Self::field(action, "reason")?,
                    ),
                    _ => Err(invalid_input("Unknown professional self-service operation")),
                }
            }
        }
    }

    fn field<'b>(action: &'b Value, name: &str) -> io::Result<&'b str> {
        action
            .get(name)
            .and_then(Value::as_str)
            .ok_or_else(|| invalid_input(format!("Missing field: {name}")))
    }

    fn offset(action: &Value) -> io::Result<usize> {
        match action.get("offset") {
            None => Ok(0),
            Some(value) => {
                let offset = value
                    .as_u64()
                    .ok_or_else(|| invalid_input("Invalid offset"))?;
                usize::try_from(offset).map_err(io::Error::other)
            }
        }
    }
}
