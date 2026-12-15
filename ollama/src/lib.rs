#![forbid(unsafe_code)]

mod client;
mod generation;
mod models;

pub use generation::generate_json;
pub use models::{OllamaModel, list_models};
