// SPDX-License-Identifier: AGPL-3.0-only
// Provenance: original

//! The one place Vellum reads its own environment variables.
//!
//! Vellum's variables are named `VELLUM_*`. Before the rename to Vellum they were `MICA_*`, and people
//! have those set in scripts, shells and CI, so every `VELLUM_X` lookup also accepts `MICA_X` as a
//! **deprecated alias**: `VELLUM_X` wins when both are set, and the first use of an old name prints one
//! warning to standard error. Code never reads a `MICA_*` name directly.
//!
//! ```
//! // Looks at VELLUM_CONFIG_DIR, then MICA_CONFIG_DIR.
//! let dir = vellum_env::var_os("VELLUM_CONFIG_DIR");
//! # let _ = dir;
//! ```

use std::collections::HashSet;
use std::env::VarError;
use std::ffi::OsString;
use std::sync::{Mutex, OnceLock};

/// The prefix of Vellum's variables.
pub const PREFIX: &str = "VELLUM_";
/// The prefix the variables had before the rename, still accepted.
pub const LEGACY_PREFIX: &str = "MICA_";

/// The deprecated name of `name` (`VELLUM_X` → `MICA_X`), or `None` when `name` is not a Vellum variable.
pub fn legacy_name(name: &str) -> Option<String> {
    name.strip_prefix(PREFIX)
        .filter(|rest| !rest.is_empty())
        .map(|rest| format!("{LEGACY_PREFIX}{rest}"))
}

/// Looks `name` up with `get`, falling back to its deprecated `MICA_*` name.
/// Returns the value and whether the deprecated name supplied it. Pure, so it can be tested without
/// touching the real environment.
pub fn lookup<T>(name: &str, get: impl Fn(&str) -> Option<T>) -> (Option<T>, bool) {
    if let Some(v) = get(name) {
        return (Some(v), false);
    }
    match legacy_name(name).and_then(|old| get(&old)) {
        Some(v) => (Some(v), true),
        None => (None, false),
    }
}

/// Prints the deprecation notice for `name` the first time only.
fn warn_once(name: &str) {
    static SEEN: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    let seen = SEEN.get_or_init(|| Mutex::new(HashSet::new()));
    let first = seen
        .lock()
        .map(|mut s| s.insert(name.to_string()))
        .unwrap_or(false);
    if first && let Some(old) = legacy_name(name) {
        eprintln!("warning: the environment variable {old} is deprecated; use {name} instead");
    }
}

/// Like [`std::env::var_os`] for a `VELLUM_*` name, with the `MICA_*` alias.
pub fn var_os(name: &str) -> Option<OsString> {
    let (value, deprecated) = lookup(name, |n| std::env::var_os(n));
    if deprecated {
        warn_once(name);
    }
    value
}

/// Like [`std::env::var`] for a `VELLUM_*` name, with the `MICA_*` alias.
pub fn var(name: &str) -> Result<String, VarError> {
    match var_os(name) {
        Some(v) => v.into_string().map_err(VarError::NotUnicode),
        None => Err(VarError::NotPresent),
    }
}

/// True when the variable is set to a non-empty value (the usual meaning of "switched on").
pub fn is_set(name: &str) -> bool {
    var_os(name).is_some_and(|v| !v.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        let map: HashMap<&str, &str> = pairs.iter().copied().collect();
        move |n| map.get(n).map(|v| v.to_string())
    }

    #[test]
    fn the_new_name_is_read() {
        let (v, deprecated) = lookup("VELLUM_CONFIG_DIR", env(&[("VELLUM_CONFIG_DIR", "/new")]));
        assert_eq!((v.as_deref(), deprecated), (Some("/new"), false));
    }

    #[test]
    fn the_old_name_still_works_and_is_flagged() {
        let (v, deprecated) = lookup("VELLUM_CONFIG_DIR", env(&[("MICA_CONFIG_DIR", "/old")]));
        assert_eq!((v.as_deref(), deprecated), (Some("/old"), true));
    }

    #[test]
    fn the_new_name_wins_when_both_are_set() {
        let (v, deprecated) = lookup(
            "VELLUM_CONFIG_DIR",
            env(&[("MICA_CONFIG_DIR", "/old"), ("VELLUM_CONFIG_DIR", "/new")]),
        );
        assert_eq!((v.as_deref(), deprecated), (Some("/new"), false));
    }

    #[test]
    fn an_empty_new_value_still_counts_as_set() {
        let (v, deprecated) = lookup(
            "VELLUM_ISOLATED",
            env(&[("VELLUM_ISOLATED", ""), ("MICA_ISOLATED", "1")]),
        );
        assert_eq!((v.as_deref(), deprecated), (Some(""), false));
    }

    #[test]
    fn neither_set_is_none() {
        let (v, deprecated) = lookup("VELLUM_X", env(&[]));
        assert_eq!((v, deprecated), (None, false));
    }

    #[test]
    fn only_vellum_names_have_an_alias() {
        assert_eq!(
            legacy_name("VELLUM_PROFILE").as_deref(),
            Some("MICA_PROFILE")
        );
        assert_eq!(legacy_name("HOME"), None);
        assert_eq!(legacy_name("VELLUM_"), None);
        let (v, deprecated) = lookup("HOME", env(&[("MICA_HOME", "x")]));
        assert_eq!((v, deprecated), (None, false));
    }

    #[test]
    fn the_real_environment_reports_an_unset_name_as_not_present() {
        assert_eq!(
            var("VELLUM_SURELY_NOT_SET_FOR_THIS_TEST"),
            Err(VarError::NotPresent)
        );
        assert!(!is_set("VELLUM_SURELY_NOT_SET_FOR_THIS_TEST"));
    }
}
