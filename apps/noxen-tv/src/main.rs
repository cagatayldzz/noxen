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
  /// Compile the WebAssembly app and assemble `dist/`.
  Build,
  /// Package and sign `dist/` into a `.wgt` with a Tizen certificate profile.
  Package {
    #[arg(long, default_value = "noxen")]
    profile: String,
  },
  /// Connect to the TV (Developer Mode must list this computer's IP).
  Connect { ip: String },
  /// Install the packaged app on the TV.
  Install { ip: String },
  /// Launch the app on the TV.
  Run { ip: String },
  /// Build, package, install and launch in one step.
  Deploy {
    ip: String,
    #[arg(long, default_value = "noxen")]
    profile: String,
  },
}

impl From<Command> for Job {
  fn from(command: Command) -> Job {
    match command {
      Command::Doctor => Job::Doctor,
      Command::Build => Job::Build,
      Command::Package { profile } => Job::Package { profile },
      Command::Connect { ip } => Job::Connect { ip },
      Command::Install { ip } => Job::Install { ip },
      Command::Run { ip } => Job::Run { ip },
      Command::Deploy { ip, profile } => Job::Deploy { ip, profile },
    }
  }
}

fn main() -> Result<()> {
  let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize()?;
  let entry = Job::from(Cli::parse().command).run_recorded(&root, &noxen_activity::data_dir());
  print!("{}", entry.output);
  if !entry.ok {
    std::process::exit(1);
  }
  Ok(())
}
