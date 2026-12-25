use std::{
    io,
    sync::{Mutex, PoisonError},
    time::Duration,
};

use bezotcorp_site_communication::HttpClient;

const USER_AGENT: &str = "bezotcorp_ollama";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15 * 60);
const MAXIMUM_RESPONSE_BYTES: usize = 8 * 1024 * 1024;

static CLIENT: Mutex<Option<HttpClient>> = Mutex::new(None);

pub(crate) fn client() -> io::Result<HttpClient> {
    let mut slot = CLIENT.lock().unwrap_or_else(PoisonError::into_inner);

    if let Some(client) = slot.as_ref() {
        return Ok(client.clone());
    }

    let client = HttpClient::direct(
        USER_AGENT,
        CONNECT_TIMEOUT,
        REQUEST_TIMEOUT,
        MAXIMUM_RESPONSE_BYTES,
    )?;

    *slot = Some(client.clone());

    Ok(client)
}
