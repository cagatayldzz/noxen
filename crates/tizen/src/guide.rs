//! The step-by-step guide from an empty Mac to the app running on the TV, with each step's state detected.

use crate::{doctor, settings};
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

/// The steps with their current state.
pub fn steps(entries: &[Entry]) -> Vec<Step> {
  let toolchain = doctor::run().iter().filter(|c| c.name == "wasm32 target" || c.name == "wasm-bindgen").all(|c| c.ok);
  vec![
    Step {
      id: "toolchain",
      title: "Install the build tools",
      detail: "rustup target add wasm32-unknown-unknown, then cargo install wasm-bindgen-cli --version 0.2.129.",
      done: toolchain,
    },
    Step {
      id: "token",
      title: "Add your TMDB token",
      detail: "themoviedb.org > Settings > API > copy the \"API Read Access Token\", paste it and save. It is kept on this Mac only.",
      done: settings::tmdb_token().is_some(),
    },
    Step {
      id: "account",
      title: "Connect your TMDB account",
      detail: "Press the button, approve on themoviedb.org. The TV then starts signed in after every install.",
      done: crate::account::session_json().is_some(),
    },
    Step {
      id: "developer",
      title: "Turn on the TV's Developer Mode",
      detail: "TV: Apps, press 1 2 3 4 5, switch Developer Mode on, enter this Mac's IP, restart the TV, then press Find the TV.",
      done: succeeded(entries, "connect"),
    },
    Step {
      id: "connect",
      title: "Connect to the TV",
      detail: "Press Connect. The TV must be on the same network.",
      done: succeeded(entries, "connect"),
    },
    Step {
      id: "certificate",
      title: "Make the Samsung certificate",
      detail: "Press the button: Noxen reads the TV's DUID, you sign in to Samsung in the browser, and Noxen makes the certificate.",
      done: settings::has_certificate(),
    },
    Step {
      id: "deploy",
      title: "Install Noxen on the TV",
      detail: "Press Deploy: it builds, signs, installs and launches the app on the TV.",
      done: succeeded(entries, "deploy"),
    },
  ]
}
