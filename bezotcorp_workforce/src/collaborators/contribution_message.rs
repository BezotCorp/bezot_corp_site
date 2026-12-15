use std::io;

use serde::Deserialize;

use bezotcorp_ollama::generate_json;
use bezotcorp_site_common::{PostEditorState, invalid_data};

#[derive(Debug, Deserialize)]
pub(crate) struct ContributionMessage {
    commit_title: String,
    commit_body: String,
    pull_request_body: String,
}

impl ContributionMessage {
    pub(crate) fn generate(
        model: &str,
        persona: &str,
        conventions: &str,
        template: &str,
        article: &PostEditorState,
    ) -> io::Result<Self> {
        let article =
            serde_json::to_string(article).map_err(invalid_data)?;

        let prompt = format!(
            r#"Tu es un collaborateur éditorial de BezotCorp.

Ton persona :
{persona}

Conventions de contribution :
{conventions}

Template de pull request :
{template}

Ton article :
{article}

Prépare ta contribution GitHub en anglais.

Respecte les conventions de l'équipe.
Remplis le template de pull request sans supprimer ses sections.
Le titre du commit doit commencer par feat:, fix: ou chore:.
Explique ta motivation et ton intention éditoriale.
N'invente aucune source ni validation.
Les validations techniques n'ont pas encore été exécutées.

Réponds uniquement avec cet objet JSON :

{{
  "commit_title": "...",
  "commit_body": "...",
  "pull_request_body": "..."
}}"#
        );

        let value = generate_json(model, &prompt)?;
        let message: Self =
            serde_json::from_value(value).map_err(invalid_data)?;

        if message.commit_title.trim().is_empty()
            || message.commit_body.trim().is_empty()
            || message.pull_request_body.trim().is_empty()
        {
            return Err(io::Error::other(
                "Incomplete contribution message",
            ));
        }

        Ok(message)
    }

    pub(crate) fn into_parts(self) -> (String, String, String) {
        (
            self.commit_title,
            self.commit_body,
            self.pull_request_body,
        )
    }
}
