//! Detail screen: opens over the home screen for a title, loads genres, cast and similar titles from TMDB, and has its
//! own focus (buttons row, similar-titles row) moved with the remote.

use crate::{
  api, card,
  html::{document, escape},
  player,
};
use noxen_tmdb::{details_url, image_url, parse_details, Details, Kind};
use std::cell::RefCell;
use wasm_bindgen::JsCast;
use web_sys::{Element, ScrollBehavior, ScrollIntoViewOptions, ScrollLogicalPosition};

const OVERLAY: &str = "detail";
const FOCUS: &str = "d-focus";
const SIMILAR: usize = 12;

/// What is known about a title before TMDB answers: the `data-*` attributes of the card it was opened from.
#[derive(Clone)]
struct Seed {
  id: u64,
  kind: Kind,
  title: String,
  meta: String,
  overview: String,
  backdrop: String,
  poster: Option<String>,
}

impl Seed {
  fn from_card(card: &Element) -> Option<Self> {
    let card = card.dyn_ref::<web_sys::HtmlElement>()?;
    let data = card.dataset();
    let get = |name: &str| data.get(name).unwrap_or_default();
    Some(Self {
      id: get("id").parse().ok()?,
      kind: if get("kind") == "tv" { Kind::Tv } else { Kind::Movie },
      title: get("title"),
      meta: get("meta"),
      overview: get("overview"),
      backdrop: get("backdrop"),
      poster: card.query_selector("img").ok().flatten().and_then(|img| img.get_attribute("src")),
    })
  }
}

thread_local! {
  /// The title on screen and the ones opened before it (Back goes through them).
  static CURRENT: RefCell<Option<Seed>> = const { RefCell::new(None) };
  static HISTORY: RefCell<Vec<Seed>> = const { RefCell::new(Vec::new()) };
}

pub fn is_open() -> bool {
  document().and_then(|d| d.get_element_by_id(OVERLAY)).is_some()
}

fn close() {
  if let Some(overlay) = document().and_then(|d| d.get_element_by_id(OVERLAY)) {
    overlay.remove();
  }
  CURRENT.with(|current| *current.borrow_mut() = None);
  HISTORY.with(|history| history.borrow_mut().clear());
}

/// Back: to the title opened before this one, or to the home screen.
pub fn back() {
  match HISTORY.with(|history| history.borrow_mut().pop()) {
    Some(previous) => show(previous),
    None => close(),
  }
}

/// Opens the detail screen for a poster of the home screen.
pub fn open(card: &Element) {
  if let Some(seed) = Seed::from_card(card) {
    show(seed);
  }
}

/// Starts the player for the title on screen.
fn play() {
  if let Some(seed) = CURRENT.with(|current| current.borrow().clone()) {
    player::open(seed.kind, seed.id, &seed.title);
  }
}

fn show(seed: Seed) {
  let (Some(document), Some(root)) = (document(), document().and_then(|d| d.get_element_by_id("app"))) else { return };
  if let Some(old) = document.get_element_by_id(OVERLAY) {
    old.remove();
  }
  let Ok(overlay) = document.create_element("div") else { return };
  overlay.set_id(OVERLAY);
  overlay.set_inner_html(&shell(&seed));
  let _ = root.append_child(&overlay);
  focus_first();
  let (id, kind) = (seed.id, seed.kind);
  CURRENT.with(|current| *current.borrow_mut() = Some(seed));
  wasm_bindgen_futures::spawn_local(load(id, kind));
}

/// Opens another title from the similar row; Back returns to the one on screen.
fn open_similar(card: &Element) {
  let Some(next) = Seed::from_card(card) else { return };
  if let Some(current) = CURRENT.with(|current| current.borrow().clone()) {
    HISTORY.with(|history| history.borrow_mut().push(current));
  }
  show(next);
}

fn shell(seed: &Seed) -> String {
  let poster =
    seed.poster.as_deref().map(|src| format!("<img class=\"d-poster\" id=\"d-poster\" src=\"{}\" alt=\"\">", escape(src))).unwrap_or_default();
  format!(
    "<div class=\"d-bg\" id=\"d-bg\" style=\"background-image:url({})\"></div><div class=\"d-shade\"></div>\
     <div class=\"d-body\">{poster}<div class=\"d-info\">\
     <h1>{}</h1><div class=\"d-tagline\" id=\"d-tagline\"></div><div class=\"d-meta\" id=\"d-meta\">{}</div>\
     <div class=\"d-genres\" id=\"d-genres\"></div><p class=\"d-overview\" id=\"d-overview\">{}</p>\
     <div class=\"d-cast\" id=\"d-cast\"></div>\
     <div class=\"d-actions d-row\" id=\"d-actions\"><div class=\"d-button primary\" data-action=\"play\">\u{25B6}&nbsp; Oynat</div>\
     <div class=\"d-button\" data-action=\"back\">\u{2190}&nbsp; Geri</div></div>\
     </div></div>\
     <section class=\"d-similar\" id=\"d-similar\" hidden><h2>Benzer yapımlar</h2><div class=\"d-row d-rec-row\" id=\"d-recs\"></div></section>",
    escape(&seed.backdrop),
    escape(&seed.title),
    escape(&seed.meta),
    escape(&seed.overview)
  )
}

fn set_html(id: &str, html: &str) {
  if let Some(element) = document().and_then(|d| d.get_element_by_id(id)) {
    element.set_inner_html(html);
  }
}

async fn load(id: u64, kind: Kind) {
  let result = api::get(&details_url(kind, id, api::LANGUAGE)).await.and_then(|body| parse_details(&body));
  // The user may have gone back or opened another title while the request was running.
  if CURRENT.with(|current| current.borrow().as_ref().map(|seed| seed.id)) != Some(id) {
    return;
  }
  match result {
    Ok(details) => fill(&details, kind),
    Err(error) => set_html("d-tagline", &escape(&error)),
  }
}

fn fill(details: &Details, kind: Kind) {
  set_html("d-tagline", &escape(&details.tagline));
  set_html("d-meta", &escape(&details.meta()));
  set_html("d-genres", &details.genres().iter().map(|genre| format!("<span>{}</span>", escape(genre))).collect::<String>());
  if !details.overview.is_empty() {
    set_html("d-overview", &escape(&details.overview));
  }
  let cast = details.cast(6);
  if !cast.is_empty() {
    set_html("d-cast", &format!("<b>Oyuncular</b> {}", escape(&cast.join(", "))));
  }
  if let (Some(path), Some(background)) = (details.backdrop_path.as_deref(), document().and_then(|d| d.get_element_by_id("d-bg"))) {
    let _ = background.set_attribute("style", &format!("background-image:url({})", image_url(path, "w1280")));
  }
  let list_path = if kind == Kind::Tv { "/tv" } else { "/movie" };
  let cards: String = details.recommendations().iter().filter_map(|title| card::html(title, list_path, "rec")).take(SIMILAR).collect();
  if !cards.is_empty() {
    set_html("d-recs", &cards);
    if let Some(section) = document().and_then(|d| d.get_element_by_id("d-similar")) {
      let _ = section.remove_attribute("hidden");
    }
  }
}

// --- focus -----------------------------------------------------------------------------------------------------

fn current() -> Option<Element> {
  document()?.query_selector(&format!("#{OVERLAY} .{FOCUS}")).ok().flatten()
}

fn set_focus(target: &Element) {
  if let Some(old) = current() {
    let _ = old.class_list().remove_1(FOCUS);
  }
  let _ = target.class_list().add_1(FOCUS);
  let options = ScrollIntoViewOptions::new();
  options.set_behavior(ScrollBehavior::Smooth);
  options.set_block(ScrollLogicalPosition::Nearest);
  options.set_inline(ScrollLogicalPosition::Center);
  target.scroll_into_view_with_scroll_into_view_options(&options);
}

/// Focus starts on the Play button.
fn focus_first() {
  if let Some(play) = document().and_then(|d| d.query_selector(&format!("#{OVERLAY} .d-button")).ok().flatten()) {
    set_focus(&play);
  }
}

fn index_in_row(element: &Element) -> u32 {
  let mut index = 0;
  let mut sibling = element.previous_element_sibling();
  while let Some(previous) = sibling {
    index += 1;
    sibling = previous.previous_element_sibling();
  }
  index
}

/// Moves focus (true when it moved): left/right inside the row, up/down between the buttons and the similar titles.
pub fn step(rows: i32, columns: i32) -> bool {
  let Some(focused) = current() else {
    focus_first();
    return false;
  };
  let target = if columns != 0 {
    if columns > 0 {
      focused.next_element_sibling()
    } else {
      focused.previous_element_sibling()
    }
  } else {
    let Some(row) = focused.parent_element() else { return false };
    let wanted_similar = rows > 0;
    let other = document().and_then(|d| d.get_element_by_id(if wanted_similar { "d-recs" } else { "d-actions" }));
    match other {
      Some(other) if other != row => {
        let count = other.child_element_count();
        other.children().item(index_in_row(&focused).min(count.saturating_sub(1)))
      }
      _ => None,
    }
  };
  match target {
    Some(target) => {
      set_focus(&target);
      true
    }
    None => false,
  }
}

/// Enter: runs the focused button or opens the focused similar title.
pub fn activate() {
  let Some(focused) = current() else { return };
  match focused.get_attribute("data-action").as_deref() {
    Some("play") => play(),
    Some("back") => back(),
    _ => open_similar(&focused),
  }
}
