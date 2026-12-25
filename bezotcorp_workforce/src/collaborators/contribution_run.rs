use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use bezotcorp_site_common::{new_uuid, today_yyyy_mm_dd, Locale, PostEditorState};

use crate::collaborators::{
    ContributionMessage, ContributionTarget, Experience, Identity, Mission,
    MissionStart, Persona, Repository,
};
use crate::tools::StudioCore;

pub(crate) struct ContributionRun<'a> {
    model: &'a str,
    state_directory: PathBuf,
    project_root: PathBuf,
    repository_root: PathBuf,
    identity: Identity,
    persona: String,
    repository: Repository,
}

impl<'a> ContributionRun<'a> {
    pub(crate) fn open(
        target: &ContributionTarget,
        personal_directory: &Path,
        state_directory: &Path,
        model: &'a str,
    ) -> io::Result<Self> {
        let project_root = target.project_root().canonicalize()?;
        let repository_root = target.repository_root().canonicalize()?;
        let state_directory = state_directory.canonicalize()?;

        if !project_root.starts_with(&repository_root)
            || state_directory.starts_with(&repository_root)
        {
            return Err(io::Error::other(
                "Invalid collaborator project or state directory",
            ));
        }

        let identity = Identity::load(personal_directory)?
            .ok_or_else(|| io::Error::other("Collaborator is not initialized"))?;

        let persona = Persona::load(personal_directory)?
            .ok_or_else(|| io::Error::other("Collaborator persona is missing"))?
            .prompt()?;

        let repository = Repository::open(
            &repository_root,
            target.upstream(),
            target.fork(),
            target.account(),
            &identity.full_name(),
            target.git_email(),
            target.git_signing_key_environment(),
            target.forge(),
        )?;

        Ok(Self {
            model,
            state_directory,
            project_root,
            repository_root,
            identity,
            persona,
            repository,
        })
    }

    pub(crate) fn run(&self, selected_article: &PostEditorState) -> io::Result<String> {
        let today = today_yyyy_mm_dd();

        match self.begin(selected_article, &today)? {
            MissionStart::Submitted(url) => Ok(url),
            MissionStart::Active(mission) => self.complete(mission),
        }
    }

    fn begin(&self, selected_article: &PostEditorState, today: &str) -> io::Result<MissionStart> {
        match Mission::load(&self.state_directory)? {
            Some(mission) if mission.article().id() == selected_article.id() => {
                if let Some(url) = mission.pull_request() {
                    return Ok(MissionStart::Submitted(url.to_string()));
                }

                Ok(MissionStart::Active(mission))
            }

            Some(mission) if mission.pull_request().is_none() => Err(io::Error::other(
                "Another editorial contribution is awaiting completion",
            )),

            Some(mission) if mission.date() == today => Err(io::Error::other(
                "Daily editorial contribution quota already reached",
            )),

            _ => Ok(MissionStart::Active(
                self.create_mission(selected_article, today)?,
            )),
        }
    }

    fn create_mission(
        &self,
        selected_article: &PostEditorState,
        today: &str,
    ) -> io::Result<Mission> {
        if self.repository.has_open_pull_request()? {
            return Err(io::Error::other("An editorial pull request is pending"));
        }

        self.repository.require_clean()?;
        self.repository.synchronize()?;

        let conventions = match fs::read_to_string(self.repository_root.join("CONTRIBUTING.md")) {
            Ok(content) => content,
            Err(error) if error.kind() == io::ErrorKind::NotFound => String::new(),
            Err(error) => return Err(error),
        };

        let template = fs::read_to_string(
            self.repository_root
                .join(".github/PULL_REQUEST_TEMPLATE/editorial.md"),
        )?;

        let mut article = selected_article.clone();

        article.change_author(self.identity.full_name());
        article.change_date(today.to_string());
        article.publish();

        let message = ContributionMessage::generate(
            self.model,
            &self.persona,
            &conventions,
            &template,
            &article,
        )?;

        let (title, body, pull_request_body) = message.into_parts();

        let mut mission = Mission::new(
            today.to_string(),
            format!("content/editorial-{}", new_uuid()),
            article,
            title,
            body,
            pull_request_body,
        );

        mission.record_base_commit(self.repository.head()?);
        mission.save(&self.state_directory)?;

        Ok(mission)
    }

    fn complete(&self, mut mission: Mission) -> io::Result<String> {
        let base = mission
            .base_commit()
            .ok_or_else(|| io::Error::other("Editorial mission has no recorded base commit"))?
            .to_string();

        self.repository.ensure_branch(mission.branch(), &base)?;

        let content_root = self.project_root.join("content");

        if mission.prepared_tree().is_none() {
            if mission.commit().is_some() {
                return Err(io::Error::other("Editorial mission has no prepared tree"));
            }

            self.repository.require_commit(&base)?;

            StudioCore::new(&self.project_root).save_post(mission.article())?;

            let tree = self.repository.prepare_content(
                mission.branch(),
                &content_root,
                mission.article().date(),
                mission.article().id(),
            )?;

            mission.record_prepared_tree(tree);
            mission.save(&self.state_directory)?;
        }

        let tree = mission
            .prepared_tree()
            .ok_or_else(|| io::Error::other("Missing prepared editorial tree"))?
            .to_string();

        let current = self.repository.head()?;

        let commit = match mission.commit() {
            Some(recorded) => recorded.to_string(),

            None if current == base => self.repository.commit_prepared(
                mission.branch(),
                &base,
                &tree,
                mission.commit_title(),
                mission.commit_body(),
            )?,

            None => current,
        };

        self.repository.verify_contribution(
            mission.branch(),
            &base,
            &tree,
            &commit,
            mission.commit_title(),
            &content_root,
        )?;

        if mission.commit().is_none() {
            mission.record_commit(commit);
            mission.save(&self.state_directory)?;
        }

        let url = match self.repository.find_pull_request(mission.branch())? {
            Some(url) => url,
            None => {
                self.repository.push(mission.branch())?;

                self.repository.create_pull_request(
                    mission.branch(),
                    mission.commit_title(),
                    mission.pull_request_body(),
                )?
            }
        };

        mission.record_pull_request(url.clone());
        mission.save(&self.state_directory)?;

        Experience::ContributionSubmitted {
            date: mission.date().to_string(),
            article_id: mission.article().id().to_string(),
            title: mission.article().locale(Locale::French).title().to_string(),
            pull_request: url.clone(),
        }
        .record(&self.state_directory)?;

        Ok(url)
    }
}
