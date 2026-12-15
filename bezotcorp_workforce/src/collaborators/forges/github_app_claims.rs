use serde::Serialize;

#[derive(Serialize)]
pub(crate) struct GitHubAppClaims<'a> {
    iat: u64,
    exp: u64,
    iss: &'a str,
}

impl<'a> GitHubAppClaims<'a> {
    pub(crate) fn new(iat: u64, exp: u64, iss: &'a str) -> Self {
        Self { iat, exp, iss }
    }
}
