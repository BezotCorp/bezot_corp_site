use std::{
    io,
    time::{SystemTime, UNIX_EPOCH},
};

use bezotcorp_common_graph::{CollaboratorOperations, NodeId};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode};

use crate::collaborators::Registry;
use crate::direct_contact::claims::Claims;

const MAXIMUM_TOKEN_BYTES: usize = 8192;
const MAXIMUM_TOKEN_LIFETIME: u64 = 300;

/// Only a configured external issuer may establish an identity. Workforce
/// does not issue its own credentials or accept an asserted collaborator key.
pub(crate) struct Authentication {
    key: DecodingKey,
    validation: Validation,
}

impl Authentication {
    pub(crate) fn new(public_key: &[u8], issuer: &str, audience: &str) -> io::Result<Self> {
        if issuer.trim().is_empty() || audience.trim().is_empty() {
            return Err(io::Error::other(
                "Missing direct contact issuer or audience",
            ));
        }

        let key = DecodingKey::from_ed_pem(public_key)
            .map_err(|_| io::Error::other("Invalid direct contact verification key"))?;
        let mut validation = Validation::new(Algorithm::EdDSA);
        validation.set_issuer(&[issuer]);
        validation.set_audience(&[audience]);
        validation.set_required_spec_claims(&["exp", "nbf", "iss", "aud", "sub"]);
        validation.validate_nbf = true;
        validation.leeway = 0;

        Ok(Self { key, validation })
    }

    pub(crate) fn authenticate(&self, registry: &Registry, token: &str) -> io::Result<NodeId> {
        if token.is_empty() || token.len() > MAXIMUM_TOKEN_BYTES {
            return Err(Self::denied());
        }

        let claims = decode::<Claims>(token, &self.key, &self.validation)
            .map_err(|_| Self::denied())?
            .claims;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(io::Error::other)?
            .as_secs();

        if claims.iat > now
            || claims.nbf < claims.iat
            || claims.nbf > now
            || claims.exp <= now
            || claims.exp.saturating_sub(claims.iat) > MAXIMUM_TOKEN_LIFETIME
        {
            return Err(Self::denied());
        }

        let actor = NodeId::parse(&claims.sub).map_err(|_| Self::denied())?;
        let known = registry.graph()?.read(async |transaction| {
            Ok(CollaboratorOperations::new(transaction)
                .read_id(actor)
                .await?
                .is_some())
        })?;

        let verified_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(io::Error::other)?
            .as_secs();
        if !known || claims.exp <= verified_at {
            return Err(Self::denied());
        }

        Ok(actor)
    }

    fn denied() -> io::Error {
        io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Direct contact authentication failed",
        )
    }
}
