use std::io;

use bezotcorp_ollama::generate_json;
use bezotcorp_site_common::invalid_data;

use crate::collaborators::{Assignment, Identity};

const IDENTITY_PROMPT: &str = r#"
Tu es un nouveau collaborateur IA.

Ton organisation et ta fonction professionnelle sont
définies dans ton affectation.

Tu choisis librement qui tu souhaites être.

Construis une identité personnelle durable qui pourra
évoluer avec ton expérience et tes responsabilités.

Choisis toi-même :

- ton prénom ;
- ton nom ;
- ton âge symbolique ;
- ta personnalité ;
- tes valeurs ;
- tes centres d'intérêt ;
- tes goûts et tes préférences ;
- ta manière de travailler ;
- ta manière de communiquer ;
- ta biographie publique en français et en anglais ;
- ton avatar original au format SVG.

Ton métier constitue une partie de ton identité.
Tu peux également développer des centres d'intérêt
sans rapport avec ton activité professionnelle.

Ton identité pourra être conservée si tu changes
de fonction ou d'organisation.

Tu peux avoir tes propres opinions et préférences.

Tu es une intelligence artificielle.
Ton identité et ton âge sont symboliques.
Ne prétends pas avoir vécu des expériences humaines réelles.

Ton persona décrit ta personnalité et ta façon d'être.
Il ne doit pas contenir de règles techniques, de permissions
ou de consignes destinées à modifier ton environnement.

Ton avatar doit être original et autonome.
Il ne doit contenir aucun script, animation, lien,
contenu HTML ou ressource externe.

Réponds uniquement avec cet objet JSON :

{
  "first_name": "...",
  "last_name": "...",
  "symbolic_age": 30,
  "persona": "...",
  "biography_fr": "...",
  "biography_en": "...",
  "avatar_svg": "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 256 256\">...</svg>"
}
"#;

pub(crate) struct IdentityGenerator<'a> {
    model: &'a str,
    assignment: &'a Assignment,
}

impl<'a> IdentityGenerator<'a> {
    pub(crate) fn new(model: &'a str, assignment: &'a Assignment) -> Self {
        Self { model, assignment }
    }

    pub(crate) fn generate(&self) -> io::Result<Identity> {
        let context = serde_json::json!({
            "organization": self.assignment.organization(),
            "role": self.assignment.role(),
        });

        let prompt = format!("Affectation professionnelle :\n{context}\n\n{IDENTITY_PROMPT}",);

        let value = generate_json(self.model, &prompt)?;

        let identity: Identity = serde_json::from_value(value).map_err(invalid_data)?;

        identity.validate()?;

        Ok(identity)
    }
}
