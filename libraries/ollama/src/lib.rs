#![forbid(unsafe_code)]

mod client;
mod generation;
mod inference_gate;
mod models;

pub use generation::generate_json;
pub use models::{OllamaModel, list_models};
