//! Home screen: one poster row per TMDB list in `HOME_ROWS`.

use noxen_tmdb::{endpoint_url, image_url, parse_titles, Title, HOME_ROWS};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

/// TMDB v4 read access token, baked in at build time (`TMDB_TOKEN`); personal sideload only.
const TOKEN: Option<&str> = option_env!("TMDB_TOKEN");
const LANGUAGE: &str = "tr-TR";

pub async fn render() {
  let Some(document) = web_sys::window().and_then(|w| w.document()) else { return };
  let Some(root) = document.get_element_by_id("app") else { return };
  root.set_inner_html("");
  for (label, path) in HOME_ROWS {
    match fetch_titles(path).await {
      Ok(titles) => {
        let html = row_html(label, &titles);
        let _ = root.insert_adjacent_html("beforeend", &html);
      }
      Err(error) => {
        let _ = root.insert_adjacent_html("beforeend", &format!("<p class=\"error\">{label}: {}</p>", escape(&error)));
      }
    }
  }
  if let Some(first) = document.query_selector(".poster").ok().flatten() {
    let _ = first.class_list().add_1("focus");
  }
}

fn row_html(label: &str, titles: &[Title]) -> String {
  let posters: String = titles
    .iter()
    .filter_map(|title| {
      let poster = title.poster_path.as_deref()?;
      Some(format!(
        "<div class=\"poster\" data-id=\"{}\"><img src=\"{}\" alt=\"\"><span>{}</span></div>",
        title.id,
        image_url(poster, "w342"),
        escape(&title.title)
      ))
    })
    .collect();
  format!("<section class=\"row-block\"><h2>{}</h2><div class=\"row\">{posters}</div></section>", escape(label))
}

async fn fetch_titles(path: &str) -> Result<Vec<Title>, String> {
  let token = TOKEN.ok_or("TMDB_TOKEN was not set at build time")?;
  let headers = web_sys::Headers::new().map_err(js_error)?;
  headers.set("Authorization", &format!("Bearer {token}")).map_err(js_error)?;
  let init = web_sys::RequestInit::new();
  init.set_headers(&headers);
  let window = web_sys::window().ok_or("no window")?;
  let request = window.fetch_with_str_and_init(&endpoint_url(path, LANGUAGE), &init);
  let response: web_sys::Response = JsFuture::from(request).await.map_err(js_error)?.dyn_into().map_err(js_error)?;
  let text = JsFuture::from(response.text().map_err(js_error)?).await.map_err(js_error)?;
  parse_titles(&text.as_string().unwrap_or_default())
}

fn js_error(value: JsValue) -> String {
  value.as_string().unwrap_or_else(|| "request failed".into())
}

fn escape(text: &str) -> String {
  text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
