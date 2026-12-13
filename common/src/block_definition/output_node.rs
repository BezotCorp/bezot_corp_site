use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub(crate) enum OutputNode {
    Element {
        tag: String,
        children: Vec<OutputNode>,
    },
    Field {
        name: String,
    },
    Conditional {
        field: String,
        output: Box<OutputNode>,
    },
    Text {
        value: String,
    },
}
