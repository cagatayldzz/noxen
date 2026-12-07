//! Remote control keys: Back exits the app, arrows move focus between posters.

use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

const KEY_BACK: u32 = 10009;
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
  let handler = Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(|event: web_sys::KeyboardEvent| match event.key_code() {
    KEY_BACK => exit(),
    KEY_LEFT => move_focus(0, -1),
    KEY_RIGHT => move_focus(0, 1),
    KEY_UP => move_focus(-1, 0),
    KEY_DOWN => move_focus(1, 0),
    _ => (),
  });
  if let Some(document) = web_sys::window().and_then(|w| w.document()) {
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

/// Moves focus between `.poster` elements: `row` changes `.row`, `col` changes the poster within a row.
fn move_focus(row: i32, col: i32) {
  let Some(document) = web_sys::window().and_then(|w| w.document()) else { return };
  let Some(current) = document.query_selector(".poster.focus").ok().flatten() else {
    focus(document.query_selector(".poster").ok().flatten());
    return;
  };
  let Some(row_el) = current.parent_element() else { return };
  let target = if col != 0 {
    if col > 0 {
      current.next_element_sibling()
    } else {
      current.previous_element_sibling()
    }
  } else {
    let row_target = if row > 0 { row_el.next_element_sibling() } else { row_el.previous_element_sibling() };
    row_target.and_then(|r| r.first_element_child())
  };
  if target.is_some() {
    let _ = current.class_list().remove_1("focus");
    focus(target);
  }
}

fn focus(element: Option<web_sys::Element>) {
  if let Some(element) = element {
    let _ = element.class_list().add_1("focus");
    element.scroll_into_view();
  }
}
