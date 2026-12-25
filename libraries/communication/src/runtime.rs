use std::{future::Future, sync::OnceLock};

use tokio::runtime::{Builder, Runtime};

use crate::{Error, Result};

static RUNTIME: OnceLock<Runtime> = OnceLock::new();

/// Executes asynchronous communication from a synchronous caller.
///
/// A single runtime is reused throughout the application.
pub fn block_on<T>(
    operation: impl Future<Output = Result<T>>,
) -> Result<T> {
    if tokio::runtime::Handle::try_current().is_ok() {
        return Err(Error::InvalidConfiguration(
            "blocking communication requires a synchronous caller",
        ));
    }

    let runtime = match RUNTIME.get() {
        Some(runtime) => runtime,
        None => {
            let candidate = Builder::new_multi_thread()
                .worker_threads(1)
                .enable_all()
                .build()?;

            let _ = RUNTIME.set(candidate);

            RUNTIME.get().ok_or(
                Error::InvalidConfiguration(
                    "communication runtime initialization failed",
                ),
            )?
        }
    };

    runtime.block_on(operation)
}
