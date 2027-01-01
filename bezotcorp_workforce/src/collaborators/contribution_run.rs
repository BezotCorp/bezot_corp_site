use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use bezotcorp_site_common::{PostEditorState, new_uuid, today_yyyy_mm_dd};

use crate::collaborators::{
    ContributionMessage, ContributionTarget, Identity, Mission, MissionStart, Persona, Repository,
};
use crate::tools::StudioCore;

pub(crate) struct ContributionRun<'a> {
    model: &'a str,
    target: &'a ContributionTarget,
    state_directory: PathBuf,
    project_root: PathBuf,
    repository_root: PathBuf,
    identity: Identity,
    persona: String,
    repository: Repository,
}

impl<'a> ContributionRun<'a> {
    pub(crate) fn open(
        target: &'a ContributionTarget,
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

        let repository = Repository::open(&repository_root, target, &identity.full_name())?;

        Ok(Self {
            model,
            target,
            state_directory,
            project_root,
            repository_root,
            identity,
            persona,
            repository,
        })
    }

    pub(crate) fn run(
        &self,
        selected_article: &PostEditorState,
        checkpoint: &dyn Fn() -> io::Result<()>,
    ) -> io::Result<String> {
        let today = today_yyyy_mm_dd();

        match self.begin(selected_article, &today, checkpoint)? {
            MissionStart::Submitted(url) => Ok(url),
            MissionStart::Active(mission) => self.complete(*mission, checkpoint),
        }
    }

    fn begin(
        &self,
        selected_article: &PostEditorState,
        today: &str,
        checkpoint: &dyn Fn() -> io::Result<()>,
    ) -> io::Result<MissionStart> {
        match Mission::load(&self.state_directory)? {
            Some(mission) if mission.article().id() == selected_article.id() => {
                mission.require_target(self.target)?;
                if let Some(url) = mission.pull_request() {
                    return Ok(MissionStart::Submitted(url.to_string()));
                }

                Ok(MissionStart::Active(Box::new(mission)))
            }

            Some(mission) if mission.pull_request().is_none() => Err(io::Error::other(
                "Another editorial contribution is awaiting completion",
            )),

            Some(mission) if mission.date() == today => Err(io::Error::other(
                "Daily editorial contribution quota already reached",
            )),

            _ => Ok(MissionStart::Active(Box::new(self.create_mission(
                selected_article,
                today,
                checkpoint,
            )?))),
        }
    }

    fn create_mission(
        &self,
        selected_article: &PostEditorState,
        today: &str,
        checkpoint: &dyn Fn() -> io::Result<()>,
    ) -> io::Result<Mission> {
        if self.repository.has_open_pull_request()? {
            return Err(io::Error::other("An editorial pull request is pending"));
        }

        checkpoint()?;
        self.repository.require_clean()?;
        self.repository.synchronize()?;
        let base = self.repository.head()?;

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
            self.target,
            format!("content/editorial-{}", new_uuid()),
            article,
            title,
            body,
            pull_request_body,
        );

        checkpoint()?;
        self.repository.require_commit(&base)?;
        mission.record_base_commit(base);
        mission.save(&self.state_directory)?;

        Ok(mission)
    }

    fn complete(
        &self,
        mut mission: Mission,
        checkpoint: &dyn Fn() -> io::Result<()>,
    ) -> io::Result<String> {
        let base = mission
            .base_commit()
            .ok_or_else(|| io::Error::other("Editorial mission has no recorded base commit"))?
            .to_string();

        checkpoint()?;
        self.repository.ensure_branch(mission.branch(), &base)?;

        let content_root = self.project_root.join("content");

        if mission.prepared_tree().is_none() {
            if mission.commit().is_some() {
                return Err(io::Error::other("Editorial mission has no prepared tree"));
            }

            self.repository.require_preparable(
                mission.branch(),
                &base,
                &content_root,
                mission.article().date(),
                mission.article().id(),
            )?;

            checkpoint()?;
            StudioCore::new(&self.project_root).save_post(mission.article())?;

            checkpoint()?;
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

        checkpoint()?;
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

        self.repository
            .verify_contribution(&mission, &commit, &content_root)?;

        if mission.commit().is_none() {
            mission.record_commit(commit.clone());
            mission.save(&self.state_directory)?;
        }

        let url = match self
            .repository
            .find_pull_request(mission.branch(), &commit)?
        {
            Some(url) => url,
            None => {
                checkpoint()?;
                self.repository.push(mission.branch(), &commit)?;
                checkpoint()?;

                match self.repository.create_pull_request(
                    mission.branch(),
                    &commit,
                    mission.commit_title(),
                    mission.pull_request_body(),
                ) {
                    Ok(_) => self
                        .repository
                        .find_pull_request(mission.branch(), &commit)?
                        .ok_or_else(|| {
                            io::Error::other("Created pull request not yet verifiable")
                        })?,
                    Err(error) => match self
                        .repository
                        .find_pull_request(mission.branch(), &commit)?
                    {
                        Some(url) => url,
                        None => return Err(error),
                    },
                }
            }
        };

        mission.record_pull_request(url.clone());
        mission.save(&self.state_directory)?;

        Ok(url)
    }
}
