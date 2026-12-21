use std::{io, path::{Path, PathBuf}};

use serde_json::{json, Value};

use bezotcorp_site_common::{invalid_data, today_yyyy_mm_dd};
use bezotcorp_site_filesystem::{Directory, File, RelativePath};

use crate::collaborators::{
    Attention, DirectoryLock, Experience, HrRequest,
};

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

        let entries = requests
            .iter()
            .rev()
            .skip(offset)
            .take(10)
            .map(HrRequest::summary)
            .collect::<Vec<_>>();

        Ok(json!({
            "count": requests.len(),
            "offset": offset,
            "requests": entries,
        }))
    }

    pub(crate) fn read(&self, id: &str) -> io::Result<Value> {
        let requests = self.load()?;

        requests
            .iter()
            .find(|request| request.id() == id)
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    "Unknown HR request",
                )
            })?
            .to_value()
    }

    pub(crate) fn request(
        &self,
        subject: &str,
        message: &str,
    ) -> io::Result<Value> {
        let _lock =
            DirectoryLock::human_resources(&self.directory)?;

        let mut requests = self.load()?;

        if let Some(previous) = requests.iter().rev().find(|request| {
            request.status() == "pending"
                && request.subject() == subject.trim()
                && request.message() == message.trim()
        }) {
            return previous.to_value();
        }

        if requests.len() >= MAXIMUM_REQUESTS {
            match requests.iter().position(|request| request.status() != "pending") {
                Some(index) => {
                    requests.remove(index);
                }
                None => {
                    return Err(io::Error::other(
                        "Pending HR request storage limit reached",
                    ));
                }
            }
        }

        let request = HrRequest::new(subject, message)?;
        let id = request.id().to_string();
        let subject = request.subject().to_string();

        requests.push(request);

        self.save(&requests)?;

        if let Err(error) = (Experience::HrRequestSubmitted {
            date: today_yyyy_mm_dd(),
            request_id: id,
            subject,
        })
        .record(&self.directory)
        {
            eprintln!("HR experience recording failed: {error}");
        }

        requests
            .last()
            .ok_or_else(|| io::Error::other("Missing HR request"))?
            .to_value()
    }

    pub(crate) fn resolve(
        &self,
        id: &str,
        status: &str,
        response: &str,
    ) -> io::Result<Value> {
        let _lock =
            DirectoryLock::human_resources(&self.directory)?;

        let mut requests = self.load()?;

        let request = requests
            .iter_mut()
            .find(|request| request.id() == id)
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    "Unknown HR request",
                )
            })?;

        request.resolve(status, response)?;

        let result = request.to_value()?;

        self.save(&requests)?;

        if let Err(error) = (Experience::HrRequestResolved {
            date: today_yyyy_mm_dd(),
            request_id: id.to_string(),
            status: status.to_string(),
        })
        .record(&self.directory)
        {
            eprintln!("HR experience recording failed: {error}");
        }

        if let Err(error) = Attention::notify(
            &self.directory,
            "human_resources",
            &format!("{id}:{status}"),
        ) {
            eprintln!("HR attention notification failed: {error}");
        }

        Ok(result)
    }

    fn load(&self) -> io::Result<Vec<HrRequest>> {
        let directory = Directory::open(&self.directory)?;
        let path = RelativePath::new("hr-requests.json")?;

        if directory.entry_kind(&path)?.is_none() {
            return Ok(Vec::new());
        }

        let content = File::read(&directory, &path)?;

        if content.len() > MAXIMUM_STORAGE_BYTES {
            return Err(invalid_data(
                "HR request storage limit exceeded",
            ));
        }

        let requests: Vec<HrRequest> =
            serde_json::from_slice(&content).map_err(invalid_data)?;

        if requests.len() > MAXIMUM_REQUESTS {
            return Err(invalid_data("Too many HR requests"));
        }

        for request in &requests {
            request.validate()?;
        }

        Ok(requests)
    }

    fn save(&self, requests: &[HrRequest]) -> io::Result<()> {
        let directory = Directory::open(&self.directory)?;
        let path = RelativePath::new("hr-requests.json")?;

        let content =
            serde_json::to_vec_pretty(requests).map_err(invalid_data)?;

        if content.len() > MAXIMUM_STORAGE_BYTES {
            return Err(invalid_data(
                "HR request storage limit exceeded",
            ));
        }

        File::replace(&directory, &path, &content)
            .map_err(io::Error::from)
    }
}
