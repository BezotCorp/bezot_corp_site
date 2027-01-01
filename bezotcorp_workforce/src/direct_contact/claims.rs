use serde::Deserialize;

/// The issuing authority binds subject to the immutable graph collaborator ID.
/// There is deliberately no role or caller-supplied identity override.
#[derive(Deserialize)]
pub(crate) struct Claims {
    pub(crate) sub: String,
    pub(crate) iat: u64,
    pub(crate) nbf: u64,
    pub(crate) exp: u64,
}
