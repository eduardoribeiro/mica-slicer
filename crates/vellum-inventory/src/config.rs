// SPDX-License-Identifier: AGPL-3.0-only
// Provenance: original

//! `inventory.toml` next to `printers.toml`: which filament manager Vellum uses, where it is, and
//! which of Vellum's printers is which printer in the manager. Like `printers.toml` it never holds
//! the API key: only a *reference* into Vellum's secret store (`keychain`), or the name of an
//! environment variable for CLI setups (`api_key_env`).

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const FILE_NAME: &str = "inventory.toml";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    FilaMan,
    Spoolman,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::FilaMan => "FilaMan",
            Kind::Spoolman => "Spoolman",
        }
    }
}

/// A Vellum printer (by its name in `printers.toml`) and the printer id the manager gave it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrinterLink {
    pub printer: String,
    pub remote_id: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub kind: Kind,
    /// Base address, `http://host:port` or `https://host`, no path.
    pub url: String,
    /// Reference into Vellum's secret store.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keychain: Option<String>,
    /// CLI: environment variable holding the key.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key_env: Option<String>,
    /// Never written; present so a hand-edited file with a key is refused with a clear message.
    #[serde(skip_serializing)]
    pub api_key: Option<String>,
    /// Send each export/upload to the manager as a print job.
    pub log_jobs: bool,
    /// Extra filament, in percent, the weight check allows for purge and prime.
    pub weight_margin_percent: f64,
    pub printers: Vec<PrinterLink>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            kind: Kind::FilaMan,
            url: String::new(),
            keychain: None,
            api_key_env: None,
            api_key: None,
            log_jobs: false,
            weight_margin_percent: 5.0,
            printers: Vec::new(),
        }
    }
}

#[derive(Default, Deserialize, Serialize)]
struct File {
    #[serde(default)]
    inventory: Option<Settings>,
}

impl Settings {
    /// The remote printer id linked to a Vellum printer.
    pub fn remote_printer(&self, mica_printer: &str) -> Option<&str> {
        self.printers
            .iter()
            .find(|p| p.printer == mica_printer)
            .map(|p| p.remote_id.as_str())
    }

    /// Checks everything that can be checked without the network.
    pub fn validate(&self) -> Result<(), String> {
        check_address(&self.url)?;
        if !(0.0..=50.0).contains(&self.weight_margin_percent) {
            return Err(format!(
                "{FILE_NAME}: the weight margin must be between 0 and 50 percent"
            ));
        }
        let mut seen = BTreeSet::new();
        for link in &self.printers {
            if !seen.insert(link.printer.as_str()) {
                return Err(format!(
                    "{FILE_NAME}: printer {} is linked twice",
                    link.printer
                ));
            }
            if link.remote_id.trim().is_empty() {
                return Err(format!(
                    "{FILE_NAME}: printer {} has no id in the manager",
                    link.printer
                ));
            }
        }
        Ok(())
    }

    /// The base address without a trailing slash.
    pub fn base_url(&self) -> &str {
        self.url.trim().trim_end_matches('/')
    }
}

/// The address of a filament manager: `http://host:port` or `https://host`, no path. Plain
/// `http://` is only accepted on the local network (localhost, a `.local` name, a private IP,
/// or a single-label name), because the API key travels with every request; anything reachable
/// over the internet needs `https://`.
pub fn check_address(url: &str) -> Result<(), String> {
    let url = url.trim();
    if url.is_empty() {
        return Err(format!(
            "{FILE_NAME}: the address of the filament manager is missing"
        ));
    }
    let (rest, secure) = if let Some(r) = url.strip_prefix("https://") {
        (r, true)
    } else if let Some(r) = url.strip_prefix("http://") {
        (r, false)
    } else {
        return Err(format!(
            "{FILE_NAME}: the address must start with http:// or https://"
        ));
    };
    if rest.is_empty() || rest.starts_with('/') {
        return Err(format!("{FILE_NAME}: the address has no host"));
    }
    if rest.contains(['?', '#', '@']) || rest.trim_end_matches('/').contains('/') {
        return Err(format!(
            "{FILE_NAME}: give only the address (http://host:port), without a path"
        ));
    }
    if !secure && !is_local_host(rest.split([':', '/']).next().unwrap_or("")) {
        return Err(format!(
            "{FILE_NAME}: use https:// for a filament manager outside your local network (the API key is sent with every request)"
        ));
    }
    Ok(())
}

/// A host on the local network or this machine, where plain HTTP is acceptable.
fn is_local_host(host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    host == "localhost"
        || host.ends_with(".local")
        || host.ends_with(".lan")
        || host.ends_with(".home")
        || !host.contains('.')
        || host.starts_with("127.")
        || host.starts_with("10.")
        || host.starts_with("192.168.")
        || host.starts_with("169.254.")
        || (host.starts_with("172.")
            && host
                .split('.')
                .nth(1)
                .and_then(|n| n.parse::<u8>().ok())
                .is_some_and(|n| (16..=31).contains(&n)))
}

/// Parses `inventory.toml`. An empty file means "no manager configured" (`Ok(None)`).
pub fn parse(text: &str) -> Result<Option<Settings>, String> {
    let file: File = toml::from_str(text).map_err(|_| {
        format!("{FILE_NAME} is not valid (expected an [inventory] table with kind and url)")
    })?;
    let Some(settings) = file.inventory else {
        return Ok(None);
    };
    if settings.api_key.is_some() {
        return Err(format!(
            "{FILE_NAME} has an inline api_key; Vellum never keeps secrets in this file. Remove it and enter the key in Settings."
        ));
    }
    settings.validate()?;
    Ok(Some(settings))
}

pub fn to_toml(settings: &Settings) -> String {
    let file = File {
        inventory: Some(settings.clone()),
    };
    format!(
        "# Vellum filament manager. The API key is NOT in this file: `keychain` names an item in\n\
         # Vellum's secret store, `api_key_env` an environment variable.\n\
         {}",
        toml::to_string(&file).expect("settings always serialize")
    )
}
