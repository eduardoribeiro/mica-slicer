// SPDX-License-Identifier: AGPL-3.0-only
// Provenance: original

//! Scripts here are this test binary itself: `fixture` below does nothing in a normal run, and
//! acts as a script when a `mode=<kind>,<arg>` argument is present (libtest treats the extra
//! positional arguments as test filters, so the mode and the G-code path the runner appends
//! reach it unharmed). The same tests therefore run on macOS, Linux and Windows.

use super::*;
use crate::command::{shell_line, split_windows};
use std::sync::atomic::AtomicUsize;
use std::time::Instant;

/// The script. Does nothing unless a `mode=` argument asks for something.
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
        "delete" => std::fs::remove_file(path).unwrap(),
        "say" => println!("{arg}"),
        "sleep" => loop {
            std::thread::sleep(Duration::from_millis(50));
        },
        "dump-env" => {
            let text: String = std::env::vars()
                .filter(|(k, _)| k.starts_with("SLIC3R_"))
                .map(|(k, v)| format!("{k}={v}\n"))
                .collect();
            std::fs::write(arg, text).unwrap();
        }
        other => panic!("unknown fixture mode {other}"),
    }
}

/// A script line that runs the fixture in `mode`.
fn script(mode: &str) -> String {
    let exe = std::env::current_exe().unwrap();
    let exe = exe.to_string_lossy();
    let quoted = if cfg!(windows) {
        format!("\"{exe}\"")
    } else {
        format!("'{exe}'")
    };
    format!("{quoted} --exact tests::fixture --nocapture mode={mode}")
}

fn config(scripts: &[String]) -> Config {
    let mut c = Config::defaults();
    c.set_raw(
        "post_process",
        &vellum_core::config::escape_strings(scripts),
    )
    .unwrap();
    c
}

/// A fresh folder with `print.gcode` ("; start\n") in it.
fn workdir() -> (PathBuf, PathBuf) {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "mica-pp-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let gcode = dir.join("print.gcode");
    std::fs::write(&gcode, "; start\n").unwrap();
    (dir, gcode)
}

fn job<'a>(src: &'a Path, output: &'a Path, config: &'a Config, make_copy: bool) -> Job<'a> {
    Job {
        src,
        make_copy,
        host: HOST_FILE,
        output_name: output,
        config,
        cancel: None,
    }
}

#[test]
fn backslashes_in_a_script_path_survive_the_config() {
    let line = r#""D:\a\mica-slicer\target\fast\x.exe" --exact fixture"#;
    assert_eq!(scripts(&config(&[line.into()])), [line]);
}

#[test]
fn scripts_are_split_at_line_breaks_trimmed_and_blank_lines_dropped() {
    let c = config(&["  a.py  \r\n\n  b.sh --x ".into(), "".into(), "c".into()]);
    assert_eq!(scripts(&c), ["a.py", "b.sh --x", "c"]);
    assert!(scripts(&Config::defaults()).is_empty());
    assert!(scripts(&config(&["   ".into()])).is_empty());
}

#[test]
fn a_fingerprint_changes_with_any_change_to_the_commands() {
    let a = fingerprint(&["ab".into(), "c".into()]);
    assert_eq!(a, fingerprint(&["ab".into(), "c".into()]));
    assert_eq!(a.len(), 64);
    assert_ne!(a, fingerprint(&["a".into(), "bc".into()]));
    assert_ne!(a, fingerprint(&["c".into(), "ab".into()]));
    assert_ne!(a, fingerprint(&["ab".into()]));
}

#[test]
fn the_gcode_path_is_single_quoted_for_the_shell() {
    assert_eq!(
        shell_line("python3 x.py", Path::new("/tmp/a b/it's.gcode")),
        "python3 x.py '/tmp/a b/it'\\''s.gcode'"
    );
}

#[test]
fn windows_command_lines_split_like_commandlinetoargvw() {
    let split = |s| split_windows(s).unwrap();
    assert_eq!(split("a b  c"), ["a", "b", "c"]);
    // The program name: up to the closing quote, backslashes literal.
    assert_eq!(
        split(r#""C:\Program Files\x.exe" -v"#),
        [r"C:\Program Files\x.exe", "-v"]
    );
    assert_eq!(split(r"C:\tools\x.exe y"), [r"C:\tools\x.exe", "y"]);
    // Backslashes and quotes in the arguments.
    assert_eq!(split(r#"p "a b" c\d"#), ["p", "a b", r"c\d"]);
    assert_eq!(split(r#"p a\"b"#), ["p", r#"a"b"#]);
    assert_eq!(split(r#"p a\\"b c""#), ["p", r"a\b c"]);
    assert_eq!(split(r#"p "a""b""#), ["p", r#"a"b"#]);
    assert_eq!(split(r"p \\server\share"), ["p", r"\\server\share"]);
    assert_eq!(split("p"), ["p"]);
    assert_eq!(split_windows("   "), None);
}

#[test]
fn every_option_reaches_the_script_as_slic3r_and_the_destination_with_it() {
    let mut c = config(&["x".into()]);
    c.set_raw("layer_height", "0.15").unwrap();
    let vars = env::vars(&c, "PrusaLink", Path::new("out/a.gcode"));
    let get = |k: &str| vars.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
    assert_eq!(get("SLIC3R_LAYER_HEIGHT"), Some("0.15"));
    assert_eq!(get("SLIC3R_PP_HOST"), Some("PrusaLink"));
    assert_eq!(
        get("SLIC3R_PP_OUTPUT_NAME"),
        Some(Path::new("out/a.gcode").to_str().unwrap())
    );
    assert!(
        vars.iter()
            .all(|(k, v)| !k.contains('\0') && !v.contains('\0'))
    );
}

#[test]
fn a_profile_without_scripts_is_left_alone() {
    let (dir, gcode) = workdir();
    let c = Config::defaults();
    assert!(run(&job(&gcode, &gcode, &c, true)).unwrap().is_none());
    assert_eq!(std::fs::read_to_string(&gcode).unwrap(), "; start\n");
    assert!(!dir.join("print.gcode.pp").exists());
}

#[test]
fn scripts_edit_a_working_copy_in_order_and_leave_the_source() {
    let (dir, gcode) = workdir();
    let c = config(&[format!(
        "{}\n{}",
        script("append,first"),
        script("append,second")
    )]);
    let done = run(&job(&gcode, &gcode, &c, true)).unwrap().unwrap();
    assert!(done.copied);
    assert_eq!(done.path, dir.join("print.gcode.pp"));
    assert_eq!(
        std::fs::read_to_string(&done.path).unwrap(),
        "; start\nfirst\nsecond\n"
    );
    assert_eq!(std::fs::read_to_string(&gcode).unwrap(), "; start\n");
    assert_eq!(done.output_name, gcode);
    let path = done.path.clone();
    done.finish();
    assert!(!path.exists());
}

#[test]
fn without_a_copy_the_file_itself_is_edited() {
    let (_dir, gcode) = workdir();
    let c = config(&[script("append,x")]);
    let done = run(&job(&gcode, &gcode, &c, false)).unwrap().unwrap();
    assert_eq!(done.path, gcode);
    done.finish();
    assert_eq!(std::fs::read_to_string(&gcode).unwrap(), "; start\nx\n");
}

#[test]
fn a_script_can_name_the_output_next_to_it_or_by_absolute_path() {
    let (dir, gcode) = workdir();
    let wanted = dir.join("final.gcode");
    let c = config(&[script("rename,renamed.gcode")]);
    let done = run(&job(&gcode, &wanted, &c, true)).unwrap().unwrap();
    assert_eq!(done.output_name, dir.join("renamed.gcode"));
    assert!(!dir.join("print.gcode.pp.output_name").exists());
    done.finish();

    let absolute = dir.join("abs.gcode");
    let c = config(&[script(&format!("rename,{}", absolute.display()))]);
    let done = run(&job(&gcode, &wanted, &c, true)).unwrap().unwrap();
    assert_eq!(done.output_name, absolute);
    done.finish();
}

#[test]
fn a_new_output_name_in_a_missing_folder_or_a_relative_path_is_refused() {
    let (dir, gcode) = workdir();
    let wanted = dir.join("final.gcode");
    for request in [
        dir.join("nowhere").join("a.gcode").display().to_string(),
        "sub/a.gcode".to_string(),
    ] {
        let c = config(&[script(&format!("rename,{request}"))]);
        let e = run(&job(&gcode, &wanted, &c, true)).unwrap_err();
        assert!(matches!(e, Error::OutputName { .. }), "{e}");
        assert!(!dir.join("print.gcode.pp").exists());
        assert!(!dir.join("print.gcode.pp.output_name").exists());
    }
}

#[test]
fn an_upload_takes_the_requested_name_as_it_is() {
    let (_dir, gcode) = workdir();
    let c = config(&[script("rename,remote_name.gcode")]);
    let mut j = job(&gcode, Path::new("a.gcode"), &c, false);
    j.host = "PrusaLink";
    let done = run(&j).unwrap().unwrap();
    assert_eq!(done.output_name, Path::new("remote_name.gcode"));
}

#[test]
fn a_stale_output_name_file_does_not_rename_this_output() {
    let (dir, gcode) = workdir();
    std::fs::write(dir.join("print.gcode.pp.output_name"), "stale.gcode\n").unwrap();
    let wanted = dir.join("final.gcode");
    let c = config(&[script("append,x")]);
    let done = run(&job(&gcode, &wanted, &c, true)).unwrap().unwrap();
    assert_eq!(done.output_name, wanted);
    assert!(!dir.join("print.gcode.pp.output_name").exists());
}

#[test]
fn a_failing_script_stops_the_delivery_with_its_code_and_stderr() {
    let (dir, gcode) = workdir();
    let c = config(&[format!("{}\n{}", script("fail"), script("append,never"))]);
    let e = run(&job(&gcode, &gcode, &c, true)).unwrap_err();
    let text = e.to_string();
    assert!(matches!(e, Error::Failed { code: Some(3), .. }), "{text}");
    assert!(
        text.contains("failed.\nError code: 3\nOutput:\nboom"),
        "{text}"
    );
    assert!(!dir.join("print.gcode.pp").exists());
    assert_eq!(std::fs::read_to_string(&gcode).unwrap(), "; start\n");
}

#[test]
fn a_script_that_deletes_the_file_is_told_to_edit_in_place() {
    let (dir, gcode) = workdir();
    let c = config(&[script("delete")]);
    let e = run(&job(&gcode, &gcode, &c, true)).unwrap_err();
    assert!(matches!(e, Error::Deleted { .. }), "{e}");
    assert!(e.to_string().contains("expected to change the G-code file"));
    assert!(!dir.join("print.gcode.pp").exists());
}

#[test]
fn a_missing_program_is_an_error_not_a_pass() {
    let (_dir, gcode) = workdir();
    let c = config(&["definitely-not-a-program-mica".into()]);
    let e = run(&job(&gcode, &gcode, &c, true)).unwrap_err();
    // Through a shell the failure is its exit code (127); without one, a spawn error.
    assert!(
        matches!(e, Error::Failed { .. } | Error::Spawn { .. }),
        "{e}"
    );
}

#[test]
fn a_missing_gcode_file_is_reported() {
    let (dir, _) = workdir();
    let c = config(&[script("append,x")]);
    let gone = dir.join("absent.gcode");
    let e = run(&job(&gone, &gone, &c, false)).unwrap_err();
    assert!(matches!(e, Error::Missing), "{e}");
}

#[test]
fn what_a_script_prints_goes_to_the_log() {
    let (_dir, gcode) = workdir();
    let c = config(&[script("say,hello-from-the-script")]);
    let done = run(&job(&gcode, &gcode, &c, true)).unwrap().unwrap();
    assert!(done.log.iter().any(|l| l.contains("hello-from-the-script")));
    done.finish();
}

#[test]
fn the_script_sees_the_host_the_output_name_and_the_options() {
    let (dir, gcode) = workdir();
    let dump = dir.join("env.txt");
    let c = config(&[script(&format!("dump-env,{}", dump.display()))]);
    let wanted = dir.join("final.gcode");
    let mut j = job(&gcode, &wanted, &c, true);
    j.host = "OctoPrint";
    run(&j).unwrap().unwrap().finish();
    let text = std::fs::read_to_string(&dump).unwrap();
    assert!(text.contains("SLIC3R_PP_HOST=OctoPrint\n"), "{text}");
    assert!(
        text.contains(&format!("SLIC3R_PP_OUTPUT_NAME={}\n", wanted.display())),
        "{text}"
    );
    assert!(text.contains("SLIC3R_LAYER_HEIGHT="), "{text}");
}

#[test]
fn canceling_kills_a_running_script() {
    let (dir, gcode) = workdir();
    let c = config(&[script("sleep")]);
    let cancel = AtomicBool::new(false);
    let mut j = job(&gcode, &gcode, &c, true);
    j.cancel = Some(&cancel);
    let started = Instant::now();
    let e = std::thread::scope(|scope| {
        let handle = scope.spawn(|| run(&j));
        std::thread::sleep(Duration::from_millis(400));
        cancel.store(true, Ordering::Relaxed);
        handle.join().unwrap().unwrap_err()
    });
    assert!(matches!(e, Error::Cancelled), "{e}");
    assert!(started.elapsed() < Duration::from_secs(20));
    assert!(!dir.join("print.gcode.pp").exists());
}

#[test]
fn export_copies_to_the_destination_through_the_scripts() {
    let (dir, gcode) = workdir();
    let dest = dir.join("out.gcode");
    // No scripts: a plain copy.
    let (path, log) = export_copy(&gcode, &dest, &Config::defaults(), None).unwrap();
    assert_eq!((path.as_path(), log.is_empty()), (dest.as_path(), true));
    assert_eq!(std::fs::read_to_string(&dest).unwrap(), "; start\n");
    // With scripts: the destination is processed, the source and the working copy are not left changed.
    let c = config(&[script("append,x")]);
    export_copy(&gcode, &dest, &c, None).unwrap();
    assert_eq!(std::fs::read_to_string(&dest).unwrap(), "; start\nx\n");
    assert_eq!(std::fs::read_to_string(&gcode).unwrap(), "; start\n");
    assert!(!dir.join("print.gcode.pp").exists());
    // A script's name wins.
    let c = config(&[script("rename,named.gcode")]);
    let (path, _) = export_copy(&gcode, &dest, &c, None).unwrap();
    assert_eq!(path, dir.join("named.gcode"));
    assert!(path.exists());
}

#[test]
fn export_to_a_missing_folder_says_where_it_failed_and_leaves_no_copy() {
    let (dir, gcode) = workdir();
    let dest = dir.join("no-such-folder").join("out.gcode");
    let c = config(&[script("append,x")]);
    let e = export_copy(&gcode, &dest, &c, None).unwrap_err();
    assert!(matches!(e, Error::Write { .. }), "{e}");
    assert!(!dir.join("print.gcode.pp").exists());
}
