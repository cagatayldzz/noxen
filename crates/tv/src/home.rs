//! The tabs' pages: the banner and one poster row per TMDB list (or account list) of the chosen page, each row filled
//! as soon as it loads. The search tab is in `search.rs`, the profile card in `profile.rs`.

use crate::{
  api, card, focus,
  html::{document, escape},
  library, nav, profile, search, slider,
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

/// Builds the page frame (header, banner, rows area) and shows the home tab.
pub fn render() {
  let Some(root) = document().and_then(|d| d.get_element_by_id("app")) else { return };
  // One scrolling page: the header, the slider and the rows move together, so scrolling down leaves the top behind.
  root.set_inner_html(&format!(
    "<div id=\"page\">{}<section class=\"hero\" id=\"hero\"><div class=\"hero-bg\" id=\"hero-bg\"></div><div class=\"hero-shade\"></div>\
     <div class=\"hero-copy\"><h1 id=\"hero-title\"></h1><div class=\"hero-meta\" id=\"hero-meta\"></div>\
     <p id=\"hero-overview\"></p><div class=\"hero-cta\"><span class=\"cta-play\">\u{25B6}&nbsp; Aç</span></div></div>\
     <div class=\"hero-dots\" id=\"hero-dots\"></div></section>\
     <main class=\"rows\" id=\"rows\"></main></div>",
    nav::header_html()
  ));
  select(nav::HOME_TAB);
}

/// The rows of a tab: personal rows first on the home tab (the account's lists and what was watched).
fn page_rows(tab: usize) -> Vec<(String, String)> {
  if tab == nav::PROFILE_TAB {
    return profile::rows();
  }
  let Some(section) = tab.checked_sub(1).and_then(|index| SECTIONS.get(index)) else { return Vec::new() };
  let mut rows: Vec<(String, String)> = section.rows.iter().map(|(label, path)| (label.to_string(), path.to_string())).collect();
  if tab == nav::HOME_TAB {
    // Like a storefront: the top 10 first, then what is yours, then the rest.
    let mut personal = Vec::new();
    if crate::store::session().is_some() {
      personal.push(("İzleme listem".to_string(), library::WATCHLIST.to_string()));
      personal.push(("Favorilerim".to_string(), library::FAVORITES.to_string()));
    }
    personal.push(("İzlediklerim".to_string(), library::WATCHED.to_string()));
    let at = 1.min(rows.len());
    rows.splice(at..at, personal);
  }
  rows
}

/// Shows a tab: 0 is the search, then the sections, the last one is the profile.
pub fn select(tab: usize) {
  nav::set_active(tab);
  let generation = GENERATION.get() + 1;
  GENERATION.set(generation);
  slider::clear();
  focus::reset();
  let Some(document) = document() else { return };
  let full = tab == nav::SEARCH_TAB || tab == nav::PROFILE_TAB;
  if let Some(app) = document.get_element_by_id("app") {
    let _ = app.class_list().toggle_with_force("searching", full);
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
        "<section class=\"row-block\" id=\"block-{index}\"><h2>{}</h2><div class=\"row\" id=\"row-{index}\">{ghosts}</div></section>",
        escape(label)
      )
    })
    .collect();
  if let Some(area) = document.get_element_by_id("rows") {
    area.set_inner_html(&format!("{top}{blocks}"));
  }
  focus::scroll_top();
  // Every row loads on its own, so the first one shows up without waiting for the others.
  for (index, (_, path)) in rows.into_iter().enumerate() {
    wasm_bindgen_futures::spawn_local(fill_row(generation, index, path, tab == nav::PROFILE_TAB));
  }
}

async fn fill_row(generation: u32, index: usize, path: String, keep_empty: bool) {
  let result = if path.starts_with('@') {
    library::load(&path).await.map(|(titles, total)| {
      profile::set_stat(&path, total);
      titles
    })
  } else {
    fetch_titles(&path).await
  };
  if GENERATION.get() != generation {
    return;
  }
  let Some(document) = document() else { return };
  let Some(row) = document.get_element_by_id(&format!("row-{index}")) else { return };
  match result {
    Ok(titles) => {
      let cards: String = if path == TOP_TEN {
        let mut rank = 0;
        let mut html = String::new();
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

      if cards.is_empty() && path.starts_with('@') {
        // An empty personal row is hidden on the home tab and explained on the profile.
        if keep_empty {
          row.set_inner_html("<p class=\"hint\">Henüz bir şey yok.</p>");
        } else if let Some(block) = document.get_element_by_id(&format!("block-{index}")) {
          block.remove();
        }
        return;
      }
      row.set_inner_html(&cards);
      // The slider shows the first row's titles (the week's top ten on the home tab).
      if index == 0 && !keep_empty {
        slider::start(&titles, &path);
      }
      if !nav::in_header() && !slider::focused() {
        focus::settle();
      }
    }
    Err(error) => row.set_inner_html(&format!("<p class=\"error\">{}</p>", escape(&error))),
  }
}

async fn fetch_titles(path: &str) -> Result<Vec<Title>, String> {
  parse_titles(&api::get(&endpoint_url(path, api::LANGUAGE)).await?)
}
