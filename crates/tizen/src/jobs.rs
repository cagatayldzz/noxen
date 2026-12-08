//! The steps of the Mac workflow as values, so the CLI and the Mac app run and record them the same way.

use crate::{account, build, certificate, doctor, settings, tv};
use anyhow::Result;
use noxen_activity::Entry;
use std::path::{Path, PathBuf};

/// One step of the workflow. `ip` is the TV's address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
  Doctor,
  Build,
  /// Check the certificate files in a folder (made by Apps2Samsung or Tizen Studio) and keep a copy.
  Certificate {
    folder: PathBuf,
  },
  /// Sign in to Samsung in the browser and make the certificate for the TV at `ip`.
  CreateCertificate {
    ip: String,
  },
  /// Connect the TMDB account: approve on themoviedb.org in the browser; every build then carries the session.
  TmdbLogin,
  Package,
  Connect {
    ip: String,
  },
  Install {
    ip: String,
  },
  Run {
    ip: String,
  },
  Deploy {
    ip: String,
  },
}

impl Job {
  /// The name shown in the history.
  pub fn name(&self) -> &'static str {
    match self {
      Job::Doctor => "doctor",
      Job::Build => "build",
      Job::Certificate { .. } => "certificate",
      Job::CreateCertificate { .. } => "create-certificate",
      Job::TmdbLogin => "tmdb-login",
      Job::Package => "package",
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
      Job::Certificate { folder } => {
        settings::import_certificate(folder)?;
        Ok(format!("certificate imported from {}\n", folder.display()))
      }
      Job::CreateCertificate { ip } => certificate::create(ip),
      Job::TmdbLogin => account::connect(),
      Job::Package => tv::package(root),
      Job::Connect { ip } => tv::connect(ip),
      Job::Install { ip } => tv::install(root, ip),
      Job::Run { ip } => tv::run(root, ip),
      Job::Deploy { ip } => {
        let mut log = tv::connect(ip)?;
        log += &build::build_web(root)?;
        log += &tv::package(root)?;
        log += &tv::install(root, ip)?;
        log += &tv::run(root, ip)?;
        Ok(log)
      }
    }
  }

  /// Executes the step and appends the result to the history in `data_dir`.
  pub fn run_recorded(&self, root: &Path, data_dir: &Path) -> Entry {
    // `{:#}` prints the whole chain ("cannot copy the package: the TV refused the file: ..."), not only the top line.
    noxen_activity::record(data_dir, self.name(), || self.execute(root).map_err(|error| format!("{error:#}")))
  }
}
