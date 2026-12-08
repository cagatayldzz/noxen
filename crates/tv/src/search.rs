//! Search tab: a search box and the results as poster rows (typing searches after a short pause).

use crate::{
  api, card, focus,
  html::{document, escape, sleep},
  nav,
};
use noxen_tmdb::{endpoint_url, parse_titles, search_url};
use std::cell::Cell;
use wasm_bindgen::{prelude::*, JsCast};

const INPUT: &str = "q";
const PER_ROW: usize = 8;
const MAX_RESULTS: usize = 40;
const PAUSE_MS: i32 = 450;
const TRENDING: &str = "/trending/all/day";
const EMPTY_HINT: &str = "<p class=\"hint\">Aramak için yazın, sonuçlara aşağı okla geçin.</p>";

thread_local! {
  /// Bumped on every key typed and every search; answers of older ones are dropped.
  static GENERATION: Cell<u32> = const { Cell::new(0) };
}

fn set_results(html: &str) {
  if let Some(results) = document().and_then(|d| d.get_element_by_id("results")) {
    results.set_inner_html(html);
  }
}

/// Fills the rows area with the search box.
pub fn show() {
  GENERATION.set(GENERATION.get() + 1);
  let Some(rows) = document().and_then(|d| d.get_element_by_id("rows")) else { return };
  rows.set_inner_html(&format!(
    "<div class=\"search-bar\"><span class=\"search-icon\">{icon}</span>\
     <input id=\"q\" type=\"text\" placeholder=\"Film veya dizi ara\u{2026}\" autocomplete=\"off\" spellcheck=\"false\"></div>\
     <div id=\"results\"></div>",
    icon = nav::SEARCH_ICON
  ));
  let generation = GENERATION.get();
  wasm_bindgen_futures::spawn_local(suggest(generation));
}

/// The empty state: today's trending titles, so the page is never a blank screen.
async fn suggest(generation: u32) {
  let result = api::get(&endpoint_url(TRENDING, api::LANGUAGE)).await.and_then(|body| parse_titles(&body));
  if GENERATION.get() != generation {
    return;
  }
  let Ok(titles) = result else {
    return set_results(EMPTY_HINT);
  };
  let cards: String = titles
    .iter()
    .filter(|title| title.is_playable())
    .filter_map(|title| card::html(title, TRENDING, card::Style::Poster))
    .take(PER_ROW + 2)
    .collect();
  set_results(&format!(
    "{EMPTY_HINT}\
     <section class=\"row-block\"><h2>Bugün trend</h2><div class=\"row\">{cards}</div></section>"
  ));
}

fn input() -> Option<web_sys::HtmlInputElement> {
  document()?.get_element_by_id(INPUT)?.dyn_into().ok()
}

pub fn focus_input() {
  // Only one thing has focus at a time: the box, not a poster.
  focus::clear();
  if let Some(input) = input() {
    let _ = input.focus();
  }
}

pub fn blur() {
  if let Some(input) = input() {
    let _ = input.blur();
  }
}

/// True while the cursor is in the search box (the keys then type instead of moving focus).
pub fn input_active() -> bool {
  document().and_then(|d| d.active_element()).is_some_and(|element| element.id() == INPUT)
}

/// Focuses the first result. False when there are none.
pub fn focus_results() -> bool {
  match document().and_then(|d| d.query_selector("#results .poster").ok().flatten()) {
    Some(first) => {
      focus::focus(&first);
      true
    }
    None => false,
  }
}

/// Searches right away (Enter in the box).
pub fn search_now() {
  let Some(input) = input() else { return };
  let generation = GENERATION.get() + 1;
  GENERATION.set(generation);
  wasm_bindgen_futures::spawn_local(run(generation, input.value()));
}

/// Listens for typing anywhere; only the search box matters.
pub fn install() {
  let handler = Closure::<dyn FnMut(web_sys::Event)>::new(|event: web_sys::Event| {
    let is_box = event.target().and_then(|target| target.dyn_into::<web_sys::Element>().ok()).is_some_and(|element| element.id() == INPUT);
    if !is_box {
      return;
    }
    let generation = GENERATION.get() + 1;
    GENERATION.set(generation);
    wasm_bindgen_futures::spawn_local(async move {
      sleep(PAUSE_MS).await;
      if GENERATION.get() == generation {
        if let Some(input) = input() {
          run(generation, input.value()).await;
        }
      }
    });
  });
  if let Some(document) = document() {
    let _ = document.add_event_listener_with_callback("input", handler.as_ref().unchecked_ref());
  }
  handler.forget();
}

async fn run(generation: u32, query: String) {
  let query = query.trim().to_string();
  if query.is_empty() {
    suggest(generation).await;
    return;
  }
  let result = api::get(&search_url(&query, api::LANGUAGE)).await.and_then(|body| parse_titles(&body));
  if GENERATION.get() != generation {
    return;
  }
  match result {
    Ok(titles) => {
      let cards: Vec<String> =
        titles.iter().filter(|title| title.is_playable()).filter_map(|title| card::html(title, "", card::Style::Poster)).take(MAX_RESULTS).collect();
      if cards.is_empty() {
        set_results(&format!("<p class=\"hint\">\u{201C}{}\u{201D} için sonuç bulunamadı.</p>", escape(&query)));
      } else {
        let rows: String =
          cards.chunks(PER_ROW).map(|chunk| format!("<section class=\"row-block\"><div class=\"row\">{}</div></section>", chunk.concat())).collect();
        set_results(&rows);
      }
    }
    Err(error) => set_results(&format!("<p class=\"error\">{}</p>", escape(&error))),
  }
}
