//! Full-screen player: the vidrift.net embed in an iframe over everything else.

use crate::html::{document, escape};
use noxen_tmdb::{player_url, Kind, PLAYER_ORIGIN};
use wasm_bindgen::{prelude::*, JsCast};

const PLAYER: &str = "player";

pub fn is_open() -> bool {
  document().and_then(|d| d.get_element_by_id(PLAYER)).is_some()
}

pub fn close() {
  if let Some(element) = document().and_then(|d| d.get_element_by_id(PLAYER)) {
    element.remove();
  }
}

/// Plays a title in the full-screen player.
pub fn open(kind: Kind, id: u64, title: &str) {
  let Some(document) = document() else { return };
  let Some(root) = document.get_element_by_id("app") else { return };
  close();
  let Ok(layer) = document.create_element("div") else { return };
  layer.set_id(PLAYER);
  // No `sandbox`: the player does not work inside one. `autoplay` and `fullscreen` are required by its docs.
  layer.set_inner_html(&format!("<iframe src=\"{}\" allow=\"autoplay; fullscreen\" allowfullscreen></iframe>", escape(&player_url(kind, id, title))));
  let _ = root.append_child(&layer);
  if let Some(frame) = layer.first_element_child().and_then(|f| f.dyn_into::<web_sys::HtmlElement>().ok()) {
    let _ = frame.focus();
  }
}

/// Listens for messages from the player: its Exit button closes it.
pub fn listen() {
  let handler = Closure::<dyn FnMut(web_sys::MessageEvent)>::new(|event: web_sys::MessageEvent| {
    if event.origin() != PLAYER_ORIGIN {
      return;
    }
    let kind = js_sys::Reflect::get(&event.data(), &"type".into()).ok().and_then(|value| value.as_string());
    if kind.as_deref() == Some("vidrift:exit") {
      close();
    }
  });
  if let Some(window) = web_sys::window() {
    let _ = window.add_event_listener_with_callback("message", handler.as_ref().unchecked_ref());
  }
  handler.forget();
}
