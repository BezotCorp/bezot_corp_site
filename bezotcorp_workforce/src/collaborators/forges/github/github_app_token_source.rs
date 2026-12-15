use std::{sync::{Mutex, PoisonError}, env, io, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};

use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use serde_json::{Value, json};

use crate::collaborators::forges::{
    ForgeHttp, GitHubAppClaims, GitHubAppCredentials,
};

const TOKEN_LIFETIME: Duration = Duration::from_secs(50 * 60);

pub(crate) struct GitHubAppTokenSource {
    credentials: GitHubAppCredentials,
    http: ForgeHttp,
    cache: Mutex<Option<(String, Instant)>>,
}

impl GitHubAppTokenSource {
    pub(crate) fn new(credentials: GitHubAppCredentials, http: ForgeHttp) -> Self {
        Self {
            credentials,
            http,
            cache: Mutex::new(None),
        }
    }

    pub(crate) fn installation_account(&self) -> io::Result<String> {
        let endpoint = self.http.api_url(&format!(
            "app/installations/{}",
            self.credentials.installation_id(),
        ))?;

        let response = self.http.get_json(&endpoint, &self.jwt_authorization()?)?;

        response["account"]["login"]
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| {
                io::Error::other("GitHub App installation has no account login")
            })
    }

    pub(crate) fn token(&self) -> io::Result<String> {
        {
            let cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);

            if let Some((token, valid_until)) = cache.as_ref()
                && Instant::now() < *valid_until
            {
                return Ok(token.clone());
            }
        }

        let endpoint = self.http.api_url(&format!(
            "app/installations/{}/access_tokens",
            self.credentials.installation_id(),
        ))?;

        let response: Value = self.http.post_json(
            &endpoint,
            &self.jwt_authorization()?,
            &json!({}),
        )?;

        let token = response["token"]
            .as_str()
            .filter(|value| !value.trim().is_empty())
            .ok_or_else(|| {
                io::Error::other(
                    "GitHub App installation token response is missing token",
                )
            })?
            .to_string();

        let mut cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);

        *cache = Some((token.clone(), Instant::now() + TOKEN_LIFETIME));

        Ok(token)
    }

    fn jwt_authorization(&self) -> io::Result<String> {
        Ok(format!("Bearer {}", self.jwt()?))
    }

    fn jwt(&self) -> io::Result<String> {
        let app_id_environment = self.credentials.app_id_environment();
        let private_key_environment = self.credentials.private_key_environment();

        let app_id = env::var(app_id_environment).map_err(|_| {
            io::Error::other(format!(
                "Missing GitHub App id in {app_id_environment}",
            ))
        })?;

        let private_key = env::var(private_key_environment)
            .map_err(|_| {
                io::Error::other(format!(
                    "Missing GitHub App private key in {private_key_environment}",
                ))
            })?
            .replace("\\n", "\n");

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(io::Error::other)?
            .as_secs();

        encode(
            &Header::new(Algorithm::RS256),
            &GitHubAppClaims::new(
                now.saturating_sub(60),
                now.saturating_add(9 * 60),
                app_id.trim(),
            ),
            &EncodingKey::from_rsa_pem(private_key.as_bytes())
                .map_err(io::Error::other)?,
        )
        .map_err(io::Error::other)
    }
}
