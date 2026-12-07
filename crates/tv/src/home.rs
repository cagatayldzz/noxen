//! Home screen: the banner and one poster row per TMDB list in `HOME_ROWS`, each row filled as soon as it loads.

use crate::{
  api, card, focus,
  html::{document, escape},
};
use noxen_tmdb::{endpoint_url, parse_titles, Title, HOME_ROWS};

const SKELETONS: usize = 9;

pub async fn render() {
  let Some(document) = document() else { return };
  let Some(root) = document.get_element_by_id("app") else { return };
  let rows: String = HOME_ROWS
    .iter()
    .enumerate()
    .map(|(index, (label, _))| {
      let ghosts = "<div class=\"ghost\"></div>".repeat(SKELETONS);
      format!("<section class=\"row-block\"><h2>{}</h2><div class=\"row\" id=\"row-{index}\">{ghosts}</div></section>", escape(label))
    })
    .collect();
  root.set_inner_html(&format!(
    "<header class=\"top\"><span class=\"brand\">NOXEN</span></header>\
     <section class=\"hero\"><div class=\"hero-bg\" id=\"hero-bg\"></div><div class=\"hero-shade\"></div>\
     <div class=\"hero-copy\"><h1 id=\"hero-title\"></h1><div class=\"hero-meta\" id=\"hero-meta\"></div><p id=\"hero-overview\"></p></div></section>\
     <main class=\"rows\" id=\"rows\">{rows}</main>"
  ));
  // Every row loads on its own, so the first one shows up without waiting for the others.
  for (index, (_, path)) in HOME_ROWS.iter().enumerate() {
    wasm_bindgen_futures::spawn_local(fill_row(index, path));
  }
}

async fn fill_row(index: usize, path: &'static str) {
  let Some(row) = document().and_then(|d| d.get_element_by_id(&format!("row-{index}"))) else { return };
  match fetch_titles(path).await {
    Ok(titles) => {
      row.set_inner_html(&titles.iter().filter_map(|title| card::html(title, path, "poster")).collect::<String>());
      focus::ensure();
    }
    Err(error) => row.set_inner_html(&format!("<p class=\"error\">{}</p>", escape(&error))),
  }
}

async fn fetch_titles(path: &str) -> Result<Vec<Title>, String> {
  parse_titles(&api::get(&endpoint_url(path, api::LANGUAGE)).await?)
}
