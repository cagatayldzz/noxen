//! Builds the web bundle in `dist-tv/` (`dist/` is the Mac app's): the WebAssembly app plus the static shell from `web/`.

use anyhow::{bail, Context, Result};
use std::path::Path;
use std::process::Command;

const WASM_TARGET: &str = "wasm32-unknown-unknown";

/// Compiles `noxen-tv` to WebAssembly, generates the JS glue and copies `web/` into `dist-tv/`.
pub fn build_web(root: &Path) -> Result<String> {
  // Not `dist/`: the Mac app lives there (`dist/Noxen.app`), and a running app cannot be deleted by its own build.
  let dist = root.join("dist-tv");
  if dist.exists() {
    std::fs::remove_dir_all(&dist)?;
  }
  std::fs::create_dir_all(dist.join("pkg"))?;

  let mut log = String::new();
  let mut cargo = Command::new("cargo");
  if let Some(token) = crate::settings::tmdb_token() {
    cargo.env("TMDB_TOKEN", token);
  }
  // No account goes into the build: the TV signs in at run time. The variable of older versions is dropped too.
  cargo.env_remove("TMDB_SESSION");
  // The compiler's output goes to the data directory, not into the project: the Mac app may not write to ~/Desktop
  // (macOS asks per app, and a build started from the app failed with "Operation not permitted" inside `target/`).
  let target_dir = noxen_storage::data_dir().join("build-target");
  cargo.env("CARGO_TARGET_DIR", &target_dir);
  log += &step(cargo.current_dir(root).args(["build", "--release", "--locked", "-p", "noxen-tv", "--target", WASM_TARGET]), "cargo build")?;
  let wasm = target_dir.join(WASM_TARGET).join("release/noxen_tv.wasm");
  log += &step(
    Command::new("wasm-bindgen").args(["--target", "web", "--no-typescript", "--out-dir"]).arg(dist.join("pkg")).arg(&wasm),
    "wasm-bindgen (install: cargo install wasm-bindgen-cli --version 0.2.129)",
  )?;
  copy_dir(&root.join("web"), &dist)?;
  check_artifacts(&dist, &personal_secrets())?;
  log += &format!("assembled {}\n", dist.display());
  log += "note: this build carries your TMDB read token; do not share dist-tv/ or dist-wgt/\n";
  Ok(log)
}

/// Runs one build step and returns what it printed; a failed step reports its output in the error.
fn step(command: &mut Command, label: &str) -> Result<String> {
  let output = command.output().with_context(|| format!("cannot start {label}"))?;
  let text = format!("$ {label}\n{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
  if !output.status.success() {
    bail!("{label} failed:\n{text}");
  }
  Ok(text)
}

/// Values on this Mac that no build may contain.
fn personal_secrets() -> Vec<String> {
  let mut secrets = Vec::new();
  secrets.extend(crate::account::saved_session_id());
  secrets.extend(crate::settings::certificate_password());
  secrets
}

/// Fails, and removes the build, when a file in `dist` is a credential file, holds a private key or contains one of
/// `secrets`.
pub fn check_artifacts(dist: &Path, secrets: &[String]) -> Result<()> {
  let checked = scan(dist, secrets);
  if checked.is_err() {
    let _ = std::fs::remove_dir_all(dist);
  }
  checked
}

fn scan(dir: &Path, secrets: &[String]) -> Result<()> {
  for entry in std::fs::read_dir(dir)? {
    let path = entry?.path();
    if path.is_dir() {
      scan(&path, secrets)?;
      continue;
    }
    let data = std::fs::read(&path)?;
    noxen_wgt::credentials::refuse_credentials(&path, &data)?;
    // Short values would match by chance.
    if secrets.iter().filter(|secret| secret.len() >= 8).any(|secret| data.windows(secret.len()).any(|window| window == secret.as_bytes())) {
      bail!("{} contains a personal credential; the build was removed", path.display());
    }
  }
  Ok(())
}

fn copy_dir(from: &Path, to: &Path) -> Result<()> {
  for entry in std::fs::read_dir(from).with_context(|| format!("cannot read {}", from.display()))? {
    let entry = entry?;
    let target = to.join(entry.file_name());
    if entry.file_type()?.is_symlink() {
      bail!("{} is a symbolic link; web/ takes plain files only", entry.path().display());
    }
    noxen_wgt::credentials::refuse_credentials(&entry.path(), &[])?;
    if entry.file_type()?.is_dir() {
      std::fs::create_dir_all(&target)?;
      copy_dir(&entry.path(), &target)?;
    } else {
      std::fs::copy(entry.path(), target)?;
    }
  }
  Ok(())
}
