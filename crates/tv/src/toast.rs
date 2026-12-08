//! A short message over everything ("Favorilere eklendi").

use crate::html::document;
use wasm_bindgen::JsCast;

pub fn show(text: &str) {
  let Some(document) = document() else { return };
  let note = match document.get_element_by_id("toast") {
    Some(note) => note,
    None => {
      let (Ok(note), Some(root)) = (document.create_element("div"), document.get_element_by_id("app")) else { return };
      note.set_id("toast");
      let _ = root.append_child(&note);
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
