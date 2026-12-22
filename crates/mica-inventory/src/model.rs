// SPDX-License-Identifier: AGPL-3.0-only
// Provenance: original

//! The data a provider hands over. Ids are strings so no manager's numbering leaks into callers.
//! Weights are grams, lengths millimetres, temperatures degrees Celsius.

use serde::{Deserialize, Serialize};

/// An sRGB colour, `#RRGGBB`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Colour {
    pub hex: String,
    pub name: Option<String>,
}

impl Colour {
    /// `#RRGGBB` or `RRGGBB` (any case), as `[r, g, b]`; `None` for anything else.
    pub fn rgb(&self) -> Option<[u8; 3]> {
        let h = self.hex.strip_prefix('#').unwrap_or(&self.hex);
        if h.len() != 6 || !h.is_ascii() {
            return None;
        }
        let byte = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
        Some([byte(0)?, byte(2)?, byte(4)?])
    }
}

/// How a multi-colour filament's colours run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MultiColour {
    /// Side by side along the strand (a dual-colour silk).
    Coaxial,
    /// One after the other (a gradient).
    Longitudinal,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Range {
    pub min: f64,
    pub max: f64,
}

/// What a spool or its filament costs, as the manager has it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Cost {
    /// What this spool was bought for.
    pub spool_price: Option<f64>,
    /// The filament's list price (per spool of its default size).
    pub list_price: Option<f64>,
    /// ISO 4217 code when the manager says which currency.
    pub currency: Option<String>,
}

impl Cost {
    /// Price per kilogram of filament: from the spool's own price and the filament weight it
    /// came with when both are known, else `None` (Mica does not guess).
    pub fn per_kg(&self, net_weight_g: Option<f64>) -> Option<f64> {
        let price = self.spool_price?;
        let net = net_weight_g.filter(|g| *g > 0.0)?;
        Some(price / (net / 1000.0))
    }
}

/// One physical spool.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Spool {
    pub id: String,
    /// The manufacturer ("eSUN").
    pub vendor: String,
    /// The product or colour name ("Olive Green").
    pub name: String,
    /// "PLA", "PETG", …
    pub material: String,
    /// More specific kind when the manager has one ("basic", "silk").
    pub subtype: Option<String>,
    /// The main colour first; several for a multi-colour filament.
    pub colours: Vec<Colour>,
    pub multi: Option<MultiColour>,
    pub diameter_mm: Option<f64>,
    /// g/cm³.
    pub density: Option<f64>,
    /// Filament left on the spool, without the empty spool. `None` when the manager doesn't know.
    pub remaining_g: Option<f64>,
    /// Filament weight when new, without the empty spool, when known.
    pub net_weight_g: Option<f64>,
    pub cost: Cost,
    pub nozzle_c: Option<Range>,
    pub bed_c: Option<Range>,
    pub archived: bool,
    /// The manager's status key ("new", "opened", "empty", …), as it says it.
    pub status: Option<String>,
}

impl Spool {
    /// "eSUN Olive Green"
    pub fn title(&self) -> String {
        match (self.vendor.is_empty(), self.name.is_empty()) {
            (false, false) => format!("{} {}", self.vendor, self.name),
            (false, true) => self.vendor.clone(),
            _ => self.name.clone(),
        }
    }
}

/// Which spools to list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpoolQuery {
    pub include_archived: bool,
    /// Material type filter ("PLA"); empty means any.
    pub materials: Vec<String>,
    /// Free text (vendor, name, lot).
    pub search: Option<String>,
}

/// A printer in the manager, as the manager knows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrinterRef {
    pub id: String,
    pub name: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SlotKind {
    /// A tray of a multi-material unit (AMS, CFS).
    Tray,
    /// The external spool holder.
    External,
    /// The toolhead itself.
    Toolhead,
    Other,
}

/// A reference to the spool in a slot.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpoolRef {
    pub id: String,
    pub title: String,
    pub material: Option<String>,
    pub colour: Option<Colour>,
}

/// One filament slot of a printer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Slot {
    /// The manager's slot number; order follows it.
    pub number: i64,
    pub name: Option<String>,
    pub kind: SlotKind,
    pub active: bool,
    pub spool: Option<SpoolRef>,
}

/// Which filament of a slice goes to which slot: `result[i]` is the slot number for the
/// slicer's filament `i` (starting at 0), or `None` when the printer has no slot left for it.
pub type Mapping = Vec<Option<i64>>;

/// The default assignment FilaMan uses and Mica mirrors: filament `i` goes to the `i`-th active
/// slot ordered by slot number.
pub fn default_slot_map(slots: &[Slot], filaments: usize) -> Mapping {
    let mut active: Vec<i64> = slots
        .iter()
        .filter(|s| s.active)
        .map(|s| s.number)
        .collect();
    active.sort_unstable();
    (0..filaments).map(|i| active.get(i).copied()).collect()
}

/// What one filament of a print used.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FilamentUse {
    /// The slicer's filament number, from 0.
    pub index: usize,
    pub weight_g: Option<f64>,
    pub length_mm: Option<f64>,
    pub material: Option<String>,
    pub colour: Option<Colour>,
}

/// A print to record.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PrintJob {
    /// Name shown in the manager (the output file name, without folders and extension).
    pub name: String,
    pub printer: Option<PrinterRef>,
    /// "Mica Slicer"
    pub slicer: String,
    pub slicer_version: Option<String>,
    pub time_s: Option<u64>,
    pub filaments: Vec<FilamentUse>,
    /// Explicit filament → slot numbers; `None` lets the manager use its default.
    pub slot_map: Option<Vec<(usize, i64)>>,
}

/// Which spool the manager matched a filament of a job to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum JobMatch {
    Spool(SpoolRef),
    /// The printer has no slot for this filament.
    NoSlot,
    /// The slot has no spool loaded.
    SlotEmpty,
}

/// What the manager did with a job.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LoggedJob {
    pub id: String,
    /// True when the manager waits for the user to confirm the print before taking filament off a spool.
    pub needs_confirmation: bool,
    /// For each filament index, what the manager matched it to.
    pub matches: Vec<(usize, JobMatch)>,
}

/// What `test` learned.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProviderInfo {
    pub version: Option<String>,
    /// Permissions the key has, in the manager's words, when it says.
    pub permissions: Vec<String>,
    pub can_read_spools: bool,
    pub can_read_printers: bool,
    pub can_log_jobs: bool,
}
