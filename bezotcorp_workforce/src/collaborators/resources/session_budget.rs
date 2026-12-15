use std::time::{Duration, Instant};

use crate::collaborators::resources::ResourcePolicy;

#[derive(Debug)]
pub(crate) struct SessionBudget {
    started_at: Instant,
    maximum_duration: Duration,
}

impl SessionBudget {
    pub(crate) fn new(policy: &ResourcePolicy) -> Self {
        Self {
            started_at: Instant::now(),
            maximum_duration: policy.maximum_session_duration(),
        }
    }

    pub(crate) fn remaining(&self) -> Duration {
        self.maximum_duration
            .saturating_sub(self.started_at.elapsed())
    }

    pub(crate) fn is_exhausted(&self) -> bool {
        self.remaining().is_zero()
    }
}
