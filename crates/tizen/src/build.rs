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
  // The connected TMDB account goes into the build, so a reinstall never leaves the TV signed out.
  if let Some(session) = crate::account::session_json() {
    cargo.env("TMDB_SESSION", session);
  }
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
  log += &format!("assembled {}\n", dist.display());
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

fn copy_dir(from: &Path, to: &Path) -> Result<()> {
  for entry in std::fs::read_dir(from).with_context(|| format!("cannot read {}", from.display()))? {
    let entry = entry?;
    let target = to.join(entry.file_name());
    if entry.file_type()?.is_dir() {
      std::fs::create_dir_all(&target)?;
      copy_dir(&entry.path(), &target)?;
    } else {
      std::fs::copy(entry.path(), target)?;
    }
  }
  Ok(())
}
