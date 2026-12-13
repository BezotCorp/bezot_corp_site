/// The two locales the studio edits side by side (`PageEditorState::fr`/`en`,
/// `PostEditorState::fr`/`en`). They must be declared in the site's
/// `website-metadata.json`; the assembler rejects any content in a locale the
/// site does not declare.
pub const FRENCH_LOCALE: &str = "fr-fr";
pub const ENGLISH_LOCALE: &str = "en-us";
