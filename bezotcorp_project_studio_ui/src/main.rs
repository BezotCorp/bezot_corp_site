mod ai_task;
mod ai_view;
mod card_item_field;
mod content_kind_filter;
mod content_loader;
mod editor_target;
mod editorial_ai_client;
mod editorial_ai_runner;
mod locale;
mod media_client;
mod media_task;
mod media_view;
mod message;
mod page;
mod page_block_field;
mod page_field;
mod page_reader;
mod page_workspace_view;
mod page_writer;
mod post_field;
mod post_reader;
mod post_writer;
mod preview_client;
mod preview_view;
mod project_paths;
mod studio_core_runner;
mod studio_state;
mod studio_view;
mod styles;
mod task_hint;
mod vram_fit;
mod widgets;

#[cfg(test)]
mod tests;

use std::{env, io, path::PathBuf};

use bezotcorp_site_common::{PostEditorState, PostLocaleEditor, invalid_input};
use iced::{Result, Task, Theme, application};

use ai_task::AiTask;
use content_kind_filter::ContentKindFilter;
use content_loader::load_content_entries;
use editor_target::EditorTarget;
use editorial_ai_client::{OllamaModel, PostReview};
use media_client::MediaAsset;
use media_task::MediaTask;
use message::Message;
use page::Page;
use page_writer::save_page_with_core;
use post_writer::save_post_with_core;
use preview_client::PreviewSession;
use project_paths::resolve_project_root;
use studio_core_runner::{run_studio_core_to_prepare_site, studio_core_failure};
use studio_state::StudioState;
use studio_view::view;

fn main() -> Result {
    let state = match boot_state() {
        Ok(state) => state,
        Err(error) => StudioState {
            project_root: PathBuf::from("."),
            entries: Vec::new(),
            search_query: String::new(),
            kind_filter: ContentKindFilter::All,
            page_index: 0,
            selected_entry_id: None,
            post_editor: Default::default(),
            page_editor: Default::default(),
            editor_target: EditorTarget::Post,
            current_page: Page::Dashboard,
            confirm_delete: false,
            ai_draft_model: String::new(),
            ai_review_model: String::new(),
            ai_vram_gb: String::new(),
            ai_topic: String::new(),
            ai_task: AiTask::default(),
            ai_models: Vec::new(),
            ai_reviews: Vec::new(),
            media_task: MediaTask::default(),
            media_assets: Vec::new(),
            preview_starting: false,
            preview: None,
            saving: false,
            notice: None,
            error: Some(error.to_string()),
        },
    };

    application(move || state.clone(), update, view)
        .title("BezotCorp Project Studio")
        .theme(theme)
        .run()
}

fn boot_state() -> io::Result<StudioState> {
    let args = env::args().collect::<Vec<_>>();
    let project_root_argument = project_root_argument(&args)?;
    let project_root = resolve_project_root(project_root_argument)?;
    let entries = load_content_entries(&project_root)?;
    // Best-effort: a model catalogue that fails to load (Ollama not running
    // yet, say) must not block the rest of the studio from starting. The
    // "Actualiser la liste" button in the IA tab covers the retry.
    let ai_models = editorial_ai_client::list_models(&project_root).unwrap_or_default();
    let media_assets = media_client::list_media(&project_root).unwrap_or_default();

    Ok(StudioState {
        project_root,
        entries,
        search_query: String::new(),
        kind_filter: ContentKindFilter::All,
        page_index: 0,
        selected_entry_id: None,
        post_editor: Default::default(),
        page_editor: Default::default(),
        editor_target: EditorTarget::Post,
        current_page: Page::Dashboard,
        confirm_delete: false,
        ai_draft_model: String::new(),
        ai_review_model: String::new(),
        ai_vram_gb: String::new(),
        ai_topic: String::new(),
        ai_task: AiTask::default(),
        ai_models,
        ai_reviews: Vec::new(),
        media_task: MediaTask::default(),
        media_assets,
        preview_starting: false,
        preview: None,
        saving: false,
        notice: None,
        error: None,
    })
}

fn project_root_argument(args: &[String]) -> io::Result<&str> {
    match args {
        [_program] => Ok("site"),
        [_program, project_root] => Ok(project_root),
        _ => Err(invalid_input(
            "usage: bezotcorp_project_studio_ui [project-root]",
        )),
    }
}

fn update(state: &mut StudioState, message: Message) -> Task<Message> {
    match message {
        Message::GenerateDraft => {
            state.ai_task = AiTask::GeneratingDraft;
            state.error = None;
            state.notice = None;
            let project_root = state.project_root.clone();
            let model = state.ai_draft_model.clone();
            let topic = state.ai_topic.clone();
            Task::perform(generate_draft_async(project_root, model, topic), |result| {
                Message::DraftGenerated(Box::new(result))
            })
        }
        Message::RunReview => {
            state.ai_task = AiTask::RunningReview;
            state.error = None;
            state.notice = None;
            let project_root = state.project_root.clone();
            let model = state.ai_review_model.clone();
            Task::perform(
                run_review_async(project_root, model),
                Message::ReviewCompleted,
            )
        }
        Message::LoadModels => {
            state.ai_task = AiTask::LoadingModels;
            state.error = None;
            state.notice = None;
            let project_root = state.project_root.clone();
            Task::perform(list_models_async(project_root), Message::ModelsLoaded)
        }
        Message::LoadMedia => {
            state.media_task = MediaTask::LoadingList;
            state.error = None;
            state.notice = None;
            let project_root = state.project_root.clone();
            Task::perform(list_media_async(project_root), Message::MediaLoaded)
        }
        Message::PickAndUploadMedia => {
            state.media_task = MediaTask::Uploading;
            state.error = None;
            state.notice = None;
            let project_root = state.project_root.clone();
            Task::perform(pick_and_upload_media_async(project_root), |result| {
                Message::MediaUploaded(result)
            })
        }
        Message::CopyMediaPath(path) => iced::clipboard::write(path),
        Message::SavePost => {
            state.saving = true;
            state.error = None;
            state.notice = None;
            let existed_before_save = state.edited_post_exists();
            let project_root = state.project_root.clone();
            let editor = state.post_editor.clone();
            Task::perform(
                save_post_async(project_root, editor, existed_before_save),
                Message::PostSaved,
            )
        }
        Message::SavePage => {
            state.saving = true;
            state.error = None;
            state.notice = None;
            let existed_before_save = state.edited_page_exists();
            let project_root = state.project_root.clone();
            let editor = state.page_editor.clone();
            Task::perform(
                save_page_async(project_root, editor, existed_before_save),
                Message::PageSaved,
            )
        }
        Message::StartPreview => {
            if let Some(session) = state.preview.take() {
                let _ = preview_client::stop_preview(&session);
            }
            state.preview_starting = true;
            state.error = None;
            state.notice = None;
            let project_root = state.project_root.clone();

            match state.editor_target {
                EditorTarget::Post => {
                    let editor = state.post_editor.clone();
                    Task::perform(start_post_preview_async(project_root, editor), |result| {
                        Message::PreviewReady(result)
                    })
                }
                EditorTarget::Page => {
                    let editor = state.page_editor.clone();
                    Task::perform(start_page_preview_async(project_root, editor), |result| {
                        Message::PreviewReady(result)
                    })
                }
            }
        }
        other => {
            Message::apply(state, other);
            Task::none()
        }
    }
}

async fn generate_draft_async(
    project_root: PathBuf,
    model: String,
    topic: String,
) -> std::result::Result<PostEditorState, String> {
    editorial_ai_client::generate_draft(&project_root, &model, &topic)
        .map_err(|error| error.to_string())
}

async fn run_review_async(
    project_root: PathBuf,
    model: String,
) -> std::result::Result<Vec<PostReview>, String> {
    editorial_ai_client::run_review(&project_root, &model).map_err(|error| error.to_string())
}

async fn list_models_async(project_root: PathBuf) -> std::result::Result<Vec<OllamaModel>, String> {
    editorial_ai_client::list_models(&project_root).map_err(|error| error.to_string())
}

async fn list_media_async(project_root: PathBuf) -> std::result::Result<Vec<MediaAsset>, String> {
    media_client::list_media(&project_root).map_err(|error| error.to_string())
}

/// Publishing a "published" entry can push, open, and merge a real Pull
/// Request (see `bezotcorp_project_studio_core::git_publisher`), so this can
/// take real time — it must run off the UI thread like the other network-
/// bound actions here.
async fn save_post_async(
    project_root: PathBuf,
    editor: PostEditorState,
    existed_before_save: bool,
) -> std::result::Result<String, String> {
    save_post_with_core(&project_root, &editor)
        .map(|()| save_notice(existed_before_save, &editor.id))
        .map_err(|error| error.to_string())
}

async fn save_page_async(
    project_root: PathBuf,
    editor: bezotcorp_site_common::PageEditorState,
    existed_before_save: bool,
) -> std::result::Result<String, String> {
    save_page_with_core(&project_root, &editor)
        .map(|()| save_page_notice(existed_before_save, &editor.id))
        .map_err(|error| error.to_string())
}

async fn start_post_preview_async(
    project_root: PathBuf,
    editor: PostEditorState,
) -> std::result::Result<PreviewSession, String> {
    preview_client::start_post_preview(&project_root, &editor).map_err(|error| error.to_string())
}

async fn start_page_preview_async(
    project_root: PathBuf,
    editor: bezotcorp_site_common::PageEditorState,
) -> std::result::Result<PreviewSession, String> {
    preview_client::start_page_preview(&project_root, &editor).map_err(|error| error.to_string())
}

/// Opens the native file picker off the UI thread, then uploads the chosen
/// file through studio_core in the same async step — a cancelled dialog
/// yields `Ok(None)`, never an error.
async fn pick_and_upload_media_async(
    project_root: PathBuf,
) -> std::result::Result<Option<MediaAsset>, String> {
    let Some(file) = rfd::AsyncFileDialog::new()
        .add_filter("Images", &["png", "jpg", "jpeg", "gif", "webp", "svg"])
        .pick_file()
        .await
    else {
        return Ok(None);
    };

    media_client::upload_media(&project_root, file.path())
        .map(Some)
        .map_err(|error| error.to_string())
}

fn theme(_state: &StudioState) -> Theme {
    Theme::Dark
}

fn apply_seo_template(editor: &mut PostEditorState) {
    editor.status = "draft".to_string();
    editor.author = "BezotCorp".to_string();
    editor.fr.description =
        "Un article BezotCorp conçu pour répondre clairement à une question précise et améliorer la visibilité organique du site.".to_string();
    editor.en.description =
        "A BezotCorp article designed to answer a focused question clearly and improve the site's organic visibility.".to_string();
    editor.fr.paragraphs = vec![
        "Commence par une réponse directe au problème du lecteur, puis développe les critères de décision, les limites et les étapes concrètes à suivre. L’objectif est de publier un contenu utile, compréhensible et assez précis pour être référencé sur une requête longue traîne.".to_string(),
    ];
    editor.en.paragraphs = vec![
        "Start with a direct answer to the reader's problem, then explain the decision criteria, the limits, and the concrete next steps. The goal is to publish useful, understandable, and precise content that can rank for a long-tail query.".to_string(),
    ];
}

fn apply_monetized_template(editor: &mut PostEditorState) {
    apply_seo_template(editor);
    editor.fr.affiliate_title = "Ressource recommandée".to_string();
    editor.fr.affiliate_text =
        "Un outil ou une ressource complémentaire pour passer plus vite de l’idée à l’action."
            .to_string();
    editor.fr.affiliate_label = "Voir l’offre".to_string();
    editor.fr.affiliate_disclosure = "Lien affilié ou sponsorisé.".to_string();
    editor.en.affiliate_title = "Recommended resource".to_string();
    editor.en.affiliate_text =
        "A complementary tool or resource to move faster from idea to action.".to_string();
    editor.en.affiliate_label = "View offer".to_string();
    editor.en.affiliate_disclosure = "Affiliate or sponsored link.".to_string();
}

fn clear_affiliate_fields(editor: &mut PostLocaleEditor) {
    editor.affiliate_title.clear();
    editor.affiliate_text.clear();
    editor.affiliate_url.clear();
    editor.affiliate_label.clear();
    editor.affiliate_disclosure.clear();
}

fn prepare_site(project_root: &std::path::Path) -> io::Result<()> {
    let output =
        run_studio_core_to_prepare_site(&[project_root.as_os_str().to_owned(), "production".into()])?;

    if output.is_success() {
        Ok(())
    } else {
        Err(studio_core_failure(&output))
    }
}

fn save_notice(existed_before_save: bool, post_id: &str) -> String {
    if existed_before_save {
        format!("Article mis à jour : {post_id}.")
    } else {
        format!("Article créé : {post_id}.")
    }
}

fn save_page_notice(existed_before_save: bool, page_id: &str) -> String {
    if existed_before_save {
        format!("Page mise à jour : {page_id}.")
    } else {
        format!("Page créée : {page_id}.")
    }
}
