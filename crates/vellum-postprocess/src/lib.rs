// SPDX-License-Identifier: AGPL-3.0-only
// Provenance: ported
// Source: prusaslicer@b028299c77 src/libslic3r/GCode/PostProcessor.cpp :: run_post_process_scripts
// Source: orca@8500fcdcca src/libslic3r/GCode/PostProcessor.cpp :: run_post_process_scripts
// Changes: Environment on the child process only; the child's stdout is captured into the log, stderr into the error; a cancel flag kills the running script; scripts that deleted the file get a precise error; Vellum's trust gate (`fingerprint`) is Vellum's own. Bambu's `gcode_add_line_number` step is not ported.

//! Post-processing scripts: programs a profile names (`post_process`) that edit the finished
//! G-code in place, run once per delivery of the file (export or upload), exactly as
//! PrusaSlicer and OrcaSlicer do. See `docs/post-processing.md`.
//!
//! The one entry point is [`run`]. Callers (`vellum slice`, the app's Export and uploads) hand
//! it the file Vellum wrote; it hands back the processed copy and the file name the scripts
//! settled on. Deciding *whether* the scripts may run (the trust gate for scripts embedded in
//! a 3MF project) is the caller's job; [`scripts`] and [`fingerprint`] support it.

mod command;
mod env;
#[cfg(test)]
mod tests;

use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use vellum_core::config::Config;

/// The `host` of a G-code file written to disk, as `SLIC3R_PP_HOST` says it.
pub const HOST_FILE: &str = "File";

/// Why a delivery stopped. `Display` is the text shown to the user (PrusaSlicer's wording).
#[derive(Debug)]
pub enum Error {
    /// The working copy `<file>.pp` could not be made.
    Copy { src: PathBuf, message: String },
    /// The file to process does not exist.
    Missing,
    /// The script could not be started.
    Spawn { script: String, message: String },
    /// The script ran and failed. `output` is what it wrote to stderr.
    Failed {
        script: String,
        path: PathBuf,
        code: Option<i32>,
        output: String,
    },
    /// The script deleted the G-code instead of editing it in place.
    Deleted { script: String, path: PathBuf },
    /// The `.output_name` file a script left could not be used.
    OutputName { file: PathBuf, message: String },
    /// The processed file could not be put at its destination.
    Write { dest: PathBuf, message: String },
    /// The caller cancelled while a script ran.
    Cancelled,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Copy { src, message } => write!(
                f,
                "Failed making a temporary copy of G-code file {} before running a post-processing script: {message}",
                src.display()
            ),
            Error::Missing => f.write_str("Post-processor can't find exported gcode file"),
            Error::Spawn { script, message } => {
                write!(f, "Failed starting the script {script}: {message}")
            }
            Error::Failed {
                script,
                path,
                code,
                output,
            } => {
                let code = code.map_or("none (ended by a signal)".to_string(), |c| c.to_string());
                write!(
                    f,
                    "Post-processing script {script} on file {} failed.\nError code: {code}",
                    path.display()
                )?;
                if !output.is_empty() {
                    write!(f, "\nOutput:\n{output}")?;
                }
                Ok(())
            }
            Error::Deleted { script, path } => write!(
                f,
                "Post-processing script {script} failed.\n\nThe post-processing script is expected to change the G-code file {} in place, but the G-code file was deleted and likely saved under a new name.\nPlease adjust the post-processing script to change the G-code in place and consult the manual on how to optionally rename the post-processed G-code file.",
                path.display()
            ),
            Error::OutputName { file, message } => write!(
                f,
                "run_post_process_scripts: Failed reading a file {} carrying the final name / path of a G-code file: {message}",
                file.display()
            ),
            Error::Write { dest, message } => write!(
                f,
                "Copying of the temporary G-code to the output G-code failed: {}: {message}",
                dest.display()
            ),
            Error::Cancelled => f.write_str("Post-processing was canceled"),
        }
    }
}

impl std::error::Error for Error {}

/// One delivery of a G-code file to the scripts.
pub struct Job<'a> {
    /// The G-code Vellum wrote (`.gcode` or `.bgcode`).
    pub src: &'a Path,
    /// Work on `<src>.pp` and leave `src` alone (a file other code still reads, such as the
    /// Preview's), or edit `src` itself (a copy made for this delivery).
    pub make_copy: bool,
    /// [`HOST_FILE`] for a file on disk, else the print host's name (`PrusaLink`, `OctoPrint`, ...).
    pub host: &'a str,
    /// The name the file will have at its destination: a path for a file, the remote name for
    /// an upload. Scripts may replace it.
    pub output_name: &'a Path,
    /// The profile's settings: `post_process` and the `SLIC3R_*` environment.
    pub config: &'a Config,
    /// Set to stop: the running script is killed and [`Error::Cancelled`] returned.
    pub cancel: Option<&'a AtomicBool>,
}

/// What [`run`] did.
#[derive(Debug)]
pub struct Done {
    /// The processed file: `<src>.pp` when a copy was made, else `src`. The caller moves or
    /// copies it to the destination and, for a copy, deletes it ([`Done::finish`]).
    pub path: PathBuf,
    /// Whether `path` is a working copy (`make_copy`).
    pub copied: bool,
    /// The output name after the scripts (unchanged unless one wrote `.output_name`).
    pub output_name: PathBuf,
    /// What the scripts printed to stdout, one entry per script that printed something.
    pub log: Vec<String>,
}

impl Done {
    /// Deletes the working copy, once its content is where it belongs.
    pub fn finish(self) {
        if self.copied {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// Delivers the sliced file `src` to `dest` (a file on disk): the profile's scripts run on a
/// working copy and the result is copied to `dest`, or to the name a script chose; without
/// scripts it is a plain copy. `src` is never changed. Returns the path written and what the
/// scripts printed. This is how the app's Export and Export all plates write.
pub fn export_copy(
    src: &Path,
    dest: &Path,
    config: &Config,
    cancel: Option<&AtomicBool>,
) -> Result<(PathBuf, Vec<String>), Error> {
    let write = |from: &Path, to: &Path| {
        std::fs::copy(from, to).map(drop).map_err(|e| Error::Write {
            dest: to.to_path_buf(),
            message: e.to_string(),
        })
    };
    let job = Job {
        src,
        make_copy: true,
        host: HOST_FILE,
        output_name: dest,
        config,
        cancel,
    };
    let Some(done) = run(&job)? else {
        write(src, dest)?;
        return Ok((dest.to_path_buf(), Vec::new()));
    };
    let written = write(&done.path, &done.output_name);
    let (name, log) = (done.output_name.clone(), done.log.clone());
    done.finish();
    written.map(|()| (name, log))
}

/// The profile's scripts, one command per entry: each `post_process` value is split at line
/// breaks, trimmed, and blank lines dropped.
pub fn scripts(config: &Config) -> Vec<String> {
    (0..config.vector_len("post_process"))
        .filter_map(|i| config.string_at("post_process", i))
        .flat_map(|text| text.split(['\r', '\n']))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

/// A short stable name for a script list (SHA-256, hex), so an approval holds only for the
/// exact commands that were shown.
pub fn fingerprint(scripts: &[String]) -> String {
    let mut hash = Sha256::new();
    for script in scripts {
        hash.update((script.len() as u64).to_le_bytes());
        hash.update(script.as_bytes());
    }
    hash.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Runs the profile's scripts on the file. `Ok(None)` when the profile has none.
///
/// On an error the working copy (if any) and the `.output_name` file are removed.
pub fn run(job: &Job) -> Result<Option<Done>, Error> {
    let scripts = scripts(job.config);
    if scripts.is_empty() {
        return Ok(None);
    }
    let path = if job.make_copy {
        let mut name = job.src.as_os_str().to_owned();
        name.push(".pp");
        let path = PathBuf::from(name);
        let _ = std::fs::remove_file(&path);
        std::fs::copy(job.src, &path).map_err(|e| Error::Copy {
            src: job.src.to_path_buf(),
            message: e.to_string(),
        })?;
        path
    } else {
        job.src.to_path_buf()
    };
    let result = run_scripts(job, &scripts, &path);
    let mut name = path.as_os_str().to_owned();
    name.push(".output_name");
    let _ = std::fs::remove_file(PathBuf::from(name));
    match result {
        Ok((output_name, log)) => Ok(Some(Done {
            path,
            copied: job.make_copy,
            output_name,
            log,
        })),
        Err(e) => {
            if job.make_copy {
                let _ = std::fs::remove_file(&path);
            }
            Err(e)
        }
    }
}

fn run_scripts(
    job: &Job,
    scripts: &[String],
    path: &Path,
) -> Result<(PathBuf, Vec<String>), Error> {
    if !path.exists() {
        return Err(Error::Missing);
    }
    let mut name = path.as_os_str().to_owned();
    name.push(".output_name");
    let name_file = PathBuf::from(name);
    // A stale file from an earlier run must not rename this output.
    let _ = std::fs::remove_file(&name_file);
    let vars = env::vars(job.config, job.host, job.output_name);
    let mut log = Vec::new();
    for script in scripts {
        if job.cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            return Err(Error::Cancelled);
        }
        let mut cmd = command::build(script, path)?;
        cmd.envs(vars.iter().map(|(k, v)| (k, v)));
        let (code, stdout, stderr) = execute(cmd, script, job.cancel)?;
        if code != Some(0) {
            return Err(Error::Failed {
                script: script.clone(),
                path: path.to_path_buf(),
                code,
                output: stderr,
            });
        }
        if !stdout.trim().is_empty() {
            log.push(stdout.trim_end().to_string());
        }
        if !path.exists() {
            return Err(Error::Deleted {
                script: script.clone(),
                path: path.to_path_buf(),
            });
        }
    }
    let output_name = match std::fs::read_to_string(&name_file) {
        Ok(text) => new_output_name(job, text.lines().next().unwrap_or(""), &name_file)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => job.output_name.to_path_buf(),
        Err(e) => {
            return Err(Error::OutputName {
                file: name_file,
                message: e.to_string(),
            });
        }
    };
    Ok((output_name, log))
}

/// The name a script asked for in its `.output_name` file. For a file on disk a bare name
/// goes next to the current output, anything else must be an absolute path into a folder that
/// exists; for an upload the text is the remote name.
fn new_output_name(job: &Job, requested: &str, file: &Path) -> Result<PathBuf, Error> {
    let fail = |message: String| Error::OutputName {
        file: file.to_path_buf(),
        message,
    };
    let requested = Path::new(requested);
    if job.host != HOST_FILE {
        return Ok(requested.to_path_buf());
    }
    let named = requested.file_name().is_some();
    let resolved = if requested.is_relative() && named && requested.parent() == Some(Path::new(""))
    {
        job.output_name
            .parent()
            .unwrap_or(Path::new(""))
            .join(requested)
    } else if requested.is_absolute() && named {
        requested.to_path_buf()
    } else {
        return Err(fail(
            "Unable to parse desired new path from output name file".into(),
        ));
    };
    let dir = resolved.parent().unwrap_or(Path::new(""));
    if !dir.as_os_str().is_empty() && !dir.exists() {
        return Err(fail(format!(
            "Output directory does not exist: {}",
            dir.display()
        )));
    }
    Ok(resolved)
}

/// Runs the command to the end, or kills it when `cancel` is set. Returns the exit code
/// (`None` when a signal ended it), its stdout and its stderr.
fn execute(
    mut cmd: std::process::Command,
    script: &str,
    cancel: Option<&AtomicBool>,
) -> Result<(Option<i32>, String, String), Error> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| Error::Spawn {
            script: script.to_string(),
            message: e.to_string(),
        })?;
    // Both pipes are read while the script runs, so a chatty script never blocks on a full pipe.
    let read = |pipe: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut text = Vec::new();
            if let Some(mut pipe) = pipe {
                let _ = pipe.read_to_end(&mut text);
            }
            String::from_utf8_lossy(&text).into_owned()
        })
    };
    let stdout = read(child.stdout.take().map(|p| Box::new(p) as _));
    let stderr = read(child.stderr.take().map(|p| Box::new(p) as _));
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {}
            Err(e) => {
                return Err(Error::Spawn {
                    script: script.to_string(),
                    message: e.to_string(),
                });
            }
        }
        if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Error::Cancelled);
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    let stdout = stdout.join().unwrap_or_default();
    let stderr = stderr.join().unwrap_or_default();
    Ok((status.code(), stdout, stderr.trim_end().to_string()))
}
