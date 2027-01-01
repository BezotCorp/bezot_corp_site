#![forbid(unsafe_code)]
mod error;
mod http;
mod ipc;
mod process;
mod runtime;

pub use error::{Error, Result};
pub use http::{HttpClient, HttpResponse};
pub use ipc::{JsonSession, LocalSignal};
pub use process::ManagedService;
pub use process::{ProcessCommand, ProcessOutput, locate_executable};
pub use reqwest::header::{ACCEPT, HeaderMap, HeaderName, HeaderValue};
pub use runtime::block_on;
