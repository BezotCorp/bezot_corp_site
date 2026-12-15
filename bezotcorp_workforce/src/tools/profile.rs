use std::io;

use crate::tools::{ToolRegistry, combined_catalog};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Profile {
    Editorial,
    General,
}

impl Profile {
    pub(crate) fn parse(value: &str) -> io::Result<Self> {
        match value {
            "general" => Ok(Self::General),
            "editorial" => Ok(Self::Editorial),

            _ => Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("Unknown collaborator profile: {value}"),
            )),
        }
    }

    pub(crate) fn permissions(self) -> io::Result<Vec<String>> {
        let mut names = match self {
            Self::General => Vec::new(),
            Self::Editorial => vec![
                "list_drafts",
                "read_draft",
                "create_draft",
                "revise_draft",
                "schedule_draft",
                "unschedule_draft",
                "abandon_draft",
                "submit_draft",
                "search_web",
                "read_web_page",
            ],
        };

        names.extend([
            "list_notes",
            "read_note",
            "create_note",
            "update_note",
            "delete_note",
            "list_collaborators",
            "list_messages",
            "read_message",
            "send_message",
            "delegate_task",
            "list_tasks",
            "read_task",
            "update_task",
            "reply_message",
            "list_tool_requests",
            "request_tool",
        ]);

        let permissions = names
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>();

        ToolRegistry::new(
            combined_catalog()?,
            &permissions,
        )?;

        Ok(permissions)
    }
}

#[cfg(test)]
mod tests {
    use crate::tools::profile::Profile;

    #[test]
    fn rejects_unknown_profiles() {
        assert!(Profile::parse("unknown").is_err());
    }

    #[test]
    fn editorial_permissions_match_registered_tools() {
        let permissions =
            Profile::Editorial.permissions().unwrap();

        assert!(
            permissions.iter().any(|name| name == "create_draft")
        );

        assert!(
            permissions.iter().any(|name| name == "submit_draft")
        );

        assert!(
            !permissions.iter().any(|name| name == "finish_session")
        );
    }
}
