use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, Deserialize)]
pub(crate) enum FieldValueType {
    String,
    HttpsUrl,
    PositiveInteger,
    Boolean,
    CardList,
}

impl FieldValueType {
    pub(crate) fn accepts(&self, value: &Value) -> bool {
        match self {
            Self::String => Self::is_filled(value),
            Self::HttpsUrl => {
                Self::is_filled(value)
                    && value
                        .as_str()
                        .is_some_and(|url| url.starts_with("https://"))
            }
            Self::PositiveInteger => value.as_u64().is_some_and(|number| number > 0),
            Self::Boolean => value.is_boolean(),
            Self::CardList => value
                .as_array()
                .is_some_and(|items| !items.is_empty() && items.iter().all(Self::is_card)),
        }
    }

    fn is_filled(value: &Value) -> bool {
        value.as_str().is_some_and(|text| !text.trim().is_empty())
    }

    fn is_card(value: &Value) -> bool {
        value.as_object().is_some_and(|card| {
            ["title", "text"]
                .iter()
                .all(|field| card.get(*field).is_some_and(Self::is_filled))
                && card
                    .keys()
                    .all(|field| matches!(field.as_str(), "title" | "text" | "tool" | "href"))
                && ["tool", "href"]
                    .iter()
                    .all(|field| card.get(*field).is_none_or(Self::is_filled))
        })
    }
}
