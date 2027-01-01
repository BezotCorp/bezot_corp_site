use serde::Deserialize;

/// The only documents that may be read through the paginated endpoint.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Document {
    DirectContact { id: String },
    Case { id: String },
    Regulation { id: String },
}
