//! Noxen TV app compiled to WebAssembly for Tizen.

mod api;
mod card;
mod detail;
mod focus;
mod hero;
mod home;
mod html;
mod keys;
mod nav;
mod player;
mod search;
mod sound;

use wasm_bindgen::prelude::*;

/// Entry point called from `web/index.html` after the module loads.
#[wasm_bindgen]
pub fn start() {
  keys::install();
  player::listen();
  search::install();
  home::render();
}
