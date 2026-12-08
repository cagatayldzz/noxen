//! The tabs' pages: one row per TMDB list (or list kept on the TV) of the chosen page, each row filled as soon as it
//! loads. The row that has focus opens up (see `card.rs` and `style.css`). The search tab is in `search.rs`, the profile
//! page in `profile.rs`.

use crate::{
  api, card, focus,
  html::{document, escape},
  library, nav, profile, search, store,
};
use noxen_tmdb::{endpoint_url, parse_titles, Title, SECTIONS};
use std::cell::Cell;

const SKELETONS: usize = 9;
/// The list shown as the numbered "İlk 10" row.
const TOP_TEN: &str = "/trending/all/week";
/// Posters per row: a TMDB page has 20, and every poster is an image the TV has to decode and keep in memory.
const MAX_PER_ROW: usize = 14;

thread_local! {
  /// Bumped on every tab change, so rows still loading for the old tab are dropped.
  static GENERATION: Cell<u32> = const { Cell::new(0) };
}

pub fn generation() -> u32 {
  GENERATION.get()
}

/// Builds the page frame (header, rows area) and shows the home tab.
pub fn render() {
  let Some(root) = document().and_then(|d| d.get_element_by_id("app")) else { return };
  root.set_inner_html(&format!("{}<div id=\"page\"><main class=\"rows\" id=\"rows\"></main></div>", nav::header_html()));
  select(nav::HOME_TAB);
}

/// The rows of a tab (label, list): the home tab also has what was left in the middle and what was watched.
fn page_rows(tab: usize) -> Vec<(String, String)> {
  if tab == nav::PROFILE_TAB {
    return Vec::new();
  }
  let Some(section) = tab.checked_sub(1).and_then(|index| SECTIONS.get(index)) else { return Vec::new() };
  let mut rows: Vec<(String, String)> = section.rows.iter().map(|(label, path)| (label.to_string(), path.to_string())).collect();
  if tab == nav::HOME_TAB {
    // The watchlist and favorites live on the profile tab.
    let at = 1.min(rows.len());
    rows.insert(at, ("İzlediklerim".to_string(), library::WATCHED.to_string()));
    if !store::continuing().is_empty() {
      rows.insert(0, ("İzlemeye Devam Edin".to_string(), library::CONTINUE.to_string()));
    }
  }
  rows
}

/// Shows a tab: 0 is the search, then the sections, the last one is the profile.
pub fn select(tab: usize) {
  nav::set_active(tab);
  let generation = GENERATION.get() + 1;
  GENERATION.set(generation);
  focus::reset();
  let Some(document) = document() else { return };
  // The search and profile pages are plain grids: their cards do not open up.
  let plain = tab == nav::SEARCH_TAB || tab == nav::PROFILE_TAB;
  if let Some(app) = document.get_element_by_id("app") {
    let _ = app.class_list().toggle_with_force("plain", plain);
  }
  if tab == nav::SEARCH_TAB {
    return search::show();
  }
  let rows = page_rows(tab);
  let top = if tab == nav::PROFILE_TAB { profile::top_html() } else { String::new() };
  let blocks: String = rows
    .iter()
    .enumerate()
    .map(|(index, (label, _))| {
      let ghosts = "<div class=\"ghost\"></div>".repeat(SKELETONS);
      format!(
        "<section class=\"row-block\" id=\"block-{index}\"><h2>{}</h2><div class=\"row\" id=\"row-{index}\">{ghosts}</div>\
         <div class=\"row-info\"><div class=\"ri-meta\"></div><p class=\"ri-text\"></p></div></section>",
        escape(label)
      )
    })
    .collect();
  if let Some(area) = document.get_element_by_id("rows") {
    area.set_inner_html(&format!("{top}{blocks}"));
  }
  focus::scroll_top();
  if tab == nav::PROFILE_TAB {
    profile::start(generation);
  }
  // Every row loads on its own, so the first one shows up without waiting for the others.
  for (index, (_, path)) in rows.into_iter().enumerate() {
    wasm_bindgen_futures::spawn_local(fill_row(generation, index, path));
  }
}

async fn fill_row(generation: u32, index: usize, path: String) {
  let result = if path.starts_with('@') { library::load(&path).await.map(|(titles, _)| titles) } else { fetch_titles(&path).await };
  if GENERATION.get() != generation {
    return;
  }
  let Some(document) = document() else { return };
  let Some(row) = document.get_element_by_id(&format!("row-{index}")) else { return };
  match result {
    Ok(titles) => {
      let cards: String = if path == TOP_TEN {
        let mut html = String::new();
        let mut rank = 0;
        for title in &titles {
          if rank == 10 {
            break;
          }
          if let Some(card) = card::html(title, &path, card::Style::Ranked(rank + 1)) {
            html += &card;
            rank += 1;
          }
        }
        html
      } else {
        titles.iter().filter_map(|title| card::html(title, &path, card::Style::Wide)).take(MAX_PER_ROW).collect()
      };
      if cards.is_empty() {
        // An empty personal row is hidden.
        if let Some(block) = document.get_element_by_id(&format!("block-{index}")) {
          block.remove();
        }
        return;
      }
      row.set_inner_html(&cards);
      if !nav::in_header() {
        focus::settle();
      }
    }
    Err(error) => row.set_inner_html(&format!("<p class=\"error\">{}</p>", escape(&error))),
  }
}

async fn fetch_titles(path: &str) -> Result<Vec<Title>, String> {
  parse_titles(&api::get(&endpoint_url(path, api::LANGUAGE)).await?)
}
