use std::{collections::BTreeMap, error::Error};

use bezotcorp_common_graph::{
    AdministrativeAct, NodeId, OrganizationalOperations, Transaction,
};
use bezotcorp_site_common::invalid_data;
use serde_json::Value;

use crate::tools::ToolCatalog;

const SERVICE: (&str, &str) = ("Rédaction", "editorial");
const EDITOR_IN_CHIEF: &str = "Rédactrice en chef";
const CONTRIBUTOR: &str = "Collaborateur";

const PERSONAL_ORGANIZATION: &str = "Organiser son activité professionnelle";
const COMMUNICATION: &str =
    "Communiquer avec les autres collaborateurs et gérer les tâches reçues et déléguées";
const EDITORIAL_MANAGEMENT: &str = "Piloter l'activité éditoriale : créer, réviser, planifier et soumettre les contenus, et coordonner ce travail avec les autres collaborateurs";
const RESEARCH: &str = "Utiliser les ressources autorisées nécessaires à son travail";

/// Starting structure an organization can be given: what Workforce knows how
/// to do, expressed as responsibilities and positions of the graph.
///
/// It is only a starting point. Once created, the graph is the reference:
/// installing it again creates what is missing and never restores what an
/// administrator changed.
pub(crate) struct OrganizationCatalog<'a> {
    structure: OrganizationalOperations<'a>,
    act: &'a AdministrativeAct,
}

impl<'a> OrganizationCatalog<'a> {
    pub(crate) fn new(transaction: &'a Transaction, act: &'a AdministrativeAct) -> Self {
        Self {
            structure: OrganizationalOperations::new(transaction),
            act,
        }
    }

    /// Returns the position of the editor in chief.
    pub(crate) async fn install(&self) -> Result<NodeId, Box<dyn Error>> {
        for name in ToolCatalog::combined().permission_names() {
            self.permission(&name).await?;
        }

        let (service_name, service_kind) = SERVICE;
        let services = self.structure.services(self.act.organization()).await?;

        let service = match Self::named(&services, service_name)? {
            Some(service) => service,
            None => {
                self.structure
                    .create_service(self.act, service_name, service_kind)
                    .await?
            }
        };

        let mut known = self.known_responsibilities().await?;

        self.position(service, CONTRIBUTOR, &[PERSONAL_ORGANIZATION, COMMUNICATION], &mut known)
            .await?;

        self.position(
            service,
            EDITOR_IN_CHIEF,
            &[
                PERSONAL_ORGANIZATION,
                COMMUNICATION,
                EDITORIAL_MANAGEMENT,
                RESEARCH,
            ],
            &mut known,
        )
        .await
    }

    pub(crate) async fn permission(&self, name: &str) -> Result<NodeId, Box<dyn Error>> {
        match self.structure.permission(name).await? {
            Some(permission) => Ok(permission),
            None => self.structure.create_permission(self.act, name).await,
        }
    }

    async fn position(
        &self,
        service: NodeId,
        name: &str,
        responsibilities: &[&str],
        known: &mut BTreeMap<String, NodeId>,
    ) -> Result<NodeId, Box<dyn Error>> {
        if let Some(position) = Self::named(&self.structure.positions(service).await?, name)? {
            return Ok(position);
        }

        let position = self
            .structure
            .create_position(self.act, service, name)
            .await?;

        for name in responsibilities {
            let responsibility = match known.get(*name) {
                Some(responsibility) => *responsibility,
                None => {
                    let created = self.responsibility(name).await?;
                    known.insert((*name).to_string(), created);
                    created
                }
            };

            self.structure
                .attach_responsibility(self.act, position, responsibility)
                .await?;
        }

        Ok(position)
    }

    async fn responsibility(&self, name: &str) -> Result<NodeId, Box<dyn Error>> {
        let tools = match name {
            PERSONAL_ORGANIZATION => ToolCatalog::personal(),
            COMMUNICATION => ToolCatalog::communication(),
            EDITORIAL_MANAGEMENT => ToolCatalog::editorial(),
            RESEARCH => ToolCatalog::web(),
            _ => return Err(invalid_data("Unknown catalog responsibility").into()),
        };

        let responsibility = self.structure.create_responsibility(self.act, name).await?;

        for tool in tools.permission_names() {
            let permission = self.permission(&tool).await?;

            self.structure
                .attach_permission(self.act, responsibility, permission)
                .await?;
        }

        Ok(responsibility)
    }

    async fn known_responsibilities(&self) -> Result<BTreeMap<String, NodeId>, Box<dyn Error>> {
        let mut known = BTreeMap::new();

        for service in self.structure.services(self.act.organization()).await? {
            for position in self.structure.positions(Self::id(&service)?).await? {
                for responsibility in self
                    .structure
                    .responsibilities(Self::id(&position)?)
                    .await?
                {
                    if let Some(name) = responsibility["name"].as_str() {
                        known.insert(name.to_string(), Self::id(&responsibility)?);
                    }
                }
            }
        }

        Ok(known)
    }

    fn named(values: &[Value], name: &str) -> std::io::Result<Option<NodeId>> {
        values
            .iter()
            .find(|value| value["name"] == name)
            .map(Self::id)
            .transpose()
    }

    fn id(value: &Value) -> std::io::Result<NodeId> {
        NodeId::parse(value["id"].as_str().unwrap_or_default())
    }
}
