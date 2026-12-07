//! TMDB requests from the TV app.

use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

/// TMDB v4 read token, baked in at build time (`TMDB_TOKEN`); personal sideload only.
const TOKEN: Option<&str> = option_env!("TMDB_TOKEN");
pub const LANGUAGE: &str = "tr-TR";

/// GETs `url` with the TMDB token and returns the body text.
pub async fn get(url: &str) -> Result<String, String> {
  let token = TOKEN.ok_or("TMDB_TOKEN was not set at build time")?;
  let headers = web_sys::Headers::new().map_err(js_error)?;
  headers.set("Authorization", &format!("Bearer {token}")).map_err(js_error)?;
  let init = web_sys::RequestInit::new();
  init.set_headers(&headers);
  let window = web_sys::window().ok_or("no window")?;
  let response: web_sys::Response =
    JsFuture::from(window.fetch_with_str_and_init(url, &init)).await.map_err(js_error)?.dyn_into().map_err(js_error)?;
  if !response.ok() {
    return Err(format!("TMDB answered {}", response.status()));
  }
  let text = JsFuture::from(response.text().map_err(js_error)?).await.map_err(js_error)?;
  Ok(text.as_string().unwrap_or_default())
}

fn js_error(value: JsValue) -> String {
  value.as_string().unwrap_or_else(|| "request failed".into())
}
