use std::{
    collections::BTreeSet,
    io,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use bezotcorp_site_common::invalid_data;
use bezotcorp_site_filesystem::{Directory, File, RelativePath};

use crate::collaborators::{Attention, DirectoryLock, Experience, HrRequest, RecordArchive};

const MAXIMUM_REQUESTS: usize = 256;
const MAXIMUM_STORAGE_BYTES: usize = 4 * 1024 * 1024;

pub(crate) struct HumanResources {
    directory: PathBuf,
}

impl HumanResources {
    pub(crate) fn open(directory: &Path) -> io::Result<Self> {
        let directory = directory.canonicalize()?;

        Ok(Self { directory })
    }

    pub(crate) fn context(&self) -> io::Result<Value> {
        let requests = self.load()?;

        let pending = requests
            .iter()
            .filter(|request| request.status() == "pending")
            .count();

        let recent = requests
            .iter()
            .rev()
            .filter(|request| request.status() == "pending")
            .take(3)
            .map(HrRequest::summary)
            .collect::<Vec<_>>();

        Ok(json!({
            "pending": pending,
            "recent_requests": recent,
        }))
    }

    pub(crate) fn list(&self, offset: usize) -> io::Result<Value> {
        let requests = self.load()?;

        let archive = self.archive()?;
        let active = requests.iter().map(HrRequest::id).collect::<BTreeSet<_>>();
        let mut ids = archive.ids()?;
        ids.retain(|id| !active.contains(id.as_str()));
        let count = requests.len() + ids.len();
        let mut entries = requests
            .iter()
            .rev()
            .skip(offset)
            .take(10)
            .map(HrRequest::summary)
            .collect::<Vec<_>>();
        if entries.len() < 10 {
            for id in ids
                .iter()
                .rev()
                .skip(offset.saturating_sub(requests.len()))
                .take(10 - entries.len())
            {
                let request = Self::archived(&archive, id)?
                    .ok_or_else(|| invalid_data("Missing archived HR request"))?;
                entries.push(request.summary());
            }
        }
        let next_offset = offset.saturating_add(entries.len());
        Ok(json!({
            "count": count,
            "offset": offset,
            "next_offset": (next_offset < count).then_some(next_offset),
            "requests": entries,
        }))
    }

    pub(crate) fn read(&self, id: &str) -> io::Result<Value> {
        let requests = self.load()?;

        if let Some(request) = requests.iter().find(|request| request.id() == id) {
            return request.to_value();
        }
        Self::archived(&self.archive()?, id)?
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Unknown HR request"))?
            .to_value()
    }

    pub(crate) fn request(&self, subject: &str, message: &str) -> io::Result<Value> {
        let lock = DirectoryLock::human_resources(&self.directory)?;

        let mut requests = self.load()?;
        if let Some(previous) = requests.iter().rev().find(|request| {
            request.status() == "pending"
                && request.subject() == subject.trim()
                && request.message() == message.trim()
        }) {
            let result = previous.to_value()?;
            self.try_recover_records(&mut requests);
            return Ok(result);
        }

        self.archive_completed(&mut requests)?;
        if requests.len() >= MAXIMUM_REQUESTS {
            return Err(io::Error::other("Pending HR request storage limit reached"));
        }

        let request = HrRequest::new(subject, message)?;
        if requests
            .iter()
            .any(|previous| previous.id() == request.id())
            || Self::archived(&self.archive()?, request.id())?.is_some()
        {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "HR request identifier already exists",
            ));
        }

        requests.push(request);

        self.save(&requests)?;

        let result = requests
            .last()
            .ok_or_else(|| io::Error::other("Missing HR request"))?
            .to_value()?;
        self.try_recover_records(&mut requests);
        drop(lock);
        Ok(result)
    }

    fn record_submission(&self, request: &HrRequest) -> io::Result<()> {
        Experience::HrRequestSubmitted {
            date: request.requested_at().to_string(),
            request_id: request.id().to_string(),
            subject: request.subject().to_string(),
        }
        .record(&self.directory)
    }

    pub(crate) fn resolve(&self, id: &str, status: &str, response: &str) -> io::Result<Value> {
        let lock = DirectoryLock::human_resources(&self.directory)?;

        let mut requests = self.load()?;
        let Some(request) = requests.iter_mut().find(|request| request.id() == id) else {
            let mut request = Self::archived(&self.archive()?, id)?
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Unknown HR request"))?;
            // A terminal request accepts only an identical retry.
            request.resolve(status, response)?;
            return request.to_value();
        };

        request.resolve(status, response)?;

        let result = request.to_value()?;
        self.save(&requests)?;
        self.try_recover_records(&mut requests);

        drop(lock);
        Ok(result)
    }

    pub(crate) fn recover_notifications(&self) -> io::Result<()> {
        let lock = DirectoryLock::human_resources(&self.directory)?;
        let mut requests = self.load()?;
        self.recover_records(&mut requests)?;
        let result = self.archive_completed(&mut requests);
        drop(lock);
        result
    }

    /// A committed HR decision remains successful even if its announcement
    /// cannot yet be delivered. The scheduler retries the durable markers.
    fn try_recover_records(&self, requests: &mut Vec<HrRequest>) {
        if let Err(error) = self
            .recover_records(requests)
            .and_then(|()| self.archive_completed(requests))
        {
            eprintln!("HR recovery: {error}");
        }
    }

    fn archive(&self) -> io::Result<RecordArchive> {
        RecordArchive::open_named(&self.directory, "hr-archive")
    }

    fn archived(archive: &RecordArchive, id: &str) -> io::Result<Option<HrRequest>> {
        let request = archive.read::<HrRequest>(id)?;
        if let Some(request) = &request {
            request.validate()?;
            if request.id() != id || !Self::is_archivable(request) {
                return Err(invalid_data("Invalid archived HR request"));
            }
        }
        Ok(request)
    }

    fn is_archivable(request: &HrRequest) -> bool {
        request.status() != "pending"
            && !request.submission_pending()
            && !request.resolution_pending()
    }

    fn archive_completed(&self, requests: &mut Vec<HrRequest>) -> io::Result<()> {
        let archive = self.archive()?;
        let mut archived = BTreeSet::new();
        for request in requests
            .iter()
            .filter(|request| Self::is_archivable(request))
        {
            archive.write(request.id(), request)?;
            archived.insert(request.id().to_string());
        }
        if !archived.is_empty() {
            requests.retain(|request| !archived.contains(request.id()));
            self.save(requests)?;
        }
        Ok(())
    }

    fn recover_records(&self, requests: &mut [HrRequest]) -> io::Result<()> {
        let mut failure = None;

        for index in 0..requests.len() {
            if requests[index].submission_pending() {
                if let Err(error) = self.record_submission(&requests[index]) {
                    failure.get_or_insert(error);
                    continue;
                }
                requests[index].mark_submission_recorded();
                self.save(requests)?;
            }

            if requests[index].resolution_pending() {
                if let Err(error) = self.record_resolution(&requests[index]) {
                    failure.get_or_insert(error);
                    continue;
                }
                requests[index].mark_resolution_recorded();
                self.save(requests)?;
            }
        }

        failure.map_or(Ok(()), Err)
    }

    fn record_resolution(&self, request: &HrRequest) -> io::Result<()> {
        Experience::HrRequestResolved {
            date: request
                .resolved_at()
                .ok_or_else(|| invalid_data("Missing resolution date"))?
                .to_string(),
            request_id: request.id().to_string(),
            status: request.status().to_string(),
        }
        .record(&self.directory)?;
        Attention::notify(
            &self.directory,
            "human_resources",
            &format!("{}:{}", request.id(), request.status()),
        )
    }

    fn load(&self) -> io::Result<Vec<HrRequest>> {
        let directory = Directory::open(&self.directory)?;
        let path = RelativePath::new("hr-requests.json")?;

        if directory.entry_kind(&path)?.is_none() {
            return Ok(Vec::new());
        }

        let content = File::read_bounded(&directory, &path, MAXIMUM_STORAGE_BYTES)?;

        let requests: Vec<HrRequest> = serde_json::from_slice(&content).map_err(invalid_data)?;

        if requests.len() > MAXIMUM_REQUESTS {
            return Err(invalid_data("Too many HR requests"));
        }

        let mut ids = std::collections::BTreeSet::new();
        for request in &requests {
            request.validate()?;
            if !ids.insert(request.id()) {
                return Err(invalid_data("Duplicate HR request identifier"));
            }
        }

        Ok(requests)
    }

    fn save(&self, requests: &[HrRequest]) -> io::Result<()> {
        let directory = Directory::open(&self.directory)?;
        let path = RelativePath::new("hr-requests.json")?;

        let content = serde_json::to_vec_pretty(requests).map_err(invalid_data)?;

        if content.len() > MAXIMUM_STORAGE_BYTES {
            return Err(invalid_data("HR request storage limit exceeded"));
        }

        File::replace(&directory, &path, &content)?;
        #[cfg(unix)]
        bezotcorp_site_filesystem::Directory::sync(&self.directory)?;
        Ok(())
    }
}
