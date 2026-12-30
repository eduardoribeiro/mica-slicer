// SPDX-License-Identifier: AGPL-3.0-only
// Provenance: original

//! Post-processing scripts through `vellum slice`: a profile's scripts edit the written G-code
//! (and may rename it), a failing script leaves no G-code behind, and scripts a 3MF project
//! carries wait for `--allow-project-scripts`. The script is this test binary itself: `fixture`
//! does nothing in a normal run and acts as a script when a `mode=<kind>,<arg>` argument is
//! present (libtest takes the extra positional arguments as filters), so the test needs no
//! shell and runs the same on every platform.

use std::path::PathBuf;

#[test]
fn fixture() {
    use std::io::Write;
    let args: Vec<String> = std::env::args().collect();
    let Some(mode) = args.iter().find_map(|a| a.strip_prefix("mode=")) else {
        return;
    };
    let path = args.last().unwrap();
    let (kind, arg) = mode.split_once(',').unwrap_or((mode, ""));
    match kind {
        "append" => {
            let mut f = std::fs::OpenOptions::new().append(true).open(path).unwrap();
            writeln!(f, "{arg}").unwrap();
        }
        "rename" => std::fs::write(format!("{path}.output_name"), format!("{arg}\n")).unwrap(),
        "fail" => {
            eprintln!("boom");
            std::process::exit(3);
        }
        other => panic!("unknown fixture mode {other}"),
    }
}

/// The `post_process` value that runs the fixture in `mode`.
fn script(mode: &str) -> String {
    let exe = std::env::current_exe().unwrap();
    let exe = exe.to_string_lossy();
    let quoted = if cfg!(windows) {
        format!("\"{exe}\"")
    } else {
        format!("'{exe}'")
    };
    vellum_core::config::escape_strings(&[format!(
        "{quoted} --exact fixture --nocapture mode={mode}"
    )])
}

fn model() -> String {
    format!(
        "{}/../../tests/models/cube20.stl",
        env!("CARGO_MANIFEST_DIR")
    )
}

/// A fresh scratch folder.
fn dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mica-pp-cli-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// `vellum slice` with the default printer; `None` when the profiles are not on this machine.
fn slice(args: &[&str]) -> Option<Result<(), String>> {
    let all: Vec<String> = std::iter::once("slice")
        .chain(args.iter().copied())
        .map(String::from)
        .collect();
    vellum_testkit::require_profiles_for(&all).then(|| vellum_cli::run(&all))
}

#[test]
fn a_profile_script_edits_the_written_gcode() {
    let dir = dir("append");
    let out = dir.join("a.gcode");
    let Some(result) = slice(&[
        &model(),
        "--set",
        &format!("post_process={}", script("append,PP-RAN")),
        "-o",
        out.to_str().unwrap(),
    ]) else {
        return;
    };
    result.unwrap();
    let gcode = std::fs::read_to_string(&out).unwrap();
    assert!(
        gcode.ends_with("PP-RAN\n"),
        "{}",
        &gcode[gcode.len() - 80..]
    );
    assert!(!dir.join("a.gcode.pp").exists());
}

#[test]
fn a_script_can_rename_the_output() {
    let dir = dir("rename");
    let out = dir.join("a.gcode");
    let Some(result) = slice(&[
        &model(),
        "--set",
        &format!("post_process={}", script("rename,renamed.gcode")),
        "-o",
        out.to_str().unwrap(),
    ]) else {
        return;
    };
    result.unwrap();
    assert!(dir.join("renamed.gcode").is_file());
    assert!(!out.exists());
    assert!(!dir.join("a.gcode.pp").exists());
}

#[test]
fn a_failing_script_fails_the_slice_and_leaves_no_gcode() {
    let dir = dir("fail");
    let out = dir.join("a.gcode");
    let Some(result) = slice(&[
        &model(),
        "--set",
        &format!("post_process={}", script("fail")),
        "-o",
        out.to_str().unwrap(),
    ]) else {
        return;
    };
    let error = result.unwrap_err();
    assert!(
        error.contains("failed.\nError code: 3\nOutput:\nboom"),
        "{error}"
    );
    assert!(!out.exists());
    assert!(!dir.join("a.gcode.pp").exists());
}

#[test]
fn no_script_leaves_the_gcode_alone() {
    let dir = dir("none");
    let out = dir.join("a.gcode");
    let Some(result) = slice(&[&model(), "-o", out.to_str().unwrap()]) else {
        return;
    };
    result.unwrap();
    assert!(out.is_file());
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
}

/// A project saved with a script carries it; slicing the project skips it until
/// `--allow-project-scripts`, while the same script given with `--set` is the user's and runs.
#[test]
fn scripts_a_project_carries_wait_for_permission() {
    let dir = dir("project");
    let project = dir.join("p.3mf");
    let value = format!("post_process={}", script("append,PP-FROM-PROJECT"));
    let Some(result) = slice(&[
        &model(),
        "--set",
        &value,
        "--export-3mf",
        project.to_str().unwrap(),
    ]) else {
        return;
    };
    result.unwrap();
    let slice_project = |name: &str, extra: &[&str]| -> String {
        let out: PathBuf = dir.join(name);
        let mut args = vec![project.to_str().unwrap(), "-o", out.to_str().unwrap()];
        args.extend_from_slice(extra);
        slice(&args).unwrap().unwrap();
        std::fs::read_to_string(out).unwrap()
    };
    let marker = "PP-FROM-PROJECT\n";
    assert!(
        !slice_project("skipped.gcode", &[]).ends_with(marker),
        "a project's script ran without permission"
    );
    assert!(slice_project("allowed.gcode", &["--allow-project-scripts"]).ends_with(marker));
    // Given on the command line, the same script is the user's own.
    assert!(slice_project("own.gcode", &["--set", &value]).ends_with(marker));
}
