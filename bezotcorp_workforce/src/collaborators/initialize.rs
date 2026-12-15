use std::fs;
use std::io;
use std::path::Path;

use bezotcorp_site_common::{
    invalid_data, today_yyyy_mm_dd,
};

use crate::collaborators::assignment::Assignment;
use crate::collaborators::experience::Experience;
use crate::collaborators::experience_store::record_experience;
use crate::collaborators::identity_generator::generate_identity;
use crate::collaborators::identity_store::{
    load_identity, save_identity,
};
use crate::collaborators::session_lock::SessionLock;
use crate::tools::Profile;

pub(crate) fn initialize(
    directory: &Path,
    model: &str,
) -> io::Result<()> {
    hire(
        directory,
        model,
        "BezotCorp",
        "Rédactrice en chef",
        Profile::Editorial,
    )
}

pub(crate) fn hire(
    directory: &Path,
    model: &str,
    organization: &str,
    role: &str,
    profile: Profile,
) -> io::Result<()> {
    if model.trim().is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Missing inference model",
        ));
    }

    let assignment = Assignment::new(
        organization.to_string(),
        role.to_string(),
        profile.permissions()?,
    )?;

    fs::create_dir_all(directory)?;

    let _state_lock = SessionLock::acquire(directory)?;

    assignment.initialize(directory)?;

    let identity = match load_identity(directory)? {
        Some(identity) => identity,

        None => {
            let identity = generate_identity(
                model,
                &assignment,
            )?;

            save_identity(directory, &identity)?;

            identity
        }
    };

    record_experience(
        directory,
        Experience::Initialized {
            date: today_yyyy_mm_dd(),
            model: model.to_string(),
        },
    )?;

    println!(
        "{}",
        serde_json::to_string_pretty(&identity)
            .map_err(invalid_data)?,
    );

    Ok(())
}
