//! Remote control keys: Back exits the app, arrows move focus.

use crate::{
  detail, focus, home, nav, player, player_menu, profile, search, slider,
  sound::{self, Cue},
};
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
      // The remote controls the player: left/right seek, Enter pause, up/down the settings menu, Back close. (The
      // TV's own volume keys set the volume.)
      if player_menu::is_open() {
        match code {
          KEY_UP => player_menu::move_row(-1),
          KEY_DOWN => player_menu::move_row(1),
          KEY_LEFT => player_menu::change(-1),
          KEY_RIGHT => player_menu::change(1),
          KEY_ENTER | KEY_BACK | KEY_BACKSPACE | KEY_ESCAPE => player_menu::close(),
          _ => return,
        }
        event.prevent_default();
        return;
      }
      match code {
        KEY_BACK | KEY_BACKSPACE | KEY_ESCAPE => player::close(),
        KEY_ENTER => player::toggle(),
        KEY_LEFT => player::skip(-1),
        KEY_RIGHT => player::skip(1),
        KEY_UP | KEY_DOWN => player_menu::open(),
        _ => return,
      }
      event.prevent_default();
      return;
    }
    if detail::is_open() {
      if detail::rating_open() {
        // Choosing a rating: left/right change it, Enter saves, Back cancels.
        match code {
          KEY_LEFT => detail::rating_step(-1),
          KEY_RIGHT => detail::rating_step(1),
          KEY_ENTER => {
            sound::play(Cue::Select);
            detail::rating_confirm();
          }
          KEY_BACK | KEY_BACKSPACE | KEY_ESCAPE => {
            sound::play(Cue::Back);
            detail::rating_cancel();
          }
          _ => {}
        }
        if matches!(code, KEY_LEFT | KEY_RIGHT) {
          sound::play(Cue::Move);
        }
        event.prevent_default();
        return;
      }
      match code {
        KEY_BACK | KEY_BACKSPACE | KEY_ESCAPE => {
          sound::play(Cue::Back);
          detail::back();
        }
        KEY_ENTER => {
          sound::play(Cue::Select);
          detail::activate();
        }
        KEY_LEFT | KEY_RIGHT | KEY_UP | KEY_DOWN => {
          let (rows, columns) = direction(code);
          if detail::step(rows, columns) {
            sound::play(Cue::Move);
          }
        }
        _ => return,
      }
      event.prevent_default();
      return;
    }
    if search::input_active() {
      // The keys type into the search box; only the ones that leave it are ours.
      match code {
        KEY_DOWN => {
          search::leave_input();
          sound::play(Cue::Move);
        }
        KEY_UP => {
          nav::enter();
          sound::play(Cue::Move);
        }
        KEY_ENTER => search::search_now(),
        KEY_BACK | KEY_ESCAPE => {
          nav::enter();
          sound::play(Cue::Back);
        }
        _ => return,
      }
      event.prevent_default();
      return;
    }
    if slider::focused() {
      match code {
        KEY_LEFT | KEY_RIGHT => {
          slider::step(direction(code).1, true);
          sound::play(Cue::Move);
        }
        KEY_UP => {
          nav::enter();
          sound::play(Cue::Move);
        }
        KEY_DOWN => {
          slider::blur();
          focus::ensure();
          sound::play(Cue::Move);
        }
        KEY_ENTER => {
          sound::play(Cue::Select);
          slider::open();
        }
        KEY_BACK | KEY_BACKSPACE | KEY_ESCAPE => {
          sound::play(Cue::Back);
          nav::enter();
        }
        _ => return,
      }
      event.prevent_default();
      return;
    }
    if nav::in_header() {
      match code {
        KEY_LEFT | KEY_RIGHT => {
          if nav::step(direction(code).1) {
            sound::play(Cue::Move);
          }
        }
        KEY_DOWN => {
          nav::leave_down();
          sound::play(Cue::Move);
        }
        KEY_ENTER => {
          sound::play(Cue::Select);
          nav::activate();
        }
        KEY_UP => {}
        KEY_BACK | KEY_BACKSPACE | KEY_ESCAPE => {
          sound::play(Cue::Back);
          // Back from another tab returns to the home tab; from the home tab it leaves the app.
          if nav::active() == nav::HOME_TAB {
            exit();
          } else {
            home::select(nav::HOME_TAB);
            nav::enter();
          }
        }
        _ => return,
      }
      event.prevent_default();
      return;
    }
    if nav::active() == nav::SEARCH_TAB && search::handle(code) {
      event.prevent_default();
      return;
    }
    match code {
      KEY_BACK | KEY_BACKSPACE | KEY_ESCAPE => {
        sound::play(Cue::Back);
        nav::enter();
      }
      KEY_ENTER => {
        if let Some(poster) = focus::current() {
          sound::play(Cue::Select);
          match poster.get_attribute("data-action") {
            Some(action) => profile::run_action(&action),
            None => detail::open(&poster),
          }
        }
      }
      KEY_LEFT | KEY_RIGHT | KEY_UP | KEY_DOWN => {
        let (rows, columns) = direction(code);
        if focus::step(rows, columns) {
          sound::play(Cue::Move);
        } else if code == KEY_UP {
          // Above the first row: the search box on the search tab, otherwise the header.
          if nav::active() == nav::SEARCH_TAB {
            search::focus_input();
          } else if slider::active() {
            focus::clear();
            slider::focus();
          } else {
            nav::enter();
          }
          sound::play(Cue::Move);
        }
      }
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

/// (rows, columns) of an arrow key.
fn direction(code: u32) -> (i32, i32) {
  match code {
    KEY_LEFT => (0, -1),
    KEY_RIGHT => (0, 1),
    KEY_UP => (-1, 0),
    _ => (1, 0),
  }
}

fn exit() {
  let app = current_application();
  if let Ok(exit) = js_sys::Reflect::get(&app, &"exit".into()) {
    if let Some(exit) = exit.dyn_ref::<js_sys::Function>() {
      let _ = exit.call0(&app);
    }
  }
}
