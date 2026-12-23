// SPDX-License-Identifier: AGPL-3.0-only
// Provenance: original

//! The filament manager in the app (FilaMan today): its address and key, connection test, and
//! "Sync spools", which mirrors the manager's spools into My filaments as entries linked to
//! their spool (`filament_library::SpoolLink`), with remaining weight and cost. Everything that
//! talks to the network runs on a worker thread and answers through a channel the UI polls;
//! nothing is contacted until the user presses Test or Sync.
//!
//! The pure parts ([`apply`]: spools into the library) are tested without a window.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use vellum_inventory::config::{self, Kind, Settings};
use vellum_inventory::filaman::{FilaMan, Timeouts};
use vellum_inventory::{Error, FilamentProvider, ProviderInfo, Spool, SpoolQuery};
use vellum_printers::secrets::{self, SecretStore};
use vellum_profiles::filament_library::{Library, MyFilament, SpoolLink};

/// Builds the provider for the current settings; tests swap in a mock.
pub type Factory = Arc<
    dyn Fn(&Settings, &dyn SecretStore) -> Result<Box<dyn FilamentProvider>, Error> + Send + Sync,
>;

/// What the settings area shows.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum Status {
    #[default]
    Idle,
    Working(&'static str),
    Ok(String),
    Failed(String),
}

/// A finished worker task.
pub enum Done {
    Tested(Result<ProviderInfo, Error>),
    Synced(Result<Vec<Spool>, Error>),
}

pub struct Inventory {
    /// The saved settings (the address and key reference); `url` empty when not set up.
    pub settings: Settings,
    path: Option<PathBuf>,
    pub secrets: Arc<dyn SecretStore>,
    factory: Factory,
    /// The address as typed.
    pub url_edit: String,
    /// The key as typed; cleared once saved (it is never shown again).
    pub key_edit: String,
    pub status: Status,
    rx: Mutex<Option<Receiver<Done>>>,
    /// A warning from reading `inventory.toml`.
    pub warning: Option<String>,
}

impl Inventory {
    /// `path` `None` never touches the disk (headless runs and tests).
    pub fn load(path: Option<PathBuf>, secrets: Arc<dyn SecretStore>) -> Self {
        let (settings, warning) = match path.as_ref().map(std::fs::read_to_string) {
            Some(Ok(text)) => match config::parse(&text) {
                Ok(s) => (s.unwrap_or_default(), None),
                Err(e) => (Settings::default(), Some(e)),
            },
            Some(Err(e)) if e.kind() != std::io::ErrorKind::NotFound => (
                Settings::default(),
                Some(format!("{}: {e}", config::FILE_NAME)),
            ),
            _ => (Settings::default(), None),
        };
        Inventory {
            url_edit: settings.url.clone(),
            settings,
            path,
            secrets,
            factory: Arc::new(default_factory),
            key_edit: String::new(),
            status: Status::Idle,
            rx: Mutex::new(None),
            warning,
        }
    }

    pub fn path_for(prefs: &std::path::Path) -> PathBuf {
        prefs.with_file_name(config::FILE_NAME)
    }

    #[cfg(test)]
    pub fn with_factory(mut self, factory: Factory) -> Self {
        self.factory = factory;
        self
    }

    /// A manager is set up (an address and somewhere the key is kept).
    pub fn configured(&self) -> bool {
        !self.settings.url.trim().is_empty()
            && (self.settings.keychain.is_some() || self.settings.api_key_env.is_some())
    }

    pub fn busy(&self) -> bool {
        matches!(self.status, Status::Working(_))
    }

    /// Saves what was typed: the address into `inventory.toml`, a new key into the secret store.
    pub fn save(&mut self) -> Result<(), String> {
        let mut next = self.settings.clone();
        next.url = self.url_edit.trim().trim_end_matches('/').to_string();
        next.kind = Kind::FilaMan;
        next.validate()?;
        let key = self.key_edit.trim().to_string();
        if !key.is_empty() {
            if !self.secrets.available() {
                return Err(format!(
                    "The API key can't be kept safely on this system ({} is not available).",
                    self.secrets.label()
                ));
            }
            let reference = next.keychain.clone().unwrap_or_else(secrets::new_reference);
            self.secrets.set(&reference, &key)?;
            next.keychain = Some(reference);
        } else if next.keychain.is_none() && next.api_key_env.is_none() {
            return Err("Enter the API key from the filament manager.".into());
        }
        if let Some(path) = &self.path {
            vellum_core::shared_file::locked(path, || {
                vellum_core::shared_file::write_text(path, &config::to_toml(&next))
            })?;
        }
        self.settings = next;
        self.key_edit.clear();
        Ok(())
    }

    /// Forgets the manager: the key leaves the secret store and the settings are emptied.
    pub fn disconnect(&mut self) -> Result<(), String> {
        if let Some(reference) = self.settings.keychain.clone() {
            self.secrets.delete(&reference)?;
        }
        self.settings = Settings::default();
        self.url_edit.clear();
        self.key_edit.clear();
        self.status = Status::Idle;
        if let Some(path) = &self.path {
            vellum_core::shared_file::locked(path, || {
                vellum_core::shared_file::write_text(path, &config::to_toml(&self.settings))
            })?;
        }
        Ok(())
    }

    /// Checks the connection on a worker thread.
    pub fn start_test(&mut self, repaint: impl Fn() + Send + 'static) {
        self.start("Testing the connection…", repaint, |p| {
            Done::Tested(p.test())
        });
    }

    /// Reads every spool on a worker thread.
    pub fn start_sync(&mut self, repaint: impl Fn() + Send + 'static) {
        self.start("Reading spools…", repaint, |p| {
            Done::Synced(p.list_spools(&SpoolQuery::default()))
        });
    }

    fn start(
        &mut self,
        what: &'static str,
        repaint: impl Fn() + Send + 'static,
        task: impl FnOnce(&dyn FilamentProvider) -> Done + Send + 'static,
    ) {
        if self.busy() {
            return;
        }
        let (tx, rx) = channel();
        let settings = self.settings.clone();
        let factory = self.factory.clone();
        let secrets = self.secrets.clone();
        self.status = Status::Working(what);
        *self.rx.lock().expect("inventory channel") = Some(rx);
        std::thread::spawn(move || {
            let done = match factory(&settings, secrets.as_ref()) {
                Ok(provider) => task(provider.as_ref()),
                Err(e) => Done::Tested(Err(e)),
            };
            let _ = tx.send(done);
            repaint();
        });
    }

    /// A finished task, if there is one (call every frame while busy).
    pub fn poll(&mut self) -> Option<Done> {
        let guard = self.rx.lock().expect("inventory channel");
        let done = guard.as_ref()?.try_recv().ok()?;
        drop(guard);
        *self.rx.lock().expect("inventory channel") = None;
        Some(done)
    }
}

fn default_factory(
    settings: &Settings,
    secrets: &dyn SecretStore,
) -> Result<Box<dyn FilamentProvider>, Error> {
    let key = match (&settings.keychain, &settings.api_key_env) {
        (Some(reference), _) => secrets
            .get(reference)
            .map_err(Error::Other)?
            .ok_or(Error::Unauthorized)?,
        (None, Some(var)) => std::env::var(var).map_err(|_| Error::Unauthorized)?,
        (None, None) => return Err(Error::Unauthorized),
    };
    Ok(Box::new(FilaMan::new(
        &settings.url,
        &key,
        Timeouts::default(),
    )?))
}

/// What a sync changed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub added: usize,
    pub updated: usize,
    /// Linked entries whose spool is no longer in the manager (kept, marked).
    pub gone: usize,
    /// Ids of the entries created, for the caller to suggest profiles for.
    pub new_ids: Vec<String>,
}

impl Report {
    pub fn summary(&self) -> String {
        let mut parts = vec![
            format!("{} new", self.added),
            format!("{} updated", self.updated),
        ];
        if self.gone > 0 {
            parts.push(format!("{} no longer there", self.gone));
        }
        format!("Synced: {}", parts.join(", "))
    }
}

/// Mirrors `spools` into `library` as entries linked to their spool. New spools become new
/// entries; known ones get the manager's fields refreshed (brand, name, material, colours,
/// density, weight, cost) and keep everything the user set (profile, TD, finish, notes, last used).
/// Linked entries whose spool is not in `spools` are marked gone, never deleted. Archived spools
/// count as gone.
pub fn apply(library: &mut Library, provider: &str, spools: &[Spool], now: u64) -> Report {
    let mut report = Report::default();
    let mut seen = std::collections::HashSet::new();
    for spool in spools.iter().filter(|s| !s.archived) {
        seen.insert(spool.id.clone());
        let link = link_of(provider, spool, now);
        let existing = library.list.iter_mut().find(|f| {
            f.spool
                .as_ref()
                .is_some_and(|s| s.provider == provider && s.id == spool.id)
        });
        match existing {
            Some(f) => {
                let fresh = filament_of(spool);
                f.brand = fresh.brand;
                f.name = fresh.name;
                f.material = fresh.material;
                f.colours = fresh.colours;
                f.multi = fresh.multi;
                if fresh.density.is_some() {
                    f.density = fresh.density;
                }
                f.spool = Some(link);
                report.updated += 1;
            }
            None => {
                let mut f = filament_of(spool);
                f.spool = Some(link);
                report.new_ids.push(library.add(f));
                report.added += 1;
            }
        }
    }
    for f in &mut library.list {
        if let Some(link) = &mut f.spool
            && link.provider == provider
            && !seen.contains(&link.id)
            && !link.gone
        {
            link.gone = true;
            report.gone += 1;
        }
    }
    report
}

fn link_of(provider: &str, spool: &Spool, now: u64) -> SpoolLink {
    SpoolLink {
        provider: provider.to_string(),
        id: spool.id.clone(),
        remaining_g: spool.remaining_g.map(|g| g as f32),
        net_g: spool.net_weight_g.map(|g| g as f32),
        price_per_kg: spool.cost.per_kg(spool.net_weight_g).map(|p| p as f32),
        currency: spool.cost.currency.clone(),
        status: spool.status.clone(),
        synced: now,
        gone: false,
    }
}

/// The library entry a spool becomes (without a profile: the caller suggests one).
fn filament_of(spool: &Spool) -> MyFilament {
    // "PLA Basic Light Grey" is a PLA already; the entry's title adds the material itself.
    let name = {
        let n = spool.name.trim();
        let m = spool.material.trim();
        match n.get(..m.len()) {
            Some(head)
                if !m.is_empty()
                    && head.eq_ignore_ascii_case(m)
                    && n[m.len()..].starts_with(char::is_whitespace) =>
            {
                n[m.len()..].trim_start().to_string()
            }
            _ => n.to_string(),
        }
    };
    MyFilament {
        brand: spool.vendor.clone(),
        name,
        material: spool.material.clone(),
        colours: spool.colours.iter().map(|c| c.hex.clone()).collect(),
        multi: spool.multi.map(|m| match m {
            vellum_inventory::MultiColour::Coaxial => "coaxial".to_string(),
            vellum_inventory::MultiColour::Longitudinal => "longitudinal".to_string(),
        }),
        density: spool.density.map(|d| d as f32),
        ..MyFilament::default()
    }
}

/// "932 g left" / "unknown weight" for a linked entry, for lists and the details header.
pub fn weight_text(link: &SpoolLink) -> String {
    if link.gone {
        return "no longer in the manager".into();
    }
    match (link.remaining_g, link.net_g) {
        (Some(r), Some(n)) if n > 0. => format!("{} g of {} g left", r.round(), n.round()),
        (Some(r), _) => format!("{} g left", r.round()),
        _ => "weight unknown".into(),
    }
}

#[cfg(test)]
mod tests;
