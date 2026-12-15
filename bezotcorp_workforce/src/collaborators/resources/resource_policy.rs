use std::io;
use std::time::Duration;

#[derive(Debug)]
pub(crate) struct ResourcePolicy {
    maximum_workspace_bytes: usize,
    maximum_active_drafts: usize,
    maximum_article_bytes: usize,
    maximum_session_duration: Duration,
}

impl Default for ResourcePolicy {
    fn default() -> Self {
        Self {
            maximum_workspace_bytes: 64 * 1024 * 1024,
            maximum_active_drafts: 100,
            maximum_article_bytes: 256 * 1024,
            maximum_session_duration: Duration::from_secs(3600),
        }
    }
}

impl ResourcePolicy {
    pub(crate) fn validate_workspace(
        &self,
        bytes: usize,
        active_drafts: usize,
    ) -> io::Result<()> {
        if bytes > self.maximum_workspace_bytes {
            return Err(io::Error::other(
                "Editorial workspace storage limit reached",
            ));
        }

        if active_drafts > self.maximum_active_drafts {
            return Err(io::Error::other(
                "Active editorial draft limit reached",
            ));
        }

        Ok(())
    }

    pub(crate) fn validate_article(
        &self,
        bytes: usize,
    ) -> io::Result<()> {
        if bytes > self.maximum_article_bytes {
            return Err(io::Error::other(
                "Editorial article size limit exceeded",
            ));
        }

        Ok(())
    }

    pub(crate) fn maximum_session_duration(&self) -> Duration {
        self.maximum_session_duration
    }
}
