//! Noxen TV app compiled to WebAssembly for Tizen.

mod home;
mod keys;

use wasm_bindgen::prelude::*;

/// Entry point called from `web/index.html` after the module loads.
#[wasm_bindgen]
pub fn start() {
  keys::install();
  wasm_bindgen_futures::spawn_local(home::render());
}
