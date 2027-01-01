use std::{collections::BTreeMap, io};

use bezotcorp_common_graph::NodeId;
use bezotcorp_site_common::{CalendarDate, invalid_data};
use serde_json::Value;

use crate::direct_contact::governance::{
    case_event::CaseEvent, case_index::CaseIndex, disciplinary_case::DisciplinaryCase,
    regulation::Regulation,
};
use crate::direct_contact::{private_record_store::PrivateRecordStore, storage::Storage};

const MAXIMUM_REGULATION_BYTES: usize = 16 * 1024;
const MAXIMUM_CASE_BYTES: usize = 96 * 1024;

/// Independent durable records, with reconstructible in-memory indexes.
/// Each mutation publishes only one complete document under the service lock.
pub(crate) struct GovernanceData {
    regulation_store: PrivateRecordStore,
    case_store: PrivateRecordStore,
    regulations: BTreeMap<NodeId, BTreeMap<String, String>>,
    cases: BTreeMap<String, CaseIndex>,
}

impl GovernanceData {
    pub(crate) fn open(storage: &Storage) -> io::Result<Self> {
        let regulation_store = storage.record_store("regulations", MAXIMUM_REGULATION_BYTES)?;
        let case_store = storage.record_store("cases", MAXIMUM_CASE_BYTES)?;
        let mut data = Self {
            regulation_store,
            case_store,
            regulations: BTreeMap::new(),
            cases: BTreeMap::new(),
        };
        for id in data.regulation_store.ids()? {
            let version = data
                .regulation(&id)?
                .ok_or_else(|| invalid_data("Indexed regulation is missing"))?;
            let dates = data.regulations.entry(version.organization()).or_default();
            if dates
                .insert(version.effective_from().to_owned(), id)
                .is_some()
            {
                return Err(invalid_data("Duplicate regulation effective date"));
            }
        }
        for id in data.case_store.ids()? {
            let case = data.load_case(&id)?;
            data.cases.insert(id, CaseIndex::new(&case));
        }
        Ok(data)
    }

    pub(crate) fn cases(&self) -> &BTreeMap<String, CaseIndex> {
        &self.cases
    }

    pub(crate) fn list_regulations(
        &self,
        organization: NodeId,
        offset: usize,
        page_size: usize,
    ) -> io::Result<(usize, Vec<Value>)> {
        let Some(dates) = self.regulations.get(&organization) else {
            return Ok((0, Vec::new()));
        };
        let mut entries = Vec::new();
        for id in dates.values().rev().skip(offset).take(page_size) {
            let version = self
                .regulation(id)?
                .ok_or_else(|| invalid_data("Indexed regulation is missing"))?;
            entries.push(version.summary());
        }
        Ok((dates.len(), entries))
    }

    pub(crate) fn regulation(&self, id: &str) -> io::Result<Option<Regulation>> {
        let version: Option<Regulation> = self.regulation_store.read(id)?;
        if let Some(version) = &version {
            if version.id() != id {
                return Err(invalid_data("Regulation identifier mismatch"));
            }
            version.validate()?;
        }
        Ok(version)
    }

    pub(crate) fn case(&self, id: &str) -> io::Result<Option<DisciplinaryCase>> {
        if !self.cases.contains_key(id) {
            return Ok(None);
        }
        self.load_case(id).map(Some)
    }

    pub(crate) fn applicable(
        &self,
        organization: NodeId,
        date: &CalendarDate,
    ) -> io::Result<Option<Regulation>> {
        let Some(dates) = self.regulations.get(&organization) else {
            return Ok(None);
        };
        let Some((_, id)) = dates.range(..=date.as_str().to_owned()).next_back() else {
            return Ok(None);
        };
        self.regulation(id)?
            .ok_or_else(|| invalid_data("Applicable regulation is missing"))
            .map(Some)
    }

    pub(crate) fn add_regulation(&mut self, version: Regulation) -> io::Result<Value> {
        version.validate()?;
        if self
            .regulations
            .get(&version.organization())
            .and_then(|dates| dates.last_key_value())
            .is_some_and(|(date, _)| date.as_str() >= version.effective_from())
        {
            return Err(invalid_data(
                "Regulation dates must increase for each organization",
            ));
        }
        let value = version.summary();
        let regulations = &mut self.regulations;
        self.regulation_store
            .write(version.id(), &version, true, || {
                regulations
                    .entry(version.organization())
                    .or_default()
                    .insert(version.effective_from().to_owned(), version.id().to_owned());
            })?;
        Ok(value)
    }

    pub(crate) fn add_case(&mut self, case: DisciplinaryCase) -> io::Result<Value> {
        let value = case.summary(case.opened_by());
        self.persist_case(&case, true)?;
        Ok(value)
    }

    pub(crate) fn append(
        &mut self,
        mut case: DisciplinaryCase,
        actor: NodeId,
        expected_revision: usize,
        event: CaseEvent,
    ) -> io::Result<Value> {
        if case.revision() != expected_revision {
            return Err(invalid_data(
                "Case revision changed; read the current case before deciding",
            ));
        }
        case.append(event);
        let value = case.summary(actor);
        self.persist_case(&case, false)?;
        Ok(value)
    }

    pub(crate) fn acknowledge(
        &mut self,
        mut case: DisciplinaryCase,
        actor: NodeId,
        revision: usize,
    ) -> io::Result<Value> {
        case.acknowledge(actor, revision)?;
        let value = case.summary(actor);
        self.persist_case(&case, false)?;
        Ok(value)
    }

    fn load_case(&self, id: &str) -> io::Result<DisciplinaryCase> {
        let case: DisciplinaryCase = self
            .case_store
            .read(id)?
            .ok_or_else(|| invalid_data("Indexed case is missing"))?;
        if case.id() != id {
            return Err(invalid_data("Case identifier mismatch"));
        }
        self.validate_case(&case)?;
        Ok(case)
    }

    fn validate_case(&self, case: &DisciplinaryCase) -> io::Result<()> {
        let occurred = CalendarDate::parse(case.occurred_on())?;
        let version = self
            .applicable(case.organization(), &occurred)?
            .ok_or_else(|| invalid_data("No applicable regulation"))?;
        case.validate(&version)
    }

    fn persist_case(&mut self, case: &DisciplinaryCase, new: bool) -> io::Result<()> {
        self.validate_case(case)?;
        let index = CaseIndex::new(case);
        let cases = &mut self.cases;
        self.case_store.write(case.id(), case, new, || {
            cases.insert(case.id().to_owned(), index);
        })
    }
}
