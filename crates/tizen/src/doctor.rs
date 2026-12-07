//! Environment checks that tell the user what is missing before a build or install fails.

use crate::Studio;
use std::process::Command;

/// One line of the `doctor` report.
pub struct Check {
  pub name: &'static str,
  pub ok: bool,
  pub hint: String,
}

pub fn run() -> Vec<Check> {
  let studio = Studio::locate();
  vec![
    Check {
      name: "wasm32 target",
      ok: tool_output("rustup", &["target", "list", "--installed"]).contains("wasm32-unknown-unknown"),
      hint: "rustup target add wasm32-unknown-unknown".into(),
    },
    Check {
      name: "wasm-bindgen",
      ok: tool_output("wasm-bindgen", &["--version"]).contains("0.2.129"),
      hint: "cargo install wasm-bindgen-cli --version 0.2.129".into(),
    },
    Check {
      name: "Tizen Studio",
      ok: studio.is_ok(),
      hint: "install Tizen Studio CLI (with TV Extensions) in ~/tizen-studio, or set TIZEN_STUDIO".into(),
    },
    Check {
      name: "TMDB token",
      ok: std::env::var_os("TMDB_TOKEN").is_some(),
      hint: "export TMDB_TOKEN=<v4 read access token> before `noxen build`".into(),
    },
  ]
}

fn tool_output(program: &str, args: &[&str]) -> String {
  Command::new(program).args(args).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}
