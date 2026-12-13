use std::{
    ffi::{OsStr, OsString},
    path::PathBuf,
};

use tokio::process::Command;

#[derive(Debug, Clone)]
pub struct ProcessCommand {
    program: OsString,
    arguments: Vec<OsString>,
    working_directory: Option<PathBuf>,
    environment: Vec<(OsString, OsString)>,
}

impl ProcessCommand {
    pub fn new(program: impl Into<OsString>) -> Self {
        Self {
            program: program.into(),
            arguments: Vec::new(),
            working_directory: None,
            environment: Vec::new(),
        }
    }

    pub fn arg(mut self, argument: impl Into<OsString>) -> Self {
        self.arguments.push(argument.into());
        self
    }

    pub fn args<I, S>(mut self, arguments: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<OsString>,
    {
        self.arguments.extend(arguments.into_iter().map(Into::into));
        self
    }

    pub fn current_dir(mut self, directory: impl Into<PathBuf>) -> Self {
        self.working_directory = Some(directory.into());
        self
    }

    pub fn env(
        mut self,
        name: impl AsRef<OsStr>,
        value: impl AsRef<OsStr>,
    ) -> Self {
        self.environment.push((
            name.as_ref().to_owned(),
            value.as_ref().to_owned(),
        ));
        self
    }

    pub(crate) fn build(&self) -> Command {
        let mut command = Command::new(&self.program);

        command
            .args(&self.arguments)
            .envs(self.environment.iter().map(|(key, value)| (key, value)))
            .kill_on_drop(true);

        if let Some(directory) = &self.working_directory {
            command.current_dir(directory);
        }

        command
    }
}
