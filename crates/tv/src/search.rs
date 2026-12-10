//! Search tab: an on-screen keyboard and a list of suggestions on the left, the titles on the right. The remote moves the
//! cursor over the keys, Enter types the letter, Right goes into the titles and Left comes back.

use crate::{
  api, card, focus,
  html::{document, escape, sleep},
  nav,
  sound::{self, Cue},
  store,
};
use noxen_tmdb::{endpoint_url, parse_titles, search_url, Title};
use std::cell::{Cell, RefCell};
use wasm_bindgen::JsCast;
use web_sys::Element;

const PAUSE_MS: i32 = 350;
const PER_ROW: usize = 4;
const MAX_RESULTS: usize = 40;
const SUGGESTIONS: usize = 6;
const COLUMNS: usize = 6;
const DEFAULT_HEADING: &str = "Aramalarınıza Uygun Öneriler";
const KEY_ENTER: u32 = 13;
const KEY_BACK: u32 = 10009;
const KEY_BACKSPACE: u32 = 8;
const KEY_ESCAPE: u32 = 27;
const KEY_LEFT: u32 = 37;
const KEY_UP: u32 = 38;
const KEY_RIGHT: u32 = 39;
const KEY_DOWN: u32 = 40;

/// The key rows (after the space and delete keys).
const LETTERS: [&str; 7] = ["abcçde", "fgğhıi", "jklmno", "öpqrsş", "tuüvwx", "yz1234", "567890"];
/// Rows of keys: the space row and the letter rows.
const KEY_ROWS: usize = LETTERS.len() + 1;

/// What the suggestions list offers while nothing is typed: label and TMDB list.
const CATEGORIES: &[(&str, &str)] = &[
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
const DEFAULT_LIST: &str = "/trending/all/day";

thread_local! {
  /// Bumped on every key typed, every list picked and every new page; answers of older requests are dropped.
  static GENERATION: Cell<u32> = const { Cell::new(0) };
  /// What is typed.
  static QUERY: RefCell<String> = const { RefCell::new(String::new()) };
  /// The key under the cursor: row and column.
  static KEY_AT: Cell<(usize, usize)> = const { Cell::new((1, 0)) };
}

/// Fills the rows area with the keyboard, the suggestions and the titles.
pub fn show() {
  GENERATION.set(GENERATION.get() + 1);
  QUERY.with(|query| query.borrow_mut().clear());
  KEY_AT.set((1, 0));
  let Some(rows) = document().and_then(|d| d.get_element_by_id("rows")) else { return };
  let mut keys = String::from(
    "<div class=\"key wide\" data-r=\"0\" data-c=\"0\" data-w=\"3\" data-act=\"space\">\u{2423}</div>\
     <div class=\"key wide\" data-r=\"0\" data-c=\"3\" data-w=\"3\" data-act=\"back\">\u{232B}</div>",
  );
  for (row, letters) in LETTERS.iter().enumerate() {
    for (column, letter) in letters.chars().enumerate() {
      keys += &format!("<div class=\"key\" data-r=\"{}\" data-c=\"{column}\" data-w=\"1\" data-ch=\"{letter}\">{letter}</div>", row + 1);
    }
  }
  rows.set_inner_html(&format!(
    "<div class=\"s-layout\"><div class=\"s-left\"><div class=\"kb\">{keys}</div><div class=\"sg\" id=\"sg\"></div></div>\
     <div class=\"s-right\"><div class=\"s-query\" id=\"s-query\">{DEFAULT_HEADING}</div><div id=\"results\"></div></div></div>"
  ));
  set_suggestions(&empty_query_suggestions());
  let generation = GENERATION.get();
  wasm_bindgen_futures::spawn_local(async move { load_list(generation, DEFAULT_LIST, DEFAULT_HEADING).await });
}

/// What the suggestions list holds: (label, `data-path` of a list or `data-q` of a search).
type Suggestion = (String, &'static str, String);

fn empty_query_suggestions() -> Vec<Suggestion> {
  store::recent_searches()
    .into_iter()
    .map(|query| (query.clone(), "recent", query))
    .chain(CATEGORIES.iter().map(|(label, path)| (label.to_string(), "path", path.to_string())))
    .collect()
}

fn set_suggestions(items: &[Suggestion]) {
  let Some(list) = document().and_then(|d| d.get_element_by_id("sg")) else { return };
  let focused = suggestions().iter().position(|item| item.class_list().contains("cur"));
  let mut html = String::new();
  if items.first().is_some_and(|(_, attribute, _)| *attribute == "recent") {
    html.push_str(r#"<div class="s-recent-heading">Recent searches</div>"#);
  }
  for (label, attribute, value) in items {
    html += &format!(r#"<div class="s-item" data-{attribute}="{}">{}</div>"#, escape(value), escape(label));
  }
  list.set_inner_html(&html);
  list.set_scroll_top(0);
  match (focused, items.len()) {
    (Some(index), 1..) => set_suggestion(index.min(items.len() - 1)),
    (Some(_), 0) => enter(),
    _ => {}
  }
}

fn set_heading(text: &str, with_icon: bool) {
  if let Some(heading) = document().and_then(|d| d.get_element_by_id("s-query")) {
    heading.set_inner_html(&if with_icon {
      format!("<span class=\"search-icon\">{}</span>{}", nav::SEARCH_ICON, escape(text))
    } else {
      escape(text)
    });
  }
}

fn set_results(html: &str) {
  if let Some(results) = document().and_then(|d| d.get_element_by_id("results")) {
    results.set_inner_html(html);
    results.set_scroll_top(0);
  }
}

fn show_titles(titles: &[Title], path: &str) {
  let cards: Vec<String> =
    titles.iter().filter(|title| title.is_playable()).filter_map(|title| card::html(title, path, card::Style::Tile)).take(MAX_RESULTS).collect();
  if cards.is_empty() {
    set_results("<p class=\"none\">Aramanızla eşleşen bir sonuç yok.</p>");
  } else {
    let rows: String =
      cards.chunks(PER_ROW).map(|line| format!("<section class=\"row-block\"><div class=\"row\">{}</div></section>", line.concat())).collect();
    set_results(&rows);
  }
}

async fn load_list(generation: u32, path: &str, heading: &str) {
  let result = api::get(&endpoint_url(path, api::LANGUAGE)).await.and_then(|body| parse_titles(&body));
  if GENERATION.get() != generation || nav::active() != nav::SEARCH_TAB {
    return;
  }
  set_heading(heading, false);
  match result {
    Ok(titles) => show_titles(&titles, path),
    Err(error) => set_results(&format!("<p class=\"error\">{}</p>", escape(&error))),
  }
}

/// Searches for what is typed (or shows the default list when nothing is).
async fn run(generation: u32) {
  if nav::active() != nav::SEARCH_TAB {
    return;
  }
  let query = QUERY.with(|query| query.borrow().trim().to_string());
  if query.is_empty() {
    return load_list(generation, DEFAULT_LIST, DEFAULT_HEADING).await;
  }
  let result = api::get(&search_url(&query, api::LANGUAGE)).await.and_then(|body| parse_titles(&body));
  if GENERATION.get() != generation || nav::active() != nav::SEARCH_TAB {
    return;
  }
  set_heading(&query, true);
  match result {
    Ok(titles) => {
      store::remember_search(&query);
      let names: Vec<Suggestion> =
        titles.iter().filter(|title| title.is_playable()).take(SUGGESTIONS).map(|title| (title.title.clone(), "q", title.title.clone())).collect();
      set_suggestions(&names);
      show_titles(&titles, "");
    }
    Err(error) => set_results(&format!("<p class=\"error\">{}</p>", escape(&error))),
  }
}

/// The typed text changed: shows it and searches once typing pauses.
fn typed() {
  let generation = GENERATION.get() + 1;
  GENERATION.set(generation);
  let query = QUERY.with(|query| query.borrow().clone());
  if query.is_empty() {
    set_heading(DEFAULT_HEADING, false);
    set_suggestions(&empty_query_suggestions());
  } else {
    set_heading(&query, true);
  }
  wasm_bindgen_futures::spawn_local(async move {
    sleep(PAUSE_MS).await;
    if GENERATION.get() == generation {
      run(generation).await;
    }
  });
}

fn all(selector: &str) -> Vec<Element> {
  let Some(document) = document() else { return Vec::new() };
  let Ok(list) = document.query_selector_all(selector) else { return Vec::new() };
  (0..list.length()).filter_map(|index| list.item(index)?.dyn_into().ok()).collect()
}

fn number(element: &Element, name: &str) -> usize {
  element.get_attribute(name).and_then(|value| value.parse().ok()).unwrap_or(0)
}

/// The key that covers a row and column.
fn key_at(row: usize, column: usize) -> Option<Element> {
  all(".key")
    .into_iter()
    .find(|key| number(key, "data-r") == row && (number(key, "data-c")..number(key, "data-c") + number(key, "data-w")).contains(&column))
}

fn clear_cursor() {
  for element in all(".key.cur, .s-item.cur") {
    let _ = element.class_list().remove_1("cur");
  }
}

fn set_key(row: usize, column: usize) {
  clear_cursor();
  focus::clear();
  if let Some(key) = key_at(row, column) {
    let _ = key.class_list().add_1("cur");
    KEY_AT.set((row, column));
  }
}

fn suggestions() -> Vec<Element> {
  all(".s-item")
}

fn set_suggestion(index: usize) {
  clear_cursor();
  focus::clear();
  if let Some(item) = suggestions().get(index) {
    let _ = item.class_list().add_1("cur");
    let options = web_sys::ScrollIntoViewOptions::new();
    options.set_block(web_sys::ScrollLogicalPosition::Nearest);
    item.scroll_into_view_with_scroll_into_view_options(&options);
  }
}

/// The cursor goes onto the keyboard (when the search tab is entered).
pub fn enter() {
  focus::clear();
  let (row, column) = KEY_AT.get();
  set_key(row, column);
}

/// Takes the cursor away (the header has the focus).
pub fn blur() {
  clear_cursor();
}

/// Enter on a key: types the letter.
fn press(key: &Element) {
  QUERY.with(|query| {
    let mut query = query.borrow_mut();
    match (key.get_attribute("data-act").as_deref(), key.get_attribute("data-ch")) {
      (Some("space"), _) if !query.is_empty() && !query.ends_with(' ') => query.push(' '),
      (Some("back"), _) => {
        query.pop();
      }
      (_, Some(letter)) => query.push_str(&letter),
      _ => {}
    }
  });
  typed();
}

/// Enter on a suggestion: shows a list, or searches for a title.
fn pick(item: &Element) {
  let generation = GENERATION.get() + 1;
  GENERATION.set(generation);
  if let Some(path) = item.get_attribute("data-path") {
    QUERY.with(|query| query.borrow_mut().clear());
    let label = item.text_content().unwrap_or_default();
    wasm_bindgen_futures::spawn_local(async move { load_list(generation, &path, &label).await });
  } else if let Some(text) = item.get_attribute("data-q").or_else(|| item.get_attribute("data-recent")) {
    set_heading(&text, true);
    QUERY.with(|query| *query.borrow_mut() = text);
    enter();
    wasm_bindgen_futures::spawn_local(run(generation));
  }
}

fn first_title() -> Option<Element> {
  document().and_then(|d| d.query_selector("#results .poster").ok().flatten())
}

/// The remote's keys on the search tab. True when the key was used here; moving between titles and opening one are
/// the same as on the other tabs.
pub fn handle(code: u32) -> bool {
  let back = || {
    let (row, column) = KEY_AT.get();
    set_key(row, column);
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
          back();
        }
        true
      }
      KEY_BACK | KEY_BACKSPACE | KEY_ESCAPE => {
        back();
        true
      }
      _ => false,
    };
  }
  if let Some(at) = suggestions().iter().position(|item| item.class_list().contains("cur")) {
    match code {
      KEY_UP if at == 0 => {
        set_key(KEY_ROWS - 1, KEY_AT.get().1);
        sound::play(Cue::Move);
      }
      KEY_UP => {
        set_suggestion(at - 1);
        sound::play(Cue::Move);
      }
      KEY_DOWN if at + 1 < suggestions().len() => {
        set_suggestion(at + 1);
        sound::play(Cue::Move);
      }
      KEY_ENTER => {
        sound::play(Cue::Select);
        pick(&suggestions()[at]);
      }
      KEY_RIGHT => {
        if let Some(first) = first_title() {
          clear_cursor();
          focus::focus(&first);
          sound::play(Cue::Move);
        }
      }
      KEY_BACK | KEY_BACKSPACE | KEY_ESCAPE => {
        clear_cursor();
        nav::enter();
        sound::play(Cue::Back);
      }
      KEY_DOWN | KEY_LEFT => {}
      _ => return false,
    }
    return true;
  }
  let (row, column) = KEY_AT.get();
  let start = key_at(row, column).map(|key| number(&key, "data-c")).unwrap_or(column);
  let width = key_at(row, column).map(|key| number(&key, "data-w")).unwrap_or(1);
  match code {
    KEY_LEFT if start > 0 => set_key(row, start - 1),
    KEY_RIGHT if start + width < COLUMNS => set_key(row, start + width),
    KEY_RIGHT => {
      if let Some(first) = first_title() {
        clear_cursor();
        focus::focus(&first);
        sound::play(Cue::Move);
      }
      return true;
    }
    KEY_UP if row > 0 => set_key(row - 1, column),
    KEY_UP => {
      clear_cursor();
      nav::enter();
    }
    KEY_DOWN if row + 1 < KEY_ROWS => set_key(row + 1, column),
    KEY_DOWN => {
      if !suggestions().is_empty() {
        set_suggestion(0);
      }
    }
    KEY_ENTER => {
      sound::play(Cue::Select);
      if let Some(key) = key_at(row, column) {
        press(&key);
      }
      return true;
    }
    KEY_BACK | KEY_BACKSPACE | KEY_ESCAPE => {
      clear_cursor();
      nav::enter();
      sound::play(Cue::Back);
      return true;
    }
    KEY_LEFT => {}
    _ => return false,
  }
  sound::play(Cue::Move);
  true
}
