// SPDX-License-Identifier: AGPL-3.0-only
// Provenance: original
// Source (original): Vellum's post-processing scripts at the CLI's and the app's delivery step; the trust gate for scripts a 3MF project carries.

//! Post-processing scripts for `vellum slice` (and, through `pub`, the app): which scripts may
//! run, and running them on the file Vellum just wrote. The runner itself is `vellum-postprocess`.
//!
//! Scripts from the user's own profiles or `--set` run. Scripts that only a 3MF project
//! carries (a project downloaded from the web can hold any command) are skipped unless the
//! user allows them: `--allow-project-scripts` here, an approval dialog in the app.

use std::path::{Path, PathBuf};
use vellum_core::{config::Config, threemf::RawConfig};
use vellum_profiles::project::ProjectSettings;

/// Whether the config's scripts are the ones a 3MF project embeds: `original` is the
/// project's raw settings when the slice used them, and the final scripts (after the user's
/// presets and `--set`) are exactly the project's. Scripts the user changed are the user's.
pub fn from_project(original: Option<&RawConfig>, config: &Config) -> bool {
    let scripts = vellum_postprocess::scripts(config);
    if scripts.is_empty() {
        return false;
    }
    original
        .and_then(ProjectSettings::parse)
        .is_some_and(|s| vellum_postprocess::scripts(&s.source(None).0) == scripts)
}

/// What `vellum slice` says when it skips a project's scripts.
pub fn skipped_warning(scripts: &[String]) -> String {
    format!(
        "warning: this project's post-processing scripts were not run: {}; \
         pass --allow-project-scripts to run them",
        scripts.join("; ")
    )
}

/// Runs the profile's scripts on the G-code file `out` the slice wrote, replacing it with the
/// processed file (under the name a script chose, if it chose one). Returns the final path.
/// The scripts' output goes to stderr with the other messages. When a script fails the
/// unprocessed file is removed, so a failed slice leaves no G-code that looks finished.
pub fn run_on_output(out: &Path, config: &Config) -> Result<PathBuf, String> {
    let job = vellum_postprocess::Job {
        src: out,
        make_copy: true,
        host: vellum_postprocess::HOST_FILE,
        output_name: out,
        config,
        cancel: None,
    };
    match vellum_postprocess::run(&job) {
        Ok(None) => Ok(out.to_path_buf()),
        Ok(Some(done)) => {
            for line in &done.log {
                eprintln!("{line}");
            }
            let target = done.output_name.clone();
            if let Err(e) = std::fs::rename(&done.path, &target) {
                done.finish();
                return Err(format!("{}: {e}", target.display()));
            }
            if target != out {
                let _ = std::fs::remove_file(out);
            }
            Ok(target)
        }
        Err(e) => {
            let _ = std::fs::remove_file(out);
            Err(e.to_string())
        }
    }
}
