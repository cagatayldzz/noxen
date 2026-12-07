//! History of the work done on the Mac (build, package, install, run), shared by the CLI and the Mac app.

use serde::{Deserialize, Serialize};
use std::fmt::Display;
use std::io::Write;
use std::path::{Path, PathBuf};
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

/// `$NOXEN_DATA_DIR`, or `~/Library/Application Support/Noxen`.
pub fn data_dir() -> PathBuf {
  if let Some(dir) = std::env::var_os("NOXEN_DATA_DIR") {
    return PathBuf::from(dir);
  }
  PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Library/Application Support/Noxen")
}

/// Runs `work`, then appends what happened to the history in `dir` and returns it. A history that cannot be written
/// does not fail the step.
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

pub fn append(dir: &Path, entry: &Entry) -> std::io::Result<()> {
  std::fs::create_dir_all(dir)?;
  let mut file = std::fs::OpenOptions::new().create(true).append(true).open(dir.join(FILE))?;
  writeln!(file, "{}", serde_json::to_string(entry).map_err(std::io::Error::other)?)
}

/// The newest `limit` entries, newest first. Unreadable lines are skipped.
pub fn load(dir: &Path, limit: usize) -> Vec<Entry> {
  let text = std::fs::read_to_string(dir.join(FILE)).unwrap_or_default();
  text.lines().rev().filter_map(|line| serde_json::from_str(line).ok()).take(limit).collect()
}
