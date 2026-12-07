//! The tabs' pages: the banner and one poster row per TMDB list of the chosen section, each row filled as soon as it
//! loads. The search tab is in `search.rs`.

use crate::{
  api, card, focus, hero,
  html::{document, escape},
  nav, search,
};
use noxen_tmdb::{endpoint_url, parse_titles, Title, SECTIONS};
use std::cell::Cell;

const SKELETONS: usize = 9;

thread_local! {
  /// Bumped on every tab change, so rows still loading for the old tab are dropped.
  static GENERATION: Cell<u32> = const { Cell::new(0) };
}

/// Builds the page frame (header, banner, rows area) and shows the home tab.
pub fn render() {
  let Some(root) = document().and_then(|d| d.get_element_by_id("app")) else { return };
  root.set_inner_html(&format!(
    "{}<section class=\"hero\"><div class=\"hero-bg\" id=\"hero-bg\"></div><div class=\"hero-shade\"></div>\
     <div class=\"hero-copy\"><h1 id=\"hero-title\"></h1><div class=\"hero-meta\" id=\"hero-meta\"></div><p id=\"hero-overview\"></p></div></section>\
     <main class=\"rows\" id=\"rows\"></main>",
    nav::header_html()
  ));
  nav::start_clock();
  select(nav::HOME_TAB);
}

/// Shows a tab: 0 is the search, `n` is `SECTIONS[n - 1]`.
pub fn select(tab: usize) {
  nav::set_active(tab);
  let generation = GENERATION.get() + 1;
  GENERATION.set(generation);
  hero::clear();
  let Some(document) = document() else { return };
  if let Some(app) = document.get_element_by_id("app") {
    let _ = app.class_list().toggle_with_force("searching", tab == nav::SEARCH_TAB);
  }
  let Some(section) = tab.checked_sub(1).and_then(|index| SECTIONS.get(index)) else { return search::show() };
  let rows: String = section
    .rows
    .iter()
    .enumerate()
    .map(|(index, (label, _))| {
      let ghosts = "<div class=\"ghost\"></div>".repeat(SKELETONS);
      format!("<section class=\"row-block\"><h2>{}</h2><div class=\"row\" id=\"row-{index}\">{ghosts}</div></section>", escape(label))
    })
    .collect();
  if let Some(area) = document.get_element_by_id("rows") {
    area.set_inner_html(&rows);
  }
  // Every row loads on its own, so the first one shows up without waiting for the others.
  for (index, (_, path)) in section.rows.iter().enumerate() {
    wasm_bindgen_futures::spawn_local(fill_row(generation, index, path));
  }
}

async fn fill_row(generation: u32, index: usize, path: &'static str) {
  let result = fetch_titles(path).await;
  if GENERATION.get() != generation {
    return;
  }
  let Some(row) = document().and_then(|d| d.get_element_by_id(&format!("row-{index}"))) else { return };
  match result {
    Ok(titles) => {
      row.set_inner_html(&titles.iter().filter_map(|title| card::html(title, path, "poster")).collect::<String>());
      if nav::in_header() {
        // Focus stays in the header; the banner already shows the first title.
        if hero::is_empty() {
          if let Some(first) = document().and_then(|d| d.query_selector(".poster").ok().flatten()) {
            hero::show(&first);
          }
        }
      } else {
        focus::ensure();
      }
    }
    Err(error) => row.set_inner_html(&format!("<p class=\"error\">{}</p>", escape(&error))),
  }
}

async fn fetch_titles(path: &str) -> Result<Vec<Title>, String> {
  parse_titles(&api::get(&endpoint_url(path, api::LANGUAGE)).await?)
}
