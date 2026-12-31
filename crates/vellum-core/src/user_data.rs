// SPDX-License-Identifier: AGPL-3.0-only
// Provenance: original

//! Where Vellum finds the user's own data — its settings folder (preferences, profiles,
//! printers, library), crash logs, and other apps' data it reads (PrusaSlicer's and
//! OrcaSlicer's settings folders, vendor bundles, user presets) — and the guard that keeps
//! tests and test tools away from all of it.
//!
//! An **isolated** process never sees the real data: [`home`] is `None` (so nothing under the
//! home folder is found: PrusaSlicer's vendor bundle falls back to the pinned upstream copy,
//! no PrusaSlicer or OrcaSlicer user presets are imported, no last-used filament is
//! detected), [`config_dir`] is `VELLUM_CONFIG_DIR` or else a fresh folder of this process in
//! the temporary directory, and crash logs go to `VELLUM_CRASH_LOG_DIR` or the temporary
//! directory. A process is isolated when it is a Cargo test executable (every unit and
//! integration test, whatever `HOME` is), when `VELLUM_ISOLATED` is set (test harnesses pass
//! it to the Mica binaries they start), or after [`isolate`] (the screenshot tools and the
//! monkey test). Pointing `VELLUM_CONFIG_DIR` of an isolated process at the real settings
//! folder panics.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

static ISOLATED: AtomicBool = AtomicBool::new(false);

/// The environment variable that isolates a Mica process (any non-empty value).
pub const ISOLATED_VAR: &str = "VELLUM_ISOLATED";

/// From now on this process reads and writes none of the user's real data (see the module
/// documentation). Children it starts should get [`ISOLATED_VAR`] too.
pub fn isolate() {
    ISOLATED.store(true, Ordering::SeqCst);
}

/// Whether this process is kept away from the user's real data.
pub fn isolated() -> bool {
    static TEST_EXE: OnceLock<bool> = OnceLock::new();
    ISOLATED.load(Ordering::SeqCst)
        || vellum_env::var_os(ISOLATED_VAR).is_some_and(|v| !v.is_empty())
        || *TEST_EXE.get_or_init(|| std::env::current_exe().is_ok_and(|p| is_test_exe(&p)))
}

/// Cargo puts test (and bench) executables in `target/<profile>/deps` (since Cargo 1.100 in
/// `target/<profile>/build/<crate>/<hash>/out`), the binaries in `target/<profile>`:
/// `target/debug/deps/vellum_gui-0123abcd` is a test, `target/debug/vellum-gui` is not.
fn is_test_exe(path: &Path) -> bool {
    let dirs: Vec<_> = path
        .ancestors()
        .skip(1)
        .take(4)
        .map(Path::file_name)
        .collect();
    let is = |i: usize, name: &str| dirs.get(i).copied().flatten().is_some_and(|d| d == name);
    is(0, "deps") || (is(0, "out") && is(3, "build"))
}

/// The user's home folder; `None` in an isolated process.
pub fn home() -> Option<PathBuf> {
    if isolated() {
        return None;
    }
    real_home()
}

/// The home folder from the environment, isolated or not: `HOME`, and on Windows (where
/// `HOME` is normally not set) `USERPROFILE` first, as `std::env::home_dir` does there.
fn real_home() -> Option<PathBuf> {
    home_from(cfg!(windows), |name| std::env::var_os(name))
}

fn home_from(windows: bool, var: impl Fn(&str) -> Option<std::ffi::OsString>) -> Option<PathBuf> {
    let names: &[&str] = if windows {
        &["USERPROFILE", "HOME"]
    } else {
        &["HOME"]
    };
    names
        .iter()
        .find_map(|n| var(n).filter(|h| !h.is_empty()))
        .map(PathBuf::from)
}

/// A folder an environment variable names (`APPDATA`, `XDG_DATA_HOME`, …); `None` in an
/// isolated process.
pub fn var_dir(name: &str) -> Option<PathBuf> {
    if isolated() {
        return None;
    }
    std::env::var_os(name)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// The platform's folder for Vellum's settings under `home`.
fn default_config_dir(home: &Path) -> PathBuf {
    platform_dir(home, "Vellum", "vellum")
}

/// The folder Mica Slicer used before the rebrand; read once to import its data (see
/// [`import_legacy`]) and never written to.
fn legacy_config_dir(home: &Path) -> PathBuf {
    platform_dir(home, "Mica Slicer", "mica-slicer")
}

/// `<application data>/<mac_win>` on macOS and Windows, `<config home>/<unix>` elsewhere.
fn platform_dir(home: &Path, mac_win: &str, unix: &str) -> PathBuf {
    if cfg!(target_os = "macos") {
        home.join("Library/Application Support").join(mac_win)
    } else if cfg!(windows) {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.to_path_buf())
            .join(mac_win)
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".config"))
            .join(unix)
    }
}

/// The settings file inside the settings folder.
pub const SETTINGS_FILE: &str = "vellum.toml";
/// What Mica Slicer called it.
pub const LEGACY_SETTINGS_FILE: &str = "mica.toml";

/// Mica's settings folder: `VELLUM_CONFIG_DIR` if set, else the platform's application-support
/// folder (`~/Library/Application Support/Vellum` on macOS); in an isolated process,
/// else a folder of this process in the temporary directory.
///
/// # Panics
/// In an isolated process whose `VELLUM_CONFIG_DIR` is the real settings folder.
pub fn config_dir() -> PathBuf {
    if let Some(dir) = vellum_env::var_os("VELLUM_CONFIG_DIR").filter(|d| !d.is_empty()) {
        let dir = PathBuf::from(dir);
        if isolated() {
            guard(&dir);
        }
        adopt_legacy_settings_file(&dir);
        return dir;
    }
    if isolated() {
        static TEMP: OnceLock<PathBuf> = OnceLock::new();
        return TEMP
            .get_or_init(|| {
                let dir = std::env::temp_dir()
                    .join(format!("vellum-isolated-config-{}", std::process::id()));
                let _ = std::fs::remove_dir_all(&dir);
                dir
            })
            .clone();
    }
    let home = home().unwrap_or_default();
    let dir = default_config_dir(&home);
    static IMPORTED: OnceLock<()> = OnceLock::new();
    IMPORTED.get_or_init(|| match import_legacy(&legacy_config_dir(&home), &dir) {
        Ok(Import::Imported) => eprintln!(
            "Vellum copied your settings, printers and library from Mica Slicer's folder to {}. \
             The old folder is untouched.",
            dir.display()
        ),
        Ok(Import::NothingToImport) => {}
        Err(e) => eprintln!("Vellum could not import Mica Slicer's settings: {e}"),
    });
    adopt_legacy_settings_file(&dir);
    dir
}

/// What [`import_legacy`] did.
#[derive(Debug, PartialEq, Eq)]
pub enum Import {
    /// The old folder was copied into the new one.
    Imported,
    /// The new folder already exists, or there is no old folder.
    NothingToImport,
}

/// One-time import of Mica Slicer's settings folder: when `new` does not exist yet and
/// `legacy` does, copy everything into `new` (`mica.toml` becomes `vellum.toml`). The copy is
/// made in a sibling folder and renamed into place, so an interrupted import leaves no
/// half-filled `new` and is simply retried. `legacy` is never modified, so Mica Slicer keeps
/// working beside Vellum. Lock files, the MCP socket and symlinks are not copied.
pub fn import_legacy(legacy: &Path, new: &Path) -> std::io::Result<Import> {
    if new.exists() || !legacy.is_dir() {
        return Ok(Import::NothingToImport);
    }
    let parent = new.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent)?;
    let staging = parent.join(format!(
        ".{}.importing",
        new.file_name().and_then(|n| n.to_str()).unwrap_or("vellum")
    ));
    let _ = std::fs::remove_dir_all(&staging);
    let copied = copy_tree(legacy, &staging)
        .and_then(|()| rename_legacy_settings_file(&staging))
        .and_then(|()| std::fs::rename(&staging, new));
    if let Err(e) = copied {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(e);
    }
    Ok(Import::Imported)
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        let lossy = name.to_string_lossy();
        if lossy.ends_with(".lock") || lossy == "mcp.sock" {
            continue;
        }
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_tree(&entry.path(), &to.join(&name))?;
        } else if kind.is_file() {
            // `fs::copy` keeps the permissions (secrets.toml stays owner-only).
            std::fs::copy(entry.path(), to.join(&name))?;
        }
    }
    Ok(())
}

/// A folder with `mica.toml` but no `vellum.toml` (an imported or hand-picked
/// `VELLUM_CONFIG_DIR`, such as a Docker volume from Mica Slicer): copy the file under its
/// new name, once, leaving the old one for Mica Slicer.
fn adopt_legacy_settings_file(dir: &Path) {
    static DONE: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());
    let mut done = DONE.lock().unwrap_or_else(|e| e.into_inner());
    if done.iter().any(|d| d == dir) {
        return;
    }
    done.push(dir.to_path_buf());
    if let Err(e) = adopt_legacy_settings_file_in(dir) {
        eprintln!("Vellum could not copy {LEGACY_SETTINGS_FILE} to {SETTINGS_FILE}: {e}");
    }
}

/// In the import's staging folder (a private copy): `mica.toml` becomes `vellum.toml`.
fn rename_legacy_settings_file(dir: &Path) -> std::io::Result<()> {
    let (old, new) = (dir.join(LEGACY_SETTINGS_FILE), dir.join(SETTINGS_FILE));
    if old.is_file() && !new.exists() {
        std::fs::rename(old, new)?;
    }
    Ok(())
}

fn adopt_legacy_settings_file_in(dir: &Path) -> std::io::Result<()> {
    let (old, new) = (dir.join(LEGACY_SETTINGS_FILE), dir.join(SETTINGS_FILE));
    if old.is_file() && !new.exists() {
        std::fs::copy(old, new)?;
    }
    Ok(())
}

/// Panics when `dir` is the real settings folder (tests must never open it).
fn guard(dir: &Path) {
    let Some(real_home) = real_home() else {
        return;
    };
    let real = default_config_dir(&real_home);
    let same = |a: &Path, b: &Path| match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    };
    if same(dir, &real) {
        panic!(
            "a test (or test tool) opened the real Mica settings folder {}: set VELLUM_CONFIG_DIR to a temporary folder",
            real.display()
        );
    }
}

/// Where crash logs go: `VELLUM_CRASH_LOG_DIR`, else the platform's log folder (the temporary
/// directory in an isolated process).
pub fn crash_log_dir() -> PathBuf {
    if let Some(dir) = vellum_env::var_os("VELLUM_CRASH_LOG_DIR").filter(|d| !d.is_empty()) {
        return PathBuf::from(dir);
    }
    let Some(home) = home() else {
        return std::env::temp_dir().join("vellum-crash-logs");
    };
    if cfg!(target_os = "macos") {
        home.join("Library/Logs/Vellum")
    } else if cfg!(target_os = "windows") {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or(home)
            .join("Vellum/Logs")
    } else {
        home.join(".local/state/vellum/logs")
    }
}

/// The environment variable naming a folder of pinned upstream data (a checkout's `upstream/`)
/// for a binary that does not run from its checkout (the corpus runs a copy of the CLI).
pub const UPSTREAM_VAR: &str = "VELLUM_UPSTREAM_DIR";

/// The pinned upstream data (`upstream/`, see `upstream/UPSTREAM.lock`) that a development
/// build falls back to when no PrusaSlicer or OrcaSlicer is installed: `VELLUM_UPSTREAM_DIR` if
/// set, else the `upstream/` folder of the checkout this binary was built in, but only while
/// the binary runs from inside that checkout (`target/…`: tests, `cargo run`, the xtasks). A
/// packaged build (compiled with `VELLUM_PACKAGED` set, as `scripts/release.sh` does) and any
/// copy installed elsewhere never read the build machine's checkout.
pub fn upstream_dir() -> Option<PathBuf> {
    if let Some(dir) = vellum_env::var_os(UPSTREAM_VAR).filter(|d| !d.is_empty()) {
        return Some(PathBuf::from(dir));
    }
    static CHECKOUT: OnceLock<Option<PathBuf>> = OnceLock::new();
    CHECKOUT
        .get_or_init(|| {
            // Build-time switch of the packaged app; the old MICA_PACKAGED name is still accepted.
            if option_env!("VELLUM_PACKAGED")
                .or(option_env!("MICA_PACKAGED"))
                .is_some_and(|v| !v.is_empty())
            {
                return None;
            }
            let root = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .canonicalize()
                .ok()?;
            let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
            exe.starts_with(&root).then(|| root.join("upstream"))
        })
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_test_binary_finds_the_checkouts_upstream_folder() {
        // Test executables live in this checkout's target/ (VELLUM_UPSTREAM_DIR is never set by
        // the test harness).
        if vellum_env::var_os(UPSTREAM_VAR).is_none() {
            let dir = upstream_dir().expect("tests run from inside the checkout");
            assert!(dir.join("UPSTREAM.lock").is_file(), "{}", dir.display());
        }
    }

    #[test]
    fn tests_never_see_the_users_data() {
        assert!(isolated());
        assert_eq!(home(), None);
        assert_eq!(var_dir("HOME"), None);
        if vellum_env::var_os("VELLUM_CONFIG_DIR").is_none() {
            assert!(config_dir().starts_with(std::env::temp_dir()));
        }
        if vellum_env::var_os("VELLUM_CRASH_LOG_DIR").is_none() {
            assert!(crash_log_dir().starts_with(std::env::temp_dir()));
        }
        assert!(is_test_exe(Path::new(
            "/w/target/debug/deps/vellum_core-0123abcd"
        )));
        assert!(is_test_exe(Path::new(
            "/w/target/debug/build/vellum-core/0123abcd/out/vellum_core-0123abcd"
        )));
        assert!(!is_test_exe(Path::new("/w/target/debug/vellum-gui")));
    }

    #[test]
    fn windows_finds_the_home_folder_without_home() {
        use std::ffi::OsString;
        fn env<'a>(vars: &'a [(&str, &str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
            move |n| {
                vars.iter()
                    .find(|(k, _)| *k == n)
                    .map(|(_, v)| OsString::from(v))
            }
        }
        let profile = [("USERPROFILE", r"C:\Users\Zoë Ørsted")];
        assert_eq!(
            home_from(true, env(&profile)),
            Some(PathBuf::from(r"C:\Users\Zoë Ørsted"))
        );
        // USERPROFILE wins over an MSYS-style HOME; HOME only when it is all there is.
        let both = [("HOME", "/c/Users/zoe"), ("USERPROFILE", r"C:\Users\zoe")];
        assert_eq!(
            home_from(true, env(&both)),
            Some(PathBuf::from(r"C:\Users\zoe"))
        );
        assert_eq!(
            home_from(true, env(&[("HOME", r"D:\h")])),
            Some(PathBuf::from(r"D:\h"))
        );
        assert_eq!(home_from(true, env(&[("USERPROFILE", "")])), None);
        // Elsewhere only HOME counts.
        assert_eq!(home_from(false, env(&profile)), None);
        assert_eq!(
            home_from(false, env(&[("HOME", "/home/zoë ø")])),
            Some(PathBuf::from("/home/zoë ø"))
        );
    }

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("vellum-import-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_old_folder_is_copied_once_and_left_alone() {
        let root = scratch("copy");
        let (old, new) = (root.join("Mica Slicer"), root.join("Vellum"));
        std::fs::create_dir_all(old.join("library/nested")).unwrap();
        std::fs::write(old.join("mica.toml"), "[window]\nsidebar_width = 400.0\n").unwrap();
        std::fs::write(old.join("mica.toml.lock"), "").unwrap();
        std::fs::write(old.join("mcp.sock"), "").unwrap();
        std::fs::write(old.join("printers.toml"), "printers = []\n").unwrap();
        std::fs::write(old.join("library/nested/a.json"), "{}").unwrap();

        assert_eq!(import_legacy(&old, &new).unwrap(), Import::Imported);
        assert_eq!(
            std::fs::read_to_string(new.join("vellum.toml")).unwrap(),
            "[window]\nsidebar_width = 400.0\n"
        );
        assert!(
            !new.join("mica.toml").exists(),
            "the file is renamed, not duplicated"
        );
        assert!(new.join("printers.toml").is_file());
        assert!(new.join("library/nested/a.json").is_file());
        assert!(!new.join("mica.toml.lock").exists() && !new.join("mcp.sock").exists());
        assert!(
            old.join("mica.toml").is_file(),
            "Mica Slicer's folder is untouched"
        );
        assert!(!root.join(".Vellum.importing").exists());

        // A second launch (and edits made in Vellum meanwhile) never re-import.
        std::fs::write(new.join("vellum.toml"), "# edited in Vellum\n").unwrap();
        assert_eq!(import_legacy(&old, &new).unwrap(), Import::NothingToImport);
        assert_eq!(
            std::fs::read_to_string(new.join("vellum.toml")).unwrap(),
            "# edited in Vellum\n"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn nothing_is_imported_without_an_old_folder_or_over_a_new_one() {
        let root = scratch("none");
        let (old, new) = (root.join("Mica Slicer"), root.join("Vellum"));
        assert_eq!(import_legacy(&old, &new).unwrap(), Import::NothingToImport);
        assert!(!new.exists(), "no empty folder is created");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("mica.toml"), "x = 1\n").unwrap();
        std::fs::create_dir_all(&new).unwrap();
        assert_eq!(import_legacy(&old, &new).unwrap(), Import::NothingToImport);
        assert!(
            !new.join("vellum.toml").exists(),
            "an existing Vellum folder is not touched"
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn private_files_stay_private_and_symlinks_are_skipped() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let root = scratch("perm");
        let (old, new) = (root.join("mica-slicer"), root.join("vellum"));
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("secrets.toml"), "k = \"s\"\n").unwrap();
        std::fs::set_permissions(old.join("secrets.toml"), PermissionsExt::from_mode(0o600))
            .unwrap();
        symlink("/etc/hosts", old.join("link")).unwrap();
        import_legacy(&old, &new).unwrap();
        let mode = std::fs::metadata(new.join("secrets.toml"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
        assert!(!new.join("link").exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_folder_with_only_the_old_settings_file_gets_the_new_name() {
        let dir = scratch("adopt");
        std::fs::write(dir.join("mica.toml"), "a = 1\n").unwrap();
        adopt_legacy_settings_file_in(&dir).unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join("vellum.toml")).unwrap(),
            "a = 1\n"
        );
        // Never overwrites a Vellum file.
        std::fs::write(dir.join("vellum.toml"), "b = 2\n").unwrap();
        adopt_legacy_settings_file_in(&dir).unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join("vellum.toml")).unwrap(),
            "b = 2\n"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_real_settings_folder_panics_in_tests() {
        let Some(home) = real_home() else {
            return;
        };
        let real = default_config_dir(&home);
        assert!(std::panic::catch_unwind(|| guard(&real)).is_err());
        guard(&std::env::temp_dir().join("vellum-other"));
    }
}
