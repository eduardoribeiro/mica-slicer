// SPDX-License-Identifier: AGPL-3.0-only
// Provenance: original

//! Filament inventory: what spools the user owns, which are loaded in a printer, and a place to
//! record what a print used. Vellum talks to a filament manager (FilaMan first, Spoolman next)
//! through the [`FilamentProvider`] trait, so the slicer, the GUI and the CLI never name a
//! particular manager. A provider is plain data in, plain data out: no UI types, no secret
//! storage (callers hand over the API key), and no network use until a caller asks for it.
//!
//! This crate holds the shared types ([`Spool`], [`Slot`], [`PrintJob`]), the trait, typed
//! [`Error`]s, the `inventory.toml` settings ([`config`]) and a [`mock::Mock`] provider for tests.
//! Providers live in their own modules. See `docs/fork/phase-2-filament-provider.md`.

pub mod config;
mod error;
pub mod filaman;
pub mod mock;
mod model;
mod provider;
#[cfg(test)]
mod tests;

pub use error::Error;
pub use model::{
    Colour, Cost, FilamentUse, JobMatch, LoggedJob, Mapping, MultiColour, PrintJob, PrinterRef,
    ProviderInfo, Range, Slot, SlotKind, Spool, SpoolQuery, SpoolRef, default_slot_map,
};
pub use provider::FilamentProvider;
