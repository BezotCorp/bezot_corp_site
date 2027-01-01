use crate::ai_task::AiTask;
use crate::content_kind_filter::ContentKindFilter;
use crate::content_loader::load_content_entries;
use crate::editor_target::EditorTarget;
use crate::editorial_ai_client::{OllamaModel, PostReview};
use crate::media_client::{self, MediaAsset};
use crate::media_task::MediaTask;
use crate::page::Page;
use crate::page_reader::load_page_editor;
use crate::page_writer::delete_page_with_core;
use crate::post_reader::load_post_editor;
use crate::post_writer::delete_post_with_core;
use crate::preview_client::PreviewSession;
use crate::studio_state::StudioState;
use crate::{prepare_site, preview_client};
use bezotcorp_site_common::Locale;
use bezotcorp_site_common::{CardItemField, PageBlockField, PageField};
use bezotcorp_site_common::{PageBlockKind, PostEditorState, PostField};

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Navigate(Page),
    ShowEditorTarget(EditorTarget),
    ReloadContent,
    SelectEntry(String),
    NewPost,
    SavePost,
    PostSaved(Result<String, String>),
    PrepareSite,
    SearchQueryChanged(String),
    ShowAllContent,
    ShowPages,
    ShowPosts,
    PreviousPage,
    NextPage,
    MarkDraft,
    MarkPublished,
    MarkArchived,
    ApplySeoTemplate,
    ApplyMonetizedTemplate,
    ClearAffiliateFields,
    PostDateChanged(String),
    PostStatusChanged(String),
    PostAuthorChanged(String),
    PostFieldChanged(Locale, PostField, String),
    AddParagraph(Locale),
    RemoveParagraph(Locale, usize),
    MoveParagraphUp(Locale, usize),
    MoveParagraphDown(Locale, usize),
    ParagraphChanged(Locale, usize, String),
    DeletePost,

    NewPage,
    SavePage,
    PageSaved(Result<String, String>),
    DeletePage,
    PageIdChanged(String),
    PageFieldChanged(Locale, PageField, String),
    MarkPageDraft(Locale),
    MarkPagePublished(Locale),
    AddPageBlock(Locale, PageBlockKind),
    RemovePageBlock(Locale, usize),
    MovePageBlockUp(Locale, usize),
    MovePageBlockDown(Locale, usize),
    PageBlockTextChanged(Locale, usize, PageBlockField, String),
    PageBlockNumberChanged(Locale, usize, PageBlockField, String),
    PageBlockFlagToggled(Locale, usize, PageBlockField),
    AddCardItem(Locale, usize),
    RemoveCardItem(Locale, usize, usize),
    CardItemFieldChanged(Locale, usize, usize, CardItemField, String),

    AiDraftModelChanged(String),
    AiReviewModelChanged(String),
    AiVramChanged(String),
    AiTopicChanged(String),
    LoadModels,
    ModelsLoaded(Result<Vec<OllamaModel>, String>),
    GenerateDraft,
    DraftGenerated(Box<Result<PostEditorState, String>>),
    RunReview,
    ReviewCompleted(Result<Vec<PostReview>, String>),

    LoadMedia,
    MediaLoaded(Result<Vec<MediaAsset>, String>),
    PickAndUploadMedia,
    MediaUploaded(Result<Option<MediaAsset>, String>),
    CopyMediaPath(String),

    StartPreview,
    PreviewReady(Result<PreviewSession, String>),
    StopPreview,
    OpenPreviewUrl(String),
}

impl Message {
    pub(crate) fn apply(state: &mut StudioState, message: Message) {
        match message {
            Self::GenerateDraft
            | Self::RunReview
            | Self::LoadModels
            | Self::LoadMedia
            | Self::PickAndUploadMedia
            | Self::CopyMediaPath(_)
            | Self::StartPreview
            | Self::SavePost
            | Self::SavePage => {
                unreachable!("intercepted in update() before reaching apply()")
            }
            Self::AiDraftModelChanged(value) => state.ai_draft_model = value,
            Self::AiReviewModelChanged(value) => state.ai_review_model = value,
            Self::AiVramChanged(value) => state.ai_vram_gb = value,
            Self::AiTopicChanged(value) => state.ai_topic = value,
            Self::ModelsLoaded(result) => {
                state.ai_task = AiTask::Idle;
                match result {
                    Ok(models) => {
                        state.notice = Some(format!("{} modèle(s) trouvé(s).", models.len()));
                        state.ai_models = models;
                    }
                    Err(error) => state.error = Some(error),
                }
            }
            Self::DraftGenerated(result) => {
                state.ai_task = AiTask::Idle;
                match *result {
                    Ok(editor) => {
                        state.notice = Some(format!("Brouillon IA créé : {}.", editor.id()));
                        state.post_editor = editor;
                        state.editor_target = EditorTarget::Post;
                        state.selected_entry_id = None;
                        state.current_page = Page::Editor;
                        if let Ok(entries) = load_content_entries(&state.project_root) {
                            state.entries = entries;
                            state.clamp_page_index();
                        }
                    }
                    Err(error) => state.error = Some(error),
                }
            }
            Self::ReviewCompleted(result) => {
                state.ai_task = AiTask::Idle;
                match result {
                    Ok(reviews) => {
                        state.notice = Some(format!("{} analyse(s) reçue(s).", reviews.len()));
                        state.ai_reviews = reviews;
                    }
                    Err(error) => state.error = Some(error),
                }
            }
            Self::MediaLoaded(result) => {
                state.media_task = MediaTask::Idle;
                match result {
                    Ok(assets) => {
                        state.notice = Some(format!("{} fichier(s) trouvé(s).", assets.len()));
                        state.media_assets = assets;
                    }
                    Err(error) => state.error = Some(error),
                }
            }
            Self::MediaUploaded(result) => {
                state.media_task = MediaTask::Idle;
                match result {
                    Ok(Some(asset)) => {
                        state.notice = Some(format!("Fichier envoyé : {}.", asset.public_path));
                        if let Ok(assets) = media_client::list_media(&state.project_root) {
                            state.media_assets = assets;
                        } else {
                            state.media_assets.push(asset);
                        }
                    }
                    Ok(None) => {}
                    Err(error) => state.error = Some(error),
                }
            }
            Self::PreviewReady(result) => {
                state.preview_starting = false;
                match result {
                    Ok(session) => {
                        state.notice = Some("Aperçu réel prêt.".to_string());
                        state.preview = Some(session);
                    }
                    Err(error) => state.error = Some(error),
                }
            }
            Self::StopPreview => {
                if let Some(session) = state.preview.take() {
                    match preview_client::stop_preview(&session) {
                        Ok(()) => state.notice = Some("Aperçu arrêté.".to_string()),
                        Err(error) => state.error = Some(error.to_string()),
                    }
                }
            }
            Self::OpenPreviewUrl(url) => {
                let _ = open::that(url);
            }
            Self::Navigate(page) => state.current_page = page,
            Self::ShowEditorTarget(target) => {
                state.editor_target = target;
                state.selected_entry_id = None;
                state.confirm_delete = false;
            }
            Self::ReloadContent => match load_content_entries(&state.project_root) {
                Ok(entries) => {
                    state.entries = entries;
                    state.clamp_page_index();
                    state.notice = Some("Contenu rechargé.".to_string());
                    state.error = None;
                }
                Err(error) => {
                    state.error = Some(error.to_string());
                }
            },
            Self::SelectEntry(id) => {
                let selected_kind = state
                    .entries
                    .iter()
                    .find(|entry| entry.id() == id)
                    .map(|entry| entry.kind());

                state.selected_entry_id = Some(id);
                state.confirm_delete = false;
                let selected_id = state.selected_entry_id.clone().unwrap_or_default();

                match selected_kind {
                    Some("post") => match load_post_editor(&state.project_root, &selected_id) {
                        Ok(editor) => {
                            state.post_editor = editor;
                            state.editor_target = EditorTarget::Post;
                            state.notice = Some(format!("Article chargé : {selected_id}."));
                            state.current_page = Page::Editor;
                            state.error = None;
                        }
                        Err(error) => {
                            state.error = Some(error.to_string());
                        }
                    },
                    Some("page") => match load_page_editor(&state.project_root, &selected_id) {
                        Ok(editor) => {
                            state.page_editor = editor;
                            state.editor_target = EditorTarget::Page;
                            state.notice = Some(format!("Page chargée : {selected_id}."));
                            state.current_page = Page::Editor;
                            state.error = None;
                        }
                        Err(error) => {
                            state.error = Some(error.to_string());
                        }
                    },
                    _ => {
                        state.notice = Some("Contenu inconnu.".to_string());
                    }
                }
            }
            Self::NewPost => {
                state.post_editor = Default::default();
                state.editor_target = EditorTarget::Post;
                state.notice = Some("Nouveau brouillon d’article prêt.".to_string());
                state.selected_entry_id = None;
                state.current_page = Page::Editor;
                state.confirm_delete = false;
                state.error = None;
            }
            Self::NewPage => {
                state.page_editor = Default::default();
                state.editor_target = EditorTarget::Page;
                state.notice = Some("Nouvelle page prête.".to_string());
                state.selected_entry_id = None;
                state.current_page = Page::Editor;
                state.confirm_delete = false;
                state.error = None;
            }
            Self::PrepareSite => match prepare_site(&state.project_root) {
                Ok(()) => {
                    state.notice = Some("Site final préparé avec succès.".to_string());
                    state.error = None;
                }
                Err(error) => {
                    state.error = Some(error.to_string());
                }
            },
            Self::SearchQueryChanged(value) => {
                state.search_query = value;
                state.reset_page();
            }
            Self::ShowAllContent => {
                state.kind_filter = ContentKindFilter::All;
                state.reset_page();
            }
            Self::ShowPages => {
                state.kind_filter = ContentKindFilter::Pages;
                state.reset_page();
            }
            Self::ShowPosts => {
                state.kind_filter = ContentKindFilter::Posts;
                state.reset_page();
            }
            Self::PreviousPage => state.previous_page(),
            Self::NextPage => state.next_page(),
            Self::MarkDraft => state.post_editor.mark_draft(),
            Self::MarkPublished => state.post_editor.publish(),
            Self::MarkArchived => state.post_editor.archive(),
            Self::ApplySeoTemplate => {
                state.post_editor.apply_seo_template();
                state.notice = Some("Modèle SEO appliqué.".to_string());
                state.error = None;
            }
            Self::ApplyMonetizedTemplate => {
                state.post_editor.apply_monetized_template();
                state.notice = Some("Modèle monétisé appliqué.".to_string());
                state.error = None;
            }
            Self::ClearAffiliateFields => {
                state.post_editor.clear_affiliate();
                state.notice = Some("Champs affiliation vidés.".to_string());
                state.error = None;
            }
            Self::PostDateChanged(value) => state.post_editor.change_date(value),
            Self::PostStatusChanged(value) => state.post_editor.change_status(value),
            Self::PostAuthorChanged(value) => state.post_editor.change_author(value),
            Self::PostFieldChanged(locale, field, value) => {
                state.post_editor.change_field(locale, field, value);
            }
            Self::AddParagraph(locale) => state.post_editor.add_paragraph(locale),
            Self::RemoveParagraph(locale, index) => {
                state.post_editor.remove_paragraph(locale, index);
            }
            Self::MoveParagraphUp(locale, index) => {
                state.post_editor.move_paragraph_up(locale, index);
            }
            Self::MoveParagraphDown(locale, index) => {
                state.post_editor.move_paragraph_down(locale, index);
            }
            Self::ParagraphChanged(locale, index, value) => {
                state.post_editor.change_paragraph(locale, index, value);
            }
            Self::PostSaved(result) => {
                state.saving = false;
                match result {
                    Ok(notice) => {
                        state.notice = Some(notice);
                        match load_content_entries(&state.project_root) {
                            Ok(entries) => {
                                state.entries = entries;
                                state.clamp_page_index();
                                state.error = None;
                            }
                            Err(error) => {
                                state.error =
                                    Some(format!("Impossible de recharger le contenu : {error}"));
                            }
                        }
                    }
                    Err(error) => {
                        state.error = Some(error);
                    }
                }
            }
            Self::DeletePost => {
                if !state.confirm_delete {
                    state.confirm_delete = true;
                    state.notice =
                        Some("Clique à nouveau pour confirmer la suppression.".to_string());
                    state.error = None;
                    return;
                }

                let post_id = state.post_editor.id().to_string();
                state.confirm_delete = false;

                match delete_post_with_core(&state.project_root, &post_id) {
                    Ok(()) => {
                        state.notice = Some(format!("Article supprimé : {post_id}."));
                        state.post_editor = Default::default();
                        state.selected_entry_id = None;
                        state.current_page = Page::Library;
                        state.error = None;
                        if let Ok(entries) = load_content_entries(&state.project_root) {
                            state.entries = entries;
                            state.clamp_page_index();
                        }
                    }
                    Err(error) => {
                        state.error = Some(error.to_string());
                    }
                }
            }

            Self::PageIdChanged(value) => state.page_editor.change_id(value),
            Self::PageFieldChanged(locale, field, value) => {
                state.page_editor.change_field(locale, field, value);
            }
            Self::MarkPageDraft(locale) => state.page_editor.mark_draft(locale),
            Self::MarkPagePublished(locale) => state.page_editor.publish_locale(locale),
            Self::AddPageBlock(locale, kind) => state.page_editor.add_block(locale, kind),
            Self::RemovePageBlock(locale, index) => state.page_editor.remove_block(locale, index),
            Self::MovePageBlockUp(locale, index) => state.page_editor.move_block_up(locale, index),
            Self::MovePageBlockDown(locale, index) => {
                state.page_editor.move_block_down(locale, index);
            }
            Self::PageBlockTextChanged(locale, index, field, value) => {
                state
                    .page_editor
                    .change_block_text(locale, index, field, value);
            }
            Self::PageBlockNumberChanged(locale, index, field, value) => {
                state
                    .page_editor
                    .change_block_number(locale, index, field, &value);
            }
            Self::PageBlockFlagToggled(locale, index, field) => {
                state.page_editor.toggle_block_flag(locale, index, field);
            }
            Self::AddCardItem(locale, block_index) => {
                state.page_editor.add_card(locale, block_index);
            }
            Self::RemoveCardItem(locale, block_index, item_index) => {
                state
                    .page_editor
                    .remove_card(locale, block_index, item_index);
            }
            Self::CardItemFieldChanged(locale, block_index, item_index, field, value) => {
                state
                    .page_editor
                    .change_card(locale, block_index, item_index, field, value);
            }
            Self::PageSaved(result) => {
                state.saving = false;
                match result {
                    Ok(notice) => {
                        state.notice = Some(notice);
                        match load_content_entries(&state.project_root) {
                            Ok(entries) => {
                                state.entries = entries;
                                state.clamp_page_index();
                                state.error = None;
                            }
                            Err(error) => {
                                state.error =
                                    Some(format!("Impossible de recharger le contenu : {error}"));
                            }
                        }
                    }
                    Err(error) => {
                        state.error = Some(error);
                    }
                }
            }
            Self::DeletePage => {
                if !state.confirm_delete {
                    state.confirm_delete = true;
                    state.notice =
                        Some("Clique à nouveau pour confirmer la suppression.".to_string());
                    state.error = None;
                    return;
                }

                let page_id = state.page_editor.id().to_string();
                state.confirm_delete = false;

                match delete_page_with_core(&state.project_root, &page_id) {
                    Ok(()) => {
                        state.notice = Some(format!("Page supprimée : {page_id}."));
                        state.page_editor = Default::default();
                        state.selected_entry_id = None;
                        state.current_page = Page::Library;
                        state.error = None;
                        if let Ok(entries) = load_content_entries(&state.project_root) {
                            state.entries = entries;
                            state.clamp_page_index();
                        }
                    }
                    Err(error) => {
                        state.error = Some(error.to_string());
                    }
                }
            }
        }
    }
}
