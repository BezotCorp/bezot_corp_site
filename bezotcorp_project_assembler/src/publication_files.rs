use std::{
    env,
    io,
    path::PathBuf,
};

use bezotcorp_site_common::invalid_input;
use bezotcorp_site_filesystem::{
    Json,
    open_file_location,
};

use crate::publication_state::PublicationState;

pub(crate) struct PublicationFiles {
    previous: PathBuf,
    candidate: PathBuf,
}

impl PublicationFiles {
    pub(crate) fn from_environment() -> io::Result<Option<Self>> {
        let previous = env::var_os("BEZOTCORP_PUBLICATION_PREVIOUS");
        let candidate = env::var_os("BEZOTCORP_PUBLICATION_CANDIDATE");

        match (previous, candidate) {
            (None, None) => Ok(None),
            (Some(previous), Some(candidate)) => {
                let previous = PathBuf::from(previous);
                let candidate = PathBuf::from(candidate);

                if previous == candidate || bezotcorp_site_filesystem::PathOperations::exists(&candidate) {
                    return Err(invalid_input(
                        "Publication candidate must be a new file",
                    ));
                }

                Ok(Some(Self {
                    previous,
                    candidate,
                }))
            }
            _ => Err(invalid_input(
                "Both publication state paths must be configured",
            )),
        }
    }

    pub(crate) fn read(&self) -> io::Result<PublicationState> {
        let (directory, path) = open_file_location(&self.previous)?;
        Ok(Json::read(&directory, &path)?)
    }

    pub(crate) fn write(
        &self,
        state: &PublicationState,
    ) -> io::Result<()> {
        let (directory, path) = open_file_location(&self.candidate)?;
        Json::write(&directory, &path, state)?;
        Ok(())
    }
}
