use bezotcorp_site_common::{Locale, PageBlock, PageBlockField, PageBlockKind, PageEditorState};

/// A new page only holds its hero, so an added block comes right after it.
const ADDED: usize = 1;

fn french_block(editor: &PageEditorState, index: usize) -> &PageBlock {
    &editor.locale(Locale::French).blocks()[index]
}

#[test]
fn changes_hero_text_fields_and_ignores_foreign_ones() {
    let mut editor = PageEditorState::default();

    editor.change_block_text(
        Locale::French,
        0,
        PageBlockField::Title,
        "Titre".to_string(),
    );
    editor.change_block_text(
        Locale::French,
        0,
        PageBlockField::Subtitle,
        "Sous-titre".to_string(),
    );
    editor.change_block_text(
        Locale::French,
        0,
        PageBlockField::Email,
        "a@b.c".to_string(),
    );

    assert_eq!(
        french_block(&editor, 0),
        &PageBlock::Hero {
            title: "Titre".to_string(),
            subtitle: "Sous-titre".to_string(),
        }
    );
}

#[test]
fn changes_post_list_number_and_flag_fields() {
    let mut editor = PageEditorState::default();
    editor.add_block(Locale::French, PageBlockKind::PostList);

    editor.change_block_number(Locale::French, ADDED, PageBlockField::Limit, " 10 ");
    editor.change_block_number(Locale::French, ADDED, PageBlockField::Page, "abc");
    editor.change_block_number(Locale::French, ADDED, PageBlockField::Title, "3");
    editor.toggle_block_flag(Locale::French, ADDED, PageBlockField::ShowAuthor);
    editor.toggle_block_flag(Locale::French, ADDED, PageBlockField::Limit);

    assert_eq!(
        french_block(&editor, ADDED),
        &PageBlock::PostList {
            limit: Some(10),
            page: None,
            show_description: false,
            show_author: true,
            show_date: false,
            hide_pagination: false,
        }
    );
}

#[test]
fn changes_the_text_of_an_added_paragraph() {
    let mut editor = PageEditorState::default();
    editor.add_block(Locale::French, PageBlockKind::Paragraph);

    editor.change_block_text(
        Locale::French,
        ADDED,
        PageBlockField::Text,
        "après".to_string(),
    );

    assert_eq!(
        french_block(&editor, ADDED),
        &PageBlock::Paragraph {
            text: "après".to_string()
        }
    );
}
