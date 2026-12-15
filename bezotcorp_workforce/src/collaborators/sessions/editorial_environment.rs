use std::io;
use std::path::Path;

use serde_json::Value;

use crate::collaborators::decisions::Action;
use crate::collaborators::identity::Identity;
use crate::collaborators::recover_submission::recover_submission;
use crate::collaborators::repositories::ContributionTarget;
use crate::collaborators::sessions::environment::Environment;
use crate::collaborators::sessions::execute_action::execute_action;
use crate::collaborators::workspaces::Workspace;

pub(crate) struct EditorialEnvironment<'a> {
    workspace: Workspace,
    identity: &'a Identity,
    model: &'a str,
    state_directory: &'a Path,
    target: &'a ContributionTarget,
}

impl<'a> EditorialEnvironment<'a> {
    pub(crate) fn open(
        identity: &'a Identity,
        model: &'a str,
        state_directory: &'a Path,
        target: &'a ContributionTarget,
    ) -> io::Result<Self> {
        let mut workspace = Workspace::load(state_directory)?;

        recover_submission(state_directory, &mut workspace)?;

        Ok(Self {
            workspace,
            identity,
            model,
            state_directory,
            target,
        })
    }

    fn reload(&mut self) -> io::Result<()> {
        self.workspace = Workspace::load(self.state_directory)?;

        recover_submission(
            self.state_directory,
            &mut self.workspace,
        )
    }
}

impl Environment for EditorialEnvironment<'_> {
    fn context(&self) -> io::Result<Value> {
        self.workspace.inventory()
    }

    fn execute(
        &mut self,
        action: Value,
    ) -> io::Result<Value> {
        let action: Action = serde_json::from_value(action)
            .map_err(io::Error::other)?;

        let result = execute_action(
            action,
            &mut self.workspace,
            self.identity,
            self.model,
            self.state_directory,
            self.target,
        );

        match result {
            Ok(value) => {
                if let Err(error) =
                    self.workspace.save(self.state_directory)
                {
                    self.reload()?;
                    return Err(error);
                }

                Ok(value)
            }

            Err(error) => {
                self.reload()?;
                Err(error)
            }
        }
    }
}
