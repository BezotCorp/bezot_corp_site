use std::io;

use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct Identity {
    first_name: String,
    last_name: String,
    symbolic_age: u32,
    persona: String,
    biography_fr: String,
    biography_en: String,
    avatar_svg: String,
}

impl Identity {
    pub(crate) fn full_name(&self) -> String {
        format!("{} {}", self.first_name, self.last_name)
    }

    pub(crate) fn persona(&self) -> &str {
        &self.persona
    }

    pub(crate) fn validate(&self) -> io::Result<()> {
        let fields = [
            ("first_name", &self.first_name),
            ("last_name", &self.last_name),
            ("persona", &self.persona),
            ("biography_fr", &self.biography_fr),
            ("biography_en", &self.biography_en),
            ("avatar_svg", &self.avatar_svg),
        ];

        for (name, value) in fields {
            if value.trim().is_empty() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("Identity field {name} is empty"),
                ));
            }
        }

        if self.symbolic_age == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Symbolic age must be positive",
            ));
        }

        if self.avatar_svg.len() > 128 * 1024 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Avatar exceeds the permitted size",
            ));
        }

        Ok(())
    }
}
