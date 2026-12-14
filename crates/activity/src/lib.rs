//! History of the work done on the Mac (build, package, install, run), shared by the CLI and the Mac app.

mod redact;

pub use redact::redact;

use noxen_storage::private::{create_private_dir, write_private};
use serde::{Deserialize, Serialize};
use std::fmt::Display;
use std::io::Write;
use std::path::Path;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const FILE: &str = "activity.jsonl";

/// One finished step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
  /// Unix time in seconds when the step started.
  pub at: u64,
  pub step: String,
  pub ok: bool,
  pub millis: u64,
  /// What the step printed, or the error message when it failed.
  pub output: String,
}

/// Runs `work`, then appends what happened to the history in `dir` and returns it. The history gets a redacted copy;
/// the returned entry is as printed, for the person who ran the step. A history that cannot be written does not fail
/// the step.
pub fn record<E: Display>(dir: &Path, step: &str, work: impl FnOnce() -> Result<String, E>) -> Entry {
  let at = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
  let started = Instant::now();
  let result = work();
  let millis = started.elapsed().as_millis() as u64;
  let (ok, output) = match result {
    Ok(output) => (true, output),
    Err(error) => (false, error.to_string()),
  };
  let entry = Entry { at, step: step.to_string(), ok, millis, output };
  if let Err(error) = append(dir, &entry) {
    eprintln!("Could not write the activity history: {error}");
  }
  entry
}

/// Appends the entry with secrets and device identifiers removed.
pub fn append(dir: &Path, entry: &Entry) -> std::io::Result<()> {
  create_private_dir(dir)?;
  let mut options = std::fs::OpenOptions::new();
  options.create(true).append(true);
  #[cfg(unix)]
  {
    use std::os::unix::fs::OpenOptionsExt;
    options.mode(0o600);
  }
  let mut file = options.open(dir.join(FILE))?;
  writeln!(file, "{}", line(entry)?)
}

fn line(entry: &Entry) -> std::io::Result<String> {
  let entry = Entry { output: redact(&entry.output), ..entry.clone() };
  serde_json::to_string(&entry).map_err(std::io::Error::other)
}

/// Rewrites a history written by an older version, so it holds no secrets either. Unreadable lines are dropped.
pub fn scrub(dir: &Path) -> std::io::Result<()> {
  let path = dir.join(FILE);
  let text = match std::fs::read_to_string(&path) {
    Ok(text) => text,
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
    Err(error) => return Err(error),
  };
  let mut clean = String::new();
  for entry in text.lines().filter_map(|line| serde_json::from_str::<Entry>(line).ok()) {
    clean += &line(&entry)?;
    clean.push('\n');
  }
  if clean != text {
    write_private(&path, clean.as_bytes())?;
  }
  Ok(())
}

/// The newest `limit` entries, newest first. Unreadable lines are skipped.
pub fn load(dir: &Path, limit: usize) -> Vec<Entry> {
  let text = std::fs::read_to_string(dir.join(FILE)).unwrap_or_default();
  text.lines().rev().filter_map(|line| serde_json::from_str(line).ok()).take(limit).collect()
}
