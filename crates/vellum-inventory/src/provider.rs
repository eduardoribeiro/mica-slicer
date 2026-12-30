// SPDX-License-Identifier: AGPL-3.0-only
// Provenance: original

use crate::{Error, LoggedJob, PrintJob, PrinterRef, ProviderInfo, Slot, Spool, SpoolQuery};

/// A filament manager Vellum can read spools from and log prints to. Implementations block on
/// the network and are called from worker threads, never from the UI thread.
pub trait FilamentProvider: Send + Sync {
    /// The manager's name for the UI ("FilaMan", "Spoolman").
    fn name(&self) -> &str;

    /// Connection check: reachable, key accepted, version understood, which permissions the key
    /// has. Sends nothing that changes data.
    fn test(&self) -> Result<ProviderInfo, Error>;

    /// The spools matching `query`, every page followed. Archived spools only when asked for.
    fn list_spools(&self, query: &SpoolQuery) -> Result<Vec<Spool>, Error>;

    /// The printers the manager knows, so the user can say which one is theirs.
    /// [`Error::NotSupported`] for managers without printers.
    fn list_printers(&self) -> Result<Vec<PrinterRef>, Error>;

    /// The slots of one printer and the spool loaded in each, in the manager's order.
    /// [`Error::NotSupported`] for managers without printers.
    fn active_slots(&self, printer: &PrinterRef) -> Result<Vec<Slot>, Error>;

    /// Record what a print used. Managers that confirm jobs themselves (FilaMan) keep it open
    /// until the user confirms; the result says what happened.
    fn log_print_job(&self, job: &PrintJob) -> Result<LoggedJob, Error>;
}
