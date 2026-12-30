// SPDX-License-Identifier: AGPL-3.0-only
// Provenance: ported
// Source: prusaslicer@b028299c77 src/libslic3r/GCode/PostProcessor.cpp :: run_post_process_scripts (SLIC3R_PP_HOST, SLIC3R_PP_OUTPUT_NAME)
// Source: prusaslicer@b028299c77 src/libslic3r/Config.cpp :: ConfigBase::setenv_
// Changes: The variables are set on the child process only (never on Vellum's own environment); values Windows and POSIX cannot hold (a NUL) are skipped.

//! The environment a script sees: every config option as `SLIC3R_<KEY>`, plus where the
//! G-code is going.

use std::path::Path;
use vellum_core::config::{Config, serialize_value};

/// `SLIC3R_<KEY>=<value>` for every option of `config`, then `SLIC3R_PP_HOST` and
/// `SLIC3R_PP_OUTPUT_NAME`.
pub(crate) fn vars(config: &Config, host: &str, output_name: &Path) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = config
        .values()
        .map(|(key, value)| (key, serialize_value(value)))
        .chain(config.extras().map(|(k, v)| (k, v.to_string())))
        .filter(|(key, value)| !key.contains(['\0', '=']) && !value.contains('\0'))
        .map(|(key, value)| (format!("SLIC3R_{}", key.to_uppercase()), value))
        .collect();
    out.push(("SLIC3R_PP_HOST".into(), host.to_string()));
    out.push((
        "SLIC3R_PP_OUTPUT_NAME".into(),
        output_name.to_string_lossy().into_owned(),
    ));
    out
}
