//! Search tab: a menu on the left (the search box, then buttons for trends and genres) and the titles of the chosen
//! button, or of the typed search, on the right. The remote moves the cursor down the menu, Enter picks a button,
//! Right goes into the titles and Left comes back.

use crate::{
  api, card, focus,
  html::{document, escape, sleep},
  nav,
  sound::{self, Cue},
};
use noxen_tmdb::{endpoint_url, parse_titles, search_url};
use std::cell::Cell;
use wasm_bindgen::{prelude::*, JsCast};
use web_sys::Element;

const INPUT: &str = "q";
const PER_ROW: usize = 4;
const MAX_RESULTS: usize = 40;
const PAUSE_MS: i32 = 450;
const KEY_ENTER: u32 = 13;
const KEY_BACK: u32 = 10009;
const KEY_BACKSPACE: u32 = 8;
const KEY_ESCAPE: u32 = 27;
const KEY_LEFT: u32 = 37;
const KEY_UP: u32 = 38;
const KEY_RIGHT: u32 = 39;
const KEY_DOWN: u32 = 40;

/// The buttons of the menu: label and TMDB list.
const MENU: &[(&str, &str)] = &[
  ("Bugün trend", "/trending/all/day"),
  ("Popüler filmler", "/movie/popular"),
  ("Popüler diziler", "/tv/popular"),
  ("Aksiyon", "/discover/movie?with_genres=28&sort_by=popularity.desc"),
  ("Komedi", "/discover/movie?with_genres=35&sort_by=popularity.desc"),
  ("Bilim kurgu", "/discover/movie?with_genres=878&sort_by=popularity.desc"),
  ("Gerilim", "/discover/movie?with_genres=53&sort_by=popularity.desc"),
  ("Romantik", "/discover/movie?with_genres=10749&sort_by=popularity.desc"),
  ("Dram", "/discover/movie?with_genres=18&sort_by=popularity.desc"),
  ("Korku", "/discover/movie?with_genres=27&sort_by=popularity.desc"),
  ("Animasyon", "/discover/movie?with_genres=16&sort_by=popularity.desc"),
  ("Belgesel", "/discover/movie?with_genres=99&sort_by=popularity.desc"),
  ("En çok oy alan filmler", "/movie/top_rated"),
  ("En çok oy alan diziler", "/tv/top_rated"),
  ("Yakında", "/movie/upcoming"),
];

thread_local! {
  /// Bumped on every key typed, every button and every new page; answers of older requests are dropped.
  static GENERATION: Cell<u32> = const { Cell::new(0) };
  /// The button whose titles are shown.
  static SELECTED: Cell<usize> = const { Cell::new(0) };
}

fn set_results(title: &str, html: &str) {
  let Some(document) = document() else { return };
  if let Some(heading) = document.get_element_by_id("s-title") {
    heading.set_text_content(Some(title));
  }
  if let Some(results) = document.get_element_by_id("results") {
    results.set_inner_html(html);
    results.set_scroll_top(0);
  }
}

/// Fills the rows area with the menu and the titles of the first button.
pub fn show() {
  GENERATION.set(GENERATION.get() + 1);
  let Some(rows) = document().and_then(|d| d.get_element_by_id("rows")) else { return };
  let items: String =
    MENU.iter().enumerate().map(|(index, (label, _))| format!("<div class=\"s-item\" data-i=\"{index}\">{}</div>", escape(label))).collect();
  rows.set_inner_html(&format!(
    "<div class=\"s-layout\"><div class=\"s-menu\"><div class=\"search-bar\"><span class=\"search-icon\">{icon}</span>\
     <input id=\"q\" type=\"text\" placeholder=\"Ara\u{2026}\" autocomplete=\"off\" spellcheck=\"false\"></div>{items}</div>\
     <div class=\"s-results\"><h2 id=\"s-title\"></h2><div id=\"results\"></div></div></div>",
    icon = nav::SEARCH_ICON
  ));
  select(0);
}

fn items() -> Vec<Element> {
  let Some(document) = document() else { return Vec::new() };
  let Ok(list) = document.query_selector_all(".s-item") else { return Vec::new() };
  (0..list.length()).filter_map(|index| list.item(index)?.dyn_into().ok()).collect()
}

fn mark(class: &str, index: Option<usize>) {
  for (position, item) in items().iter().enumerate() {
    let _ = item.class_list().toggle_with_force(class, Some(position) == index);
  }
}

fn cursor() -> Option<usize> {
  items().iter().position(|item| item.class_list().contains("cur"))
}

/// Puts the cursor on a button (none: takes it away).
fn set_cursor(index: Option<usize>) {
  mark("cur", index);
  if let Some(item) = index.and_then(|index| items().get(index).cloned()) {
    // Only as far as needed: the menu must not jump so that the button is at its top.
    let options = web_sys::ScrollIntoViewOptions::new();
    options.set_block(web_sys::ScrollLogicalPosition::Nearest);
    item.scroll_into_view_with_scroll_into_view_options(&options);
  }
}

/// Shows the titles of a button.
fn select(index: usize) {
  SELECTED.set(index);
  mark("sel", Some(index));
  if let Some(input) = input() {
    input.set_value("");
  }
  let generation = GENERATION.get() + 1;
  GENERATION.set(generation);
  let (label, path) = MENU[index.min(MENU.len() - 1)];
  set_results(label, "");
  wasm_bindgen_futures::spawn_local(async move {
    let result = api::get(&endpoint_url(path, api::LANGUAGE)).await.and_then(|body| parse_titles(&body));
    if GENERATION.get() == generation {
      show_titles(label, path, result);
    }
  });
}

fn show_titles(heading: &str, path: &str, result: Result<Vec<noxen_tmdb::Title>, String>) {
  match result {
    Ok(titles) => {
      let cards: Vec<String> =
        titles.iter().filter(|title| title.is_playable()).filter_map(|title| card::html(title, path, card::Style::Wide)).take(MAX_RESULTS).collect();
      if cards.is_empty() {
        set_results(heading, "<p class=\"hint\">Sonuç bulunamadı.</p>");
      } else {
        let rows: String =
          cards.chunks(PER_ROW).map(|line| format!("<section class=\"row-block\"><div class=\"row\">{}</div></section>", line.concat())).collect();
        set_results(heading, &rows);
      }
    }
    Err(error) => set_results(heading, &format!("<p class=\"error\">{}</p>", escape(&error))),
  }
}

fn input() -> Option<web_sys::HtmlInputElement> {
  document()?.get_element_by_id(INPUT)?.dyn_into().ok()
}

/// The cursor goes into the search box.
pub fn focus_input() {
  // Only one thing has focus at a time: the box, not a title or a button.
  focus::clear();
  mark("cur", None);
  if let Some(input) = input() {
    let _ = input.focus();
  }
}

pub fn blur() {
  if let Some(input) = input() {
    let _ = input.blur();
  }
}

/// True while the cursor is in the search box (the keys then type instead of moving).
pub fn input_active() -> bool {
  document().and_then(|d| d.active_element()).is_some_and(|element| element.id() == INPUT)
}

/// Down from the search box: the cursor lands on the first button.
pub fn leave_input() {
  blur();
  set_cursor(Some(0));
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
    let (label, path) = MENU[SELECTED.get().min(MENU.len() - 1)];
    let result = api::get(&endpoint_url(path, api::LANGUAGE)).await.and_then(|body| parse_titles(&body));
    if GENERATION.get() == generation {
      show_titles(label, path, result);
    }
    return;
  }
  let result = api::get(&search_url(&query, api::LANGUAGE)).await.and_then(|body| parse_titles(&body));
  if GENERATION.get() == generation {
    show_titles(&format!("\u{201C}{query}\u{201D}"), "", result);
  }
}

/// The remote's keys on the search tab (outside the box). True when the key was used here; the other keys
/// (moving between titles, opening one) are the same as on the other tabs.
pub fn handle(code: u32) -> bool {
  let back_to_menu = || {
    focus::clear();
    set_cursor(Some(SELECTED.get()));
    sound::play(Cue::Move);
  };
  if focus::current().is_some() {
    // In the titles: Left and Up leave them when there is nothing further that way.
    return match code {
      KEY_LEFT | KEY_UP => {
        let (rows, columns) = if code == KEY_LEFT { (0, -1) } else { (-1, 0) };
        if focus::step(rows, columns) {
          sound::play(Cue::Move);
        } else {
          back_to_menu();
        }
        true
      }
      KEY_BACK | KEY_BACKSPACE | KEY_ESCAPE => {
        back_to_menu();
        true
      }
      _ => false,
    };
  }
  let Some(at) = cursor() else { return false };
  match code {
    KEY_UP if at == 0 => {
      mark("cur", None);
      focus_input();
      sound::play(Cue::Move);
    }
    KEY_UP => {
      set_cursor(Some(at - 1));
      sound::play(Cue::Move);
    }
    KEY_DOWN => {
      if at + 1 < MENU.len() {
        set_cursor(Some(at + 1));
        sound::play(Cue::Move);
      }
    }
    KEY_ENTER => {
      sound::play(Cue::Select);
      select(at);
    }
    KEY_RIGHT => {
      let first = document().and_then(|d| d.query_selector("#results .poster").ok().flatten());
      if let Some(first) = first {
        mark("cur", None);
        focus::focus(&first);
        sound::play(Cue::Move);
      }
    }
    KEY_BACK | KEY_BACKSPACE | KEY_ESCAPE => {
      mark("cur", None);
      nav::enter();
      sound::play(Cue::Back);
    }
    KEY_LEFT => {}
    _ => return false,
  }
  true
}
