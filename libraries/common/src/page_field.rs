#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageField {
    UpdatedAt,
    Slug,
    Title,
    Description,
    Robots,
    OgTitle,
    OgDescription,
    OgImage,
}
