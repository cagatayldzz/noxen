//! Small DOM helpers shared by the screens.

pub fn document() -> Option<web_sys::Document> {
  web_sys::window().and_then(|window| window.document())
}

/// Escapes text for use in HTML content and in double-quoted attributes.
pub fn escape(text: &str) -> String {
  text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
