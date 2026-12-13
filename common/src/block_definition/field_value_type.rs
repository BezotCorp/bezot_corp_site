use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub(crate) enum FieldValueType {
    String,
    HttpsUrl,
    PositiveInteger,
    Boolean,
    CardList,
}
