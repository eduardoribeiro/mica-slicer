// SPDX-License-Identifier: AGPL-3.0-only
// Provenance: original

//! An in-memory provider for tests (here and in the GUI and CLI): spools and slots you hand it,
//! jobs it records, failures you can switch on.

use crate::{
    Error, FilamentProvider, JobMatch, LoggedJob, PrintJob, PrinterRef, ProviderInfo, Slot, Spool,
    SpoolQuery, SpoolRef, default_slot_map,
};
use std::collections::BTreeMap;
use std::sync::Mutex;

#[derive(Default)]
pub struct Mock {
    pub spools: Vec<Spool>,
    /// Printer id → its slots.
    pub slots: BTreeMap<String, Vec<Slot>>,
    /// When set, every call fails with this error.
    pub fail: Option<Error>,
    jobs: Mutex<Vec<PrintJob>>,
}

impl Mock {
    pub fn with_spools(spools: Vec<Spool>) -> Self {
        Mock {
            spools,
            ..Mock::default()
        }
    }

    pub fn failing(error: Error) -> Self {
        Mock {
            fail: Some(error),
            ..Mock::default()
        }
    }

    /// The jobs `log_print_job` has received, oldest first.
    pub fn jobs(&self) -> Vec<PrintJob> {
        self.jobs.lock().expect("mock jobs").clone()
    }

    fn check(&self) -> Result<(), Error> {
        self.fail.clone().map_or(Ok(()), Err)
    }
}

impl FilamentProvider for Mock {
    fn name(&self) -> &str {
        "Mock"
    }

    fn test(&self) -> Result<ProviderInfo, Error> {
        self.check()?;
        Ok(ProviderInfo {
            version: Some("test".into()),
            permissions: vec![],
            can_read_spools: true,
            can_read_printers: true,
            can_log_jobs: true,
        })
    }

    fn list_spools(&self, query: &SpoolQuery) -> Result<Vec<Spool>, Error> {
        self.check()?;
        let needle = query.search.as_deref().map(str::to_lowercase);
        Ok(self
            .spools
            .iter()
            .filter(|s| query.include_archived || !s.archived)
            .filter(|s| {
                query.materials.is_empty()
                    || query
                        .materials
                        .iter()
                        .any(|m| m.eq_ignore_ascii_case(&s.material))
            })
            .filter(|s| {
                needle
                    .as_ref()
                    .is_none_or(|n| s.title().to_lowercase().contains(n.as_str()))
            })
            .cloned()
            .collect())
    }

    fn list_printers(&self) -> Result<Vec<PrinterRef>, Error> {
        self.check()?;
        Ok(self
            .slots
            .keys()
            .map(|id| PrinterRef {
                id: id.clone(),
                name: None,
            })
            .collect())
    }

    fn active_slots(&self, printer: &PrinterRef) -> Result<Vec<Slot>, Error> {
        self.check()?;
        self.slots
            .get(&printer.id)
            .cloned()
            .ok_or_else(|| Error::Other(format!("No printer {} in the mock", printer.id)))
    }

    fn log_print_job(&self, job: &PrintJob) -> Result<LoggedJob, Error> {
        self.check()?;
        let slots = job
            .printer
            .as_ref()
            .and_then(|p| self.slots.get(&p.id))
            .cloned()
            .unwrap_or_default();
        let default = default_slot_map(
            &slots,
            job.filaments.iter().map(|f| f.index + 1).max().unwrap_or(0),
        );
        let matches = job
            .filaments
            .iter()
            .map(|f| {
                let number = job
                    .slot_map
                    .as_ref()
                    .and_then(|m| m.iter().find(|(i, _)| *i == f.index).map(|(_, n)| *n))
                    .or_else(|| default.get(f.index).copied().flatten());
                let matched = match number.and_then(|n| slots.iter().find(|s| s.number == n)) {
                    None => JobMatch::NoSlot,
                    Some(slot) => slot
                        .spool
                        .clone()
                        .map_or(JobMatch::SlotEmpty, |s: SpoolRef| JobMatch::Spool(s)),
                };
                (f.index, matched)
            })
            .collect();
        let mut jobs = self.jobs.lock().expect("mock jobs");
        jobs.push(job.clone());
        Ok(LoggedJob {
            id: jobs.len().to_string(),
            needs_confirmation: true,
            matches,
        })
    }
}
