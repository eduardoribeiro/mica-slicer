// SPDX-License-Identifier: AGPL-3.0-only
// Provenance: original

use std::fmt;

/// Why a provider call failed, in terms the UI can explain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The server could not be reached (wrong address, offline, timed out).
    Unreachable(String),
    /// The server answered but refused the key.
    Unauthorized,
    /// The key works but lacks a permission (named as the server calls it, e.g. `spools:read`).
    Forbidden(String),
    /// The server's version or answer is not one this provider understands.
    Incompatible(String),
    /// The answer was not what the API describes.
    BadData(String),
    /// This provider cannot do that (for example, Spoolman has no printers or slots).
    NotSupported(&'static str),
    /// Anything else, already worded for a person.
    Other(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Unreachable(why) => write!(f, "Can't reach the filament manager: {why}"),
            Error::Unauthorized => f.write_str(
                "The filament manager refused the API key. Check the key and try again.",
            ),
            Error::Forbidden(permission) => write!(
                f,
                "The API key is missing the {permission} permission. Add it in the filament manager's key settings."
            ),
            Error::Incompatible(why) => write!(f, "Unsupported filament manager version: {why}"),
            Error::BadData(why) => {
                write!(f, "The filament manager sent something unexpected: {why}")
            }
            Error::NotSupported(what) => write!(f, "This filament manager doesn't support {what}."),
            Error::Other(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for Error {}
