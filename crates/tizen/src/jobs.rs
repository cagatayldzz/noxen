//! The steps of the Mac workflow as values, so the CLI and the Mac app run and record them the same way.

use crate::{build, doctor, tv, Studio};
use anyhow::Result;
use noxen_activity::Entry;
use std::path::Path;

/// One step of the workflow. `ip` is the TV's address; `profile` the Tizen certificate profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
  Doctor,
  Build,
  Package { profile: String },
  Connect { ip: String },
  Install { ip: String },
  Run { ip: String },
  Deploy { ip: String, profile: String },
}

impl Job {
  /// The name shown in the history.
  pub fn name(&self) -> &'static str {
    match self {
      Job::Doctor => "doctor",
      Job::Build => "build",
      Job::Package { .. } => "package",
      Job::Connect { .. } => "connect",
      Job::Install { .. } => "install",
      Job::Run { .. } => "run",
      Job::Deploy { .. } => "deploy",
    }
  }

  /// Executes the step and returns what it printed.
  pub fn execute(&self, root: &Path) -> Result<String> {
    match self {
      Job::Doctor => {
        let checks = doctor::run();
        let report: String = checks
          .iter()
          .map(|c| format!("{} {}{}\n", if c.ok { "ok  " } else { "FAIL" }, c.name, if c.ok { String::new() } else { format!(" -> {}", c.hint) }))
          .collect();
        if checks.iter().all(|c| c.ok) {
          Ok(report)
        } else {
          anyhow::bail!("{report}")
        }
      }
      Job::Build => build::build_web(root),
      Job::Package { profile } => tv::package(&Studio::locate()?, root, profile),
      Job::Connect { ip } => Ok(format!("connected: {}", tv::connect(&Studio::locate()?, ip)?)),
      Job::Install { ip } => tv::install(&Studio::locate()?, root, ip),
      Job::Run { ip } => tv::run(&Studio::locate()?, ip),
      Job::Deploy { ip, profile } => {
        let studio = Studio::locate()?;
        let mut log = format!("connected: {}\n", tv::connect(&studio, ip)?);
        log += &build::build_web(root)?;
        log += &tv::package(&studio, root, profile)?;
        log += &tv::install(&studio, root, ip)?;
        log += &tv::run(&studio, ip)?;
        Ok(log)
      }
    }
  }

  /// Executes the step and appends the result to the history in `data_dir`.
  pub fn run_recorded(&self, root: &Path, data_dir: &Path) -> Entry {
    noxen_activity::record(data_dir, self.name(), || self.execute(root))
  }
}
