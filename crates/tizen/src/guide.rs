//! The step-by-step guide from an empty Mac to the app running on the TV, with each step's state detected.

use crate::{doctor, settings, Studio};
use noxen_activity::Entry;

/// One step of the guide.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
  pub id: &'static str,
  pub title: &'static str,
  pub detail: &'static str,
  pub done: bool,
}

/// Whether an `ok` entry for `step` exists in the history.
pub fn succeeded(entries: &[Entry], step: &str) -> bool {
  entries.iter().any(|entry| entry.ok && entry.step == step)
}

/// The steps with their current state. `profile` is the Tizen certificate profile name.
pub fn steps(entries: &[Entry], profile: &str) -> Vec<Step> {
  let toolchain = doctor::run().iter().filter(|c| c.name == "wasm32 target" || c.name == "wasm-bindgen").all(|c| c.ok);
  vec![
    Step {
      id: "toolchain",
      title: "Rust WebAssembly tools",
      detail: "Run in a terminal: rustup target add wasm32-unknown-unknown, then cargo install wasm-bindgen-cli --version 0.2.129.",
      done: toolchain,
    },
    Step {
      id: "studio",
      title: "Install Tizen Studio",
      detail: "Download the CLI installer, then in its Package Manager add \"TV Extensions\". It installs into ~/tizen-studio.",
      done: Studio::locate().is_ok(),
    },
    Step {
      id: "certificate",
      title: "Create a Samsung certificate",
      detail: "Tizen Studio > Tools > Certificate Manager > + > Samsung > TV. Sign in with a Samsung account, add the TV's DUID, and name the profile \"noxen\".",
      done: settings::has_certificate_profile(profile),
    },
    Step {
      id: "token",
      title: "Add your TMDB token",
      detail: "themoviedb.org > Settings > API > copy the \"API Read Access Token\", paste it below and save. It is kept on this Mac only.",
      done: settings::tmdb_token().is_some(),
    },
    Step {
      id: "developer",
      title: "Turn on Developer Mode on the TV",
      detail: "TV: Apps, press 1 2 3 4 5 on the remote, switch Developer Mode on, enter this Mac's IP address, restart the TV. Then type the TV's IP in the field above.",
      done: succeeded(entries, "connect"),
    },
    Step { id: "connect", title: "Connect to the TV", detail: "Press Connect. The TV must be on the same network.", done: succeeded(entries, "connect") },
    Step {
      id: "deploy",
      title: "Deploy Noxen",
      detail: "Press Deploy: it builds, signs, installs and launches the app on the TV.",
      done: succeeded(entries, "deploy"),
    },
  ]
}
