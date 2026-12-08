//! Noxen command line: build, package, install and run the TV app.

use anyhow::Result;
use clap::{Parser, Subcommand};
use noxen_tizen::jobs::Job;
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "noxen", about = "Build and sideload the Noxen app on a Samsung Tizen TV")]
struct Cli {
  #[command(subcommand)]
  command: Command,
}

#[derive(Subcommand)]
enum Command {
  /// Check the toolchain and Tizen Studio.
  Doctor,
  /// Compile the WebAssembly app and assemble `dist-tv/`.
  Build,
  /// Check the certificate files in a folder (author.p12, distributor.p12, password.txt) and keep a copy.
  Certificate { folder: PathBuf },
  /// Sign in to Samsung in the browser and make the certificate for the TV at this address.
  CreateCertificate { ip: String },
  /// Connect the TMDB account (approve on themoviedb.org in the browser); every build then carries the session.
  TmdbLogin,
  /// Package and sign `dist-tv/` into a `.wgt` with the imported certificate.
  Package,
  /// Connect to the TV and show its platform version and DUID (Developer Mode must list this computer's IP).
  Connect { ip: String },
  /// Install the packaged app on the TV.
  Install { ip: String },
  /// Launch the app on the TV.
  Run { ip: String },
  /// Build, package, install and launch in one step.
  Deploy { ip: String },
}

impl From<Command> for Job {
  fn from(command: Command) -> Job {
    match command {
      Command::Doctor => Job::Doctor,
      Command::Build => Job::Build,
      Command::Certificate { folder } => Job::Certificate { folder },
      Command::CreateCertificate { ip } => Job::CreateCertificate { ip },
      Command::TmdbLogin => Job::TmdbLogin,
      Command::Package => Job::Package,
      Command::Connect { ip } => Job::Connect { ip },
      Command::Install { ip } => Job::Install { ip },
      Command::Run { ip } => Job::Run { ip },
      Command::Deploy { ip } => Job::Deploy { ip },
    }
  }
}

fn main() -> Result<()> {
  let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize()?;
  let entry = Job::from(Cli::parse().command).run_recorded(&root, &noxen_storage::data_dir());
  print!("{}", entry.output);
  if !entry.ok {
    std::process::exit(1);
  }
  Ok(())
}
