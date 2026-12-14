use bezotcorp_site_common::CardItem;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CardItemField {
    Title,
    Text,
    Tool,
    Href,
}

impl CardItemField {
    pub(crate) fn field_mut(item: &mut CardItem, field: CardItemField) -> &mut String {
        match field {
            CardItemField::Title => &mut item.title,
            CardItemField::Text => &mut item.text,
            CardItemField::Tool => &mut item.tool,
            CardItemField::Href => &mut item.href,
        }
    }
}
