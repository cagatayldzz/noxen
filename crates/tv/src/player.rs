//! Full-screen player: the vidrift.net embed in an iframe over everything else.

use crate::html::{document, escape};
use noxen_tmdb::{player_url, Kind, PLAYER_ORIGIN};
use std::cell::Cell;
use wasm_bindgen::{prelude::*, JsCast};

const PLAYER: &str = "player";
const SKIP_SECONDS: f64 = 10.0;
const VOLUME_STEP: f64 = 0.1;

thread_local! {
  static PAUSED: Cell<bool> = const { Cell::new(false) };
  static VOLUME: Cell<f64> = const { Cell::new(1.0) };
}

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
  // Keyboard focus stays on this page (the iframe is never focused), so the remote's keys reach `keys.rs` and
  // control the player through messages: the player itself has no remote navigation.
  PAUSED.set(false);
  VOLUME.set(1.0);
}

/// Listens for messages from the player: its Exit button closes it.
pub fn listen() {
  let handler = Closure::<dyn FnMut(web_sys::MessageEvent)>::new(|event: web_sys::MessageEvent| {
    if event.origin() != PLAYER_ORIGIN {
      return;
    }
    let kind = js_sys::Reflect::get(&event.data(), &"type".into()).ok().and_then(|value| value.as_string());
    match kind.as_deref() {
      Some("vidrift:exit") => close(),
      Some("vidrift:paused") => PAUSED.set(true),
      Some("vidrift:unpaused") => PAUSED.set(false),
      _ => {}
    }
  });
  if let Some(window) = web_sys::window() {
    let _ = window.add_event_listener_with_callback("message", handler.as_ref().unchecked_ref());
  }
  handler.forget();
}

/// Sends a command to the player (`vidrift:*` message with extra number fields).
fn send(kind: &str, fields: &[(&str, f64)]) {
  let Some(frame) =
    document().and_then(|d| d.query_selector("#player iframe").ok().flatten()).and_then(|f| f.dyn_into::<web_sys::HtmlIFrameElement>().ok())
  else {
    return;
  };
  let Some(window) = frame.content_window() else { return };
  let message = js_sys::Object::new();
  let _ = js_sys::Reflect::set(&message, &"type".into(), &kind.into());
  for (name, value) in fields {
    let _ = js_sys::Reflect::set(&message, &(*name).into(), &(*value).into());
  }
  let _ = window.post_message(&message, PLAYER_ORIGIN);
}

/// A short note over the picture ("+10 sn", "Ses 70%").
fn toast(text: &str) {
  let Some(layer) = document().and_then(|d| d.get_element_by_id(PLAYER)) else { return };
  let note = match document().and_then(|d| d.get_element_by_id("player-toast")) {
    Some(note) => note,
    None => {
      let Some(note) = document().and_then(|d| d.create_element("div").ok()) else { return };
      note.set_id("player-toast");
      let _ = layer.append_child(&note);
      note
    }
  };
  note.set_text_content(Some(text));
  // Restart the fade-out animation.
  let _ = note.class_list().remove_1("show");
  if let Some(element) = note.dyn_ref::<web_sys::HtmlElement>() {
    let _ = element.offset_width();
  }
  let _ = note.class_list().add_1("show");
}

/// Enter: pause or resume.
pub fn toggle() {
  if PAUSED.get() {
    send("vidrift:play", &[]);
    PAUSED.set(false);
    toast("\u{25B6}  Oynatılıyor");
  } else {
    send("vidrift:pause", &[]);
    PAUSED.set(true);
    toast("\u{23F8}  Duraklatıldı");
  }
}

/// Left and right: jump back or forward by `direction` times 10 seconds.
pub fn skip(direction: i32) {
  let seconds = SKIP_SECONDS * f64::from(direction);
  send("vidrift:skip", &[("seconds", seconds)]);
  toast(&if direction > 0 { format!("+{SKIP_SECONDS:.0} sn  \u{23E9}") } else { format!("\u{23EA}  -{SKIP_SECONDS:.0} sn") });
}

/// Up and down: volume in steps of 10%.
pub fn volume(direction: i32) {
  let volume = (VOLUME.get() + VOLUME_STEP * f64::from(direction)).clamp(0.0, 1.0);
  VOLUME.set(volume);
  send("vidrift:set", &[("volume", volume)]);
  toast(&format!("Ses  %{:.0}", volume * 100.0));
}
