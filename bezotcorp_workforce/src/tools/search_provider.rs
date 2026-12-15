use std::env;
use std::io;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SearchProvider {
    Searxng,
    Brave,
}

impl SearchProvider {
    pub(crate) fn configured() -> io::Result<Self> {
        match env::var("BEZOTCORP_SEARCH_PROVIDER")
            .unwrap_or_else(|_| "searxng".to_string())
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "searxng" => Ok(Self::Searxng),
            "brave" => Ok(Self::Brave),
            value => Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("Unsupported search provider: {value}"),
            )),
        }
    }
}
