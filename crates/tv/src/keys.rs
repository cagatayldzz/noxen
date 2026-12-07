//! Remote control keys: Back exits the app, arrows move focus.

use crate::{detail, focus, player};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

const KEY_BACK: u32 = 10009;
const KEY_ENTER: u32 = 13;
// Backspace and Escape do the same as Back, to try the app in a desktop browser.
const KEY_BACKSPACE: u32 = 8;
const KEY_ESCAPE: u32 = 27;
const KEY_LEFT: u32 = 37;
const KEY_UP: u32 = 38;
const KEY_RIGHT: u32 = 39;
const KEY_DOWN: u32 = 40;

#[wasm_bindgen]
extern "C" {
  #[wasm_bindgen(js_namespace = ["tizen", "application"], js_name = getCurrentApplication)]
  fn current_application() -> JsValue;
}

pub fn install() {
  let handler = Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(|event: web_sys::KeyboardEvent| {
    let code = event.key_code();
    if player::is_open() {
      // The iframe gets the keys itself; only Back (when it reaches us) closes the player.
      if matches!(code, KEY_BACK | KEY_BACKSPACE | KEY_ESCAPE) {
        player::close();
        event.prevent_default();
      }
      return;
    }
    if detail::is_open() {
      match code {
        KEY_BACK | KEY_BACKSPACE | KEY_ESCAPE => detail::back(),
        KEY_ENTER => detail::activate(),
        KEY_LEFT => detail::step(0, -1),
        KEY_RIGHT => detail::step(0, 1),
        KEY_UP => detail::step(-1, 0),
        KEY_DOWN => detail::step(1, 0),
        _ => return,
      }
      event.prevent_default();
      return;
    }
    match code {
      KEY_BACK => exit(),
      KEY_ENTER => {
        if let Some(poster) = focus::current() {
          detail::open(&poster);
        }
      }
      KEY_LEFT => focus::step(0, -1),
      KEY_RIGHT => focus::step(0, 1),
      KEY_UP => focus::step(-1, 0),
      KEY_DOWN => focus::step(1, 0),
      _ => return,
    }
    // The arrows must not scroll the page by themselves.
    event.prevent_default();
  });
  if let Some(document) = crate::html::document() {
    let _ = document.add_event_listener_with_callback("keydown", handler.as_ref().unchecked_ref());
  }
  // The listener lives as long as the page.
  handler.forget();
}

fn exit() {
  let app = current_application();
  if let Ok(exit) = js_sys::Reflect::get(&app, &"exit".into()) {
    if let Some(exit) = exit.dyn_ref::<js_sys::Function>() {
      let _ = exit.call0(&app);
    }
  }
}
