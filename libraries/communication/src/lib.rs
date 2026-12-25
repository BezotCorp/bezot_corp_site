#![forbid(unsafe_code)]

mod error;
mod http;
mod ipc;
mod process;

pub use error::{Error, Result};
pub use http::{HttpClient, HttpResponse};
pub use reqwest::header::{ACCEPT, HeaderMap, HeaderName, HeaderValue};
pub use ipc::JsonSession;
pub use process::{ProcessCommand, ProcessOutput, locate_executable};

mod runtime;

pub use runtime::block_on;

pub use process::ManagedService;
