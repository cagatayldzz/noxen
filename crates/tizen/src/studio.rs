//! Locates Tizen Studio and runs its `tizen` and `sdb` command line tools.

use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};
use std::process::Command;

/// An installed Tizen Studio (`$TIZEN_STUDIO`, or `~/tizen-studio`).
#[derive(Debug, Clone)]
pub struct Studio {
  root: PathBuf,
}

impl Studio {
  pub fn locate() -> Result<Self> {
    let root = match std::env::var_os("TIZEN_STUDIO") {
      Some(path) => PathBuf::from(path),
      None => PathBuf::from(std::env::var_os("HOME").context("HOME is not set")?).join("tizen-studio"),
    };
    Self::at(root)
  }

  pub fn at(root: PathBuf) -> Result<Self> {
    if !root.join("tools/ide/bin/tizen").is_file() {
      bail!("Tizen Studio not found at {} (install it or set TIZEN_STUDIO)", root.display());
    }
    Ok(Self { root })
  }

  /// Runs `tizen <args>` and returns its output; fails with the output when it exits non-zero.
  pub fn tizen(&self, args: &[&str]) -> Result<String> {
    run(&self.root.join("tools/ide/bin/tizen"), args)
  }

  /// Runs `sdb <args>`.
  pub fn sdb(&self, args: &[&str]) -> Result<String> {
    run(&self.root.join("tools/sdb"), args)
  }
}

fn run(program: &Path, args: &[&str]) -> Result<String> {
  let output = Command::new(program).args(args).output().with_context(|| format!("cannot start {}", program.display()))?;
  let text = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
  if !output.status.success() {
    bail!("{} {} failed:\n{}", program.display(), args.join(" "), text.trim());
  }
  Ok(text)
}
