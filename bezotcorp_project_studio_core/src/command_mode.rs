#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CommandMode {
    Dev,
    Production,
}

impl CommandMode {
    pub(crate) fn parse(value: Option<&str>) -> Result<Self, String> {
        match value {
            Some("dev") => Ok(Self::Dev),
            Some("production") => Ok(Self::Production),
            Some(value) => Err(format!(
                "unknown command \"{value}\"; expected dev or production"
            )),
            None => Err("missing command; expected dev or production".to_string()),
        }
    }

    pub(crate) fn assembler_command(self) -> &'static str {
        match self {
            Self::Dev => "dev",
            Self::Production => "production",
        }
    }
}
