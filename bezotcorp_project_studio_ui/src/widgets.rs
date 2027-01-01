use iced::{
    Color, Element, Fill, Length,
    widget::{button, column, container, row, text, text_input},
};

use crate::message::Message;
use crate::styles::{bar_fill_style, bar_track_style, card_style, chip_style, panel_style};

pub(crate) fn card<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content)
        .padding(18)
        .width(Fill)
        .style(card_style)
        .into()
}

pub(crate) fn panel<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content)
        .padding(14)
        .width(Fill)
        .style(panel_style)
        .into()
}

pub(crate) fn section_title(label: &str) -> Element<'static, Message> {
    text(label.to_string()).size(20).into()
}

pub(crate) fn status_chip(label: String) -> Element<'static, Message> {
    container(text(label).size(12))
        .padding([6, 10])
        .style(chip_style)
        .into()
}

pub(crate) fn checklist_line(label: &str, valid: bool) -> String {
    let marker = if valid { "✓" } else { "!" };
    format!("{marker} {label}")
}

pub(crate) fn labeled_input<'a>(
    label: impl Into<String>,
    value: impl Into<String>,
    on_input: impl Fn(String) -> Message + 'a,
) -> Element<'a, Message> {
    let label = label.into();
    let value = value.into();

    column![
        text(label.clone()).size(12),
        text_input(&label, &value).on_input(on_input).padding(12),
    ]
    .spacing(5)
    .width(Fill)
    .into()
}

/// A delete button that only appears once the content actually exists on
/// disk (nothing to delete for a brand-new, unsaved draft) and asks for a
/// second click ("Confirmer la suppression") before firing — deleting
/// content should never be a single accidental click away.
pub(crate) fn delete_button(
    exists: bool,
    confirm_delete: bool,
    message: Message,
) -> Element<'static, Message> {
    if !exists {
        return column![].into();
    }

    let label = if confirm_delete {
        "Confirmer la suppression"
    } else {
        "Supprimer"
    };

    button(label).on_press(message).into()
}

/// A "published" save pushes and merges a real Pull Request (see
/// `bezotcorp_project_studio_core::git_publisher`), so the label makes that
/// explicit rather than reading like an ordinary, instant local save.
/// `existing_label`/`new_label` carry the entry-specific wording ("l'article
/// existant" vs "la page existante", etc.).
pub(crate) fn save_button_label(
    saving: bool,
    will_publish: bool,
    updating_existing: bool,
    existing_label: &str,
    new_label: &str,
) -> String {
    if saving {
        return if will_publish {
            "Publication en cours (peut prendre une minute)…".to_string()
        } else {
            "Enregistrement…".to_string()
        };
    }

    let base = if updating_existing {
        existing_label
    } else {
        new_label
    };

    if will_publish {
        format!("{base} et publier sur le site")
    } else {
        base.to_string()
    }
}

const STAT_BAR_TRACK_WIDTH: f32 = 220.0;
const STAT_BAR_HEIGHT: f32 = 10.0;

pub(crate) fn stat_bar<'a>(
    label: String,
    value: usize,
    max_value: usize,
    accent: Color,
) -> Element<'a, Message> {
    let max_value = max_value.max(1);
    let ratio = (value as f32 / max_value as f32).clamp(0.0, 1.0);
    let filled_width = if value > 0 {
        (STAT_BAR_TRACK_WIDTH * ratio).max(4.0)
    } else {
        0.0
    };

    let fill = container(text(""))
        .width(Length::Fixed(filled_width))
        .height(Length::Fixed(STAT_BAR_HEIGHT))
        .style(bar_fill_style(accent));

    let track = container(fill)
        .width(Length::Fixed(STAT_BAR_TRACK_WIDTH))
        .height(Length::Fixed(STAT_BAR_HEIGHT))
        .style(bar_track_style);

    column![
        row![text(label).size(13), text(value.to_string()).size(13)].spacing(8),
        track,
    ]
    .spacing(4)
    .into()
}
