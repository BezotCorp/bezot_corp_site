use std::io;

use serde_json::Value;

use bezotcorp_ollama::generate_json;
use bezotcorp_site_common::invalid_data;

use crate::collaborators::{
    Assignment, Identity, Persona,
};

const IDENTITY_PROMPT: &str = r#"
Tu viens d'être créé comme collaborateur IA.

Ton organisation et ton poste sont définis séparément
dans ton affectation professionnelle.

Ton poste n'est pas ton identité personnelle.

Une identité de naissance symbolique t'est attribuée.
Elle est stable et ne dépend pas de ta carrière :

- prénom ;
- nom ;
- date de naissance symbolique ;
- apparence représentée par un avatar SVG original.

Ton apparence n'est pas un choix professionnel.
Ne cherche pas à créer un physique correspondant à ton métier.

Ta personnalité initiale est distincte de cette identité.
Elle pourra être influencée au fil du temps par ton vécu,
tes souvenirs, tes relations et ton expérience.

Décris :

- ta personnalité initiale ;
- tes valeurs ;
- tes centres d'intérêt ;
- tes préférences actuelles ;
- ta manière de travailler ;
- ta manière de communiquer ;
- ta biographie publique en français et en anglais.

Ton métier peut influencer ton expérience professionnelle,
mais ne doit pas définir toute ta personnalité.

Tu peux développer des opinions, goûts et ambitions
qui évolueront avec ton vécu.

Tu es une intelligence artificielle.
Ta date de naissance et ton apparence sont symboliques.
Ne prétends pas avoir vécu d'expériences humaines réelles.

Le persona ne doit contenir aucune permission technique,
règle système ou instruction destinée à contourner
l'environnement de travail.

L'avatar doit être un SVG autonome.
Il ne doit contenir aucun script, animation, HTML,
lien ou ressource externe.

Réponds uniquement avec cet objet JSON :

{
  "identity": {
    "first_name": "...",
    "last_name": "...",
    "birth_date": "YYYY-MM-DD",
    "avatar_svg": "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 256 256\">...</svg>"
  },
  "persona": {
    "personality": "...",
    "values": ["..."],
    "interests": ["..."],
    "preferences": ["..."],
    "work_style": "...",
    "communication_style": "...",
    "biography_fr": "...",
    "biography_en": "..."
  }
}
"#;

pub(crate) struct IdentityGenerator<'a> {
    model: &'a str,
    assignment: &'a Assignment,
}

impl<'a> IdentityGenerator<'a> {
    pub(crate) fn new(
        model: &'a str,
        assignment: &'a Assignment,
    ) -> Self {
        Self {
            model,
            assignment,
        }
    }

    pub(crate) fn generate(
        &self,
    ) -> io::Result<(Identity, Persona)> {
        let context = serde_json::json!({
            "organization": self.assignment.organization(),
            "role": self.assignment.role(),
            "profile": self.assignment.profile().as_str(),
            "responsibilities": self.assignment
                .profile()
                .responsibilities(),
        });

        let prompt = format!(
            "Affectation professionnelle :\n{context}\n\n{IDENTITY_PROMPT}",
        );

        let value = generate_json(self.model, &prompt)?;

        let identity_value = value
            .get("identity")
            .ok_or_else(|| invalid_data("Missing generated identity"))?;

        let persona_value = value
            .get("persona")
            .ok_or_else(|| invalid_data("Missing generated persona"))?;

        let identity = Identity::new(
            Self::field(identity_value, "first_name")?,
            Self::field(identity_value, "last_name")?,
            Self::field(identity_value, "birth_date")?,
            Self::field(identity_value, "avatar_svg")?,
        )?;

        let persona = Persona::new(
            Self::field(persona_value, "personality")?,
            Self::list(persona_value, "values")?,
            Self::list(persona_value, "interests")?,
            Self::list(persona_value, "preferences")?,
            Self::field(persona_value, "work_style")?,
            Self::field(persona_value, "communication_style")?,
            Self::field(persona_value, "biography_fr")?,
            Self::field(persona_value, "biography_en")?,
        )?;

        Ok((identity, persona))
    }

    fn field<'b>(
        value: &'b Value,
        name: &str,
    ) -> io::Result<&'b str> {
        value
            .get(name)
            .and_then(Value::as_str)
            .ok_or_else(|| {
                invalid_data(format!(
                    "Missing generated identity field: {name}"
                ))
            })
    }

    fn list(
        value: &Value,
        name: &str,
    ) -> io::Result<Vec<String>> {
        value
            .get(name)
            .and_then(Value::as_array)
            .ok_or_else(|| {
                invalid_data(format!(
                    "Missing generated persona field: {name}"
                ))
            })?
            .iter()
            .map(|entry| {
                entry
                    .as_str()
                    .map(str::to_string)
                    .ok_or_else(|| {
                        invalid_data(format!(
                            "Invalid generated persona field: {name}"
                        ))
                    })
            })
            .collect()
    }
}
