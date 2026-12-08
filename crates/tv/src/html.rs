//! Small DOM helpers shared by the screens.

pub fn document() -> Option<web_sys::Document> {
  web_sys::window().and_then(|window| window.document())
}

/// Escapes text for use in HTML content and in double-quoted attributes.
pub fn escape(text: &str) -> String {
  text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Waits `milliseconds` without blocking the page.
pub async fn sleep(milliseconds: i32) {
  let promise = js_sys::Promise::new(&mut |resolve, _| {
    if let Some(window) = web_sys::window() {
      let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, milliseconds);
    }
  });
  let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
}
