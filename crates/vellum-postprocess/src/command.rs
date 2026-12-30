// SPDX-License-Identifier: AGPL-3.0-only
// Provenance: ported
// Source: prusaslicer@b028299c77 src/libslic3r/GCode/PostProcessor.cpp :: run_script (POSIX and Windows)
// Source: orca@8500fcdcca src/libslic3r/GCode/PostProcessor.cpp :: run_script (POSIX and Windows)
// Changes: Builds a `std::process::Command` instead of running the process; the Windows command-line splitting is a Rust port of CommandLineToArgvW (no FFI: unsafe code is forbidden); a `.pl` script runs through `perl` from PATH because Vellum ships no Perl.

//! How one script line becomes a process.
//!
//! macOS and Linux run `$SHELL -c "<script> '<gcode path>'"`, so lines users wrote for
//! PrusaSlicer keep working. Windows splits the line like `CommandLineToArgvW`, runs `.bat`
//! files through `cmd.exe /C` and appends the G-code path as the last argument.

use crate::Error;
use std::path::Path;
use std::process::Command;

/// The command that runs `script` on the G-code file `gcode`.
#[cfg(not(windows))]
pub(crate) fn build(script: &str, gcode: &Path) -> Result<Command, Error> {
    let shell = std::env::var_os("SHELL")
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/bin/sh".into());
    let mut cmd = Command::new(shell);
    cmd.arg("-c").arg(shell_line(script, gcode));
    Ok(cmd)
}

/// The command that runs `script` on the G-code file `gcode`.
#[cfg(windows)]
pub(crate) fn build(script: &str, gcode: &Path) -> Result<Command, Error> {
    let argv = split_windows(script)
        .filter(|a| !a.is_empty())
        .ok_or_else(|| Error::Spawn {
            script: script.to_string(),
            message: "the command line could not be parsed".into(),
        })?;
    let program = &argv[0];
    if !Path::new(program).exists() {
        return Err(Error::Spawn {
            script: script.to_string(),
            message: format!("the configured post-processing script does not exist: {program}"),
        });
    }
    let lower = program.to_ascii_lowercase();
    let mut cmd;
    if lower.ends_with(".pl") {
        // PrusaSlicer runs its bundled Perl; Vellum has none, so Perl must be on PATH.
        cmd = Command::new("perl");
        cmd.args(&argv);
    } else if lower.ends_with(".bat") {
        cmd = Command::new("cmd.exe");
        cmd.arg("/C").args(&argv);
    } else {
        cmd = Command::new(program);
        cmd.args(&argv[1..]);
    }
    cmd.arg(gcode);
    Ok(cmd)
}

/// `<script> '<gcode>'` as the POSIX shell reads it: the path single-quoted, a `'` inside it
/// written `'\''`.
#[cfg_attr(windows, allow(dead_code))]
pub(crate) fn shell_line(script: &str, gcode: &Path) -> String {
    let mut line = String::from(script);
    line.push_str(" '");
    for c in gcode.to_string_lossy().chars() {
        if c == '\'' {
            line.push_str("'\\''");
        } else {
            line.push(c);
        }
    }
    line.push('\'');
    line
}

/// `CommandLineToArgvW`: the first argument ends at the first space (or the closing quote when
/// it starts with one) and its backslashes are literal; the others follow the usual rules (2n
/// backslashes before a quote are n backslashes and the quote toggles quoting, 2n+1 are n
/// backslashes and a literal quote; `""` inside quotes is a literal quote). `None` when the
/// line has no arguments.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn split_windows(line: &str) -> Option<Vec<String>> {
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    let mut args = Vec::new();
    while i < chars.len() && matches!(chars[i], ' ' | '\t') {
        i += 1;
    }
    if i == chars.len() {
        return None;
    }
    // The program name.
    let mut first = String::new();
    if chars[i] == '"' {
        i += 1;
        while i < chars.len() && chars[i] != '"' {
            first.push(chars[i]);
            i += 1;
        }
        i += 1;
    } else {
        while i < chars.len() && !matches!(chars[i], ' ' | '\t') {
            first.push(chars[i]);
            i += 1;
        }
    }
    args.push(first);
    loop {
        while i < chars.len() && matches!(chars[i], ' ' | '\t') {
            i += 1;
        }
        if i >= chars.len() {
            return Some(args);
        }
        let mut arg = String::new();
        let mut quoted = false;
        while i < chars.len() {
            let c = chars[i];
            if c == '\\' {
                let start = i;
                while i < chars.len() && chars[i] == '\\' {
                    i += 1;
                }
                let slashes = i - start;
                if i < chars.len() && chars[i] == '"' {
                    arg.extend(std::iter::repeat_n('\\', slashes / 2));
                    if slashes % 2 == 1 {
                        arg.push('"');
                        i += 1;
                    }
                } else {
                    arg.extend(std::iter::repeat_n('\\', slashes));
                }
            } else if c == '"' {
                if quoted && chars.get(i + 1) == Some(&'"') {
                    arg.push('"');
                    i += 2;
                } else {
                    quoted = !quoted;
                    i += 1;
                }
            } else if !quoted && matches!(c, ' ' | '\t') {
                break;
            } else {
                arg.push(c);
                i += 1;
            }
        }
        args.push(arg);
    }
}
