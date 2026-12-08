//! The big banner behind the rows: it shows the backdrop, title and summary of the poster that has focus.

use crate::html::{document, sleep};
use std::cell::Cell;
use wasm_bindgen::JsCast;

/// How long focus must rest on a poster before the banner changes: rapid presses skip the banner work.
const SETTLE_MS: i32 = 140;

thread_local! {
  static LATEST: Cell<u32> = const { Cell::new(0) };
}

/// Updates the banner once focus has rested on `poster` (at once when the banner is empty).
pub fn show_soon(poster: &web_sys::Element) {
  let token = LATEST.get() + 1;
  LATEST.set(token);
  if is_empty() {
    return show(poster);
  }
  let poster = poster.clone();
  wasm_bindgen_futures::spawn_local(async move {
    sleep(SETTLE_MS).await;
    if LATEST.get() == token && poster.is_connected() {
      show(&poster);
    }
  });
}

fn set_text(id: &str, text: &str) {
  if let Some(element) = document().and_then(|d| d.get_element_by_id(id)) {
    element.set_text_content(Some(text));
  }
}

/// Shows the title described by the `data-*` attributes of `poster`.
pub fn show(poster: &web_sys::Element) {
  let Some(poster) = poster.dyn_ref::<web_sys::HtmlElement>() else { return };
  let data = poster.dataset();
  let get = |name: &str| data.get(name).unwrap_or_default();
  set_text("hero-title", &get("title"));
  set_text("hero-meta", &get("meta"));
  set_text("hero-overview", &get("overview"));
  let Some(document) = document() else { return };
  let Some(background) = document.get_element_by_id("hero-bg").and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok()) else { return };
  let backdrop = get("backdrop");
  if backdrop.is_empty() || background.get_attribute("data-current").as_deref() == Some(backdrop.as_str()) {
    return;
  }
  let _ = background.set_attribute("data-current", &backdrop);
  let _ = background.style().set_property("background-image", &format!("url({backdrop})"));
  // Restart the fade-in animation for the new image.
  let _ = background.class_list().remove_1("in");
  let _ = background.offset_width();
  let _ = background.class_list().add_1("in");
}

/// True while the banner has no title (nothing was shown yet).
pub fn is_empty() -> bool {
  document().and_then(|d| d.get_element_by_id("hero-title")).and_then(|e| e.text_content()).unwrap_or_default().is_empty()
}

/// Empties the banner, for a new tab.
pub fn clear() {
  LATEST.set(LATEST.get() + 1);
  for id in ["hero-title", "hero-meta", "hero-overview"] {
    set_text(id, "");
  }
  if let Some(background) = document().and_then(|d| d.get_element_by_id("hero-bg")) {
    let _ = background.remove_attribute("data-current");
    let _ = background.remove_attribute("style");
    let _ = background.class_list().remove_1("in");
  }
}
