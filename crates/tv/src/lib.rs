//! Noxen TV app compiled to WebAssembly for Tizen.

mod account_menu;
mod api;
mod card;
mod detail;
mod focus;
mod home;
mod html;
mod keys;
mod library;
mod nav;
mod player;
mod player_menu;
mod profile;
mod search;
mod sound;
mod store;
mod toast;

use wasm_bindgen::prelude::*;

/// Entry point called from `web/index.html` after the module loads.
#[wasm_bindgen]
pub fn start() {
  keys::install();
  player::listen();
  home::render();
  wasm_bindgen_futures::spawn_local(profile::revoke_pending());
}
