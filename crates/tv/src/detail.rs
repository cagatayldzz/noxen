//! Detail screen: opens over the home screen for a title, loads genres, cast and similar titles from TMDB, and has its
//! own focus (buttons row, similar-titles row) moved with the remote.

use crate::{
  api, card,
  html::{document, escape},
  player, store, toast,
};
use noxen_tmdb::{
  details_title, details_url, image_url, mark_body, mark_url, parse_details, parse_states, rating_body, rating_url, states_url, Details, Kind,
  Library, Session, Title,
};
use std::cell::{Cell, RefCell};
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
    })
  }
}

/// What the buttons show for the title on screen.
#[derive(Clone, Copy, Default)]
struct Item {
  watched: bool,
  favorite: bool,
  watchlist: bool,
  /// The account's rating, 1 to 10.
  rating: Option<u8>,
}

thread_local! {
  /// The title on screen and the ones opened before it (Back goes through them).
  static CURRENT: RefCell<Option<Seed>> = const { RefCell::new(None) };
  static HISTORY: RefCell<Vec<Seed>> = const { RefCell::new(Vec::new()) };
  /// The loaded details of the title on screen.
  static DETAILS: RefCell<Option<Details>> = const { RefCell::new(None) };
  static ITEM: Cell<Item> = const { Cell::new(Item { watched: false, favorite: false, watchlist: false, rating: None }) };
  /// While the rating is being chosen: the value (0 means "remove my rating").
  static CHOOSING: Cell<Option<u8>> = const { Cell::new(None) };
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
  CHOOSING.set(None);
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
    let snapshot = DETAILS.with(|details| details.borrow().as_ref().map(|details| details_title(details, seed.id, seed.kind)));
    player::open(seed.kind, seed.id, &seed.title, snapshot);
  }
}

fn session_or_hint() -> Option<Session> {
  let session = store::session();
  if session.is_none() {
    toast::show("Önce Profil sekmesinden TMDB hesabını bağla");
  }
  session
}

fn current_seed() -> Option<Seed> {
  CURRENT.with(|current| current.borrow().clone())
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
  let (id, kind) = (seed.id, seed.kind);
  CURRENT.with(|current| *current.borrow_mut() = Some(seed));
  DETAILS.with(|details| *details.borrow_mut() = None);
  CHOOSING.set(None);
  ITEM.set(Item { watched: store::is_watched(kind, id), ..Item::default() });
  refresh_buttons();
  focus_first();
  wasm_bindgen_futures::spawn_local(load(id, kind));
  if let Some(session) = store::session() {
    wasm_bindgen_futures::spawn_local(load_states(id, kind, session));
  }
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
  format!(
    "<div class=\"d-bg\" id=\"d-bg\" style=\"background-image:url({})\"></div><div class=\"d-shade\"></div>\
     <div class=\"d-body\"><div class=\"d-left\"><div class=\"d-brand\">NOXEN</div><h1>{}</h1>\
     <div class=\"d-actions d-row\" id=\"d-actions\"><div class=\"d-button primary\" data-action=\"play\">\u{25B6}&nbsp; Oynat</div>\
     <div class=\"d-button\" data-action=\"watched\"></div><div class=\"d-button\" data-action=\"favorite\"></div>\
     <div class=\"d-button\" data-action=\"watchlist\"></div><div class=\"d-button\" data-action=\"rate\"></div></div></div>\
     <div class=\"d-info\"><div class=\"d-tagline\" id=\"d-tagline\"></div><div class=\"d-meta\" id=\"d-meta\">{}</div>\
     <p class=\"d-overview\" id=\"d-overview\">{}</p><div class=\"d-genres\" id=\"d-genres\"></div>\
     <div class=\"d-cast\" id=\"d-cast\"></div></div></div>\
     <div class=\"d-button d-back\" id=\"d-back\" data-action=\"back\">\u{2190}&nbsp; Geri</div>\
     <section class=\"d-similar\" id=\"d-similar\" hidden><h2>İlgili</h2><div class=\"d-row d-rec-row\" id=\"d-recs\"></div></section>",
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

fn is_current(id: u64) -> bool {
  CURRENT.with(|current| current.borrow().as_ref().map(|seed| seed.id)) == Some(id)
}

async fn load_states(id: u64, kind: Kind, session: Session) {
  let states = api::get(&states_url(kind, id, &session)).await.and_then(|body| parse_states(&body));
  if let (Ok(states), true) = (states, is_current(id)) {
    ITEM.set(Item { favorite: states.favorite, watchlist: states.watchlist, rating: states.rating, ..ITEM.get() });
    refresh_buttons();
  }
}

async fn load(id: u64, kind: Kind) {
  let result = api::get(&details_url(kind, id, api::LANGUAGE)).await.and_then(|body| parse_details(&body));
  // The user may have gone back or opened another title while the request was running.
  if !is_current(id) {
    return;
  }
  match result {
    Ok(details) => {
      fill(&details, kind);
      DETAILS.with(|slot| *slot.borrow_mut() = Some(details));
    }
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
  let cards: String = details.recommendations().iter().filter_map(|title| card::html(title, list_path, card::Style::Rec)).take(SIMILAR).collect();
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
  let on_back = focused.id() == "d-back";
  let target = if on_back {
    // The Back button sits alone in the top-left corner: only Down leaves it, onto Play.
    if rows > 0 {
      document().and_then(|d| d.get_element_by_id("d-actions")).and_then(|actions| actions.first_element_child())
    } else {
      None
    }
  } else if columns != 0 {
    if columns > 0 {
      focused.next_element_sibling()
    } else {
      focused.previous_element_sibling()
    }
  } else {
    let Some(row) = focused.parent_element() else { return false };
    let wanted_similar = rows > 0;
    // Up from the buttons reaches the Back button in the corner.
    let other = if row.id() == "d-actions" && !wanted_similar {
      return match document().and_then(|d| d.get_element_by_id("d-back")) {
        Some(back) => {
          set_focus(&back);
          true
        }
        None => false,
      };
    } else {
      document().and_then(|d| d.get_element_by_id(if wanted_similar { "d-recs" } else { "d-actions" }))
    };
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
    Some("watched") => toggle_watched(),
    Some("favorite") => toggle_account_list(Library::Favorites),
    Some("watchlist") => toggle_account_list(Library::Watchlist),
    Some("rate") => start_rating(),
    _ => open_similar(&focused),
  }
}

// --- the buttons that keep something about the title -------------------------------------------------------------

fn set_button(action: &str, text: &str, on: bool) {
  let Some(button) = document().and_then(|d| d.query_selector(&format!("#{OVERLAY} [data-action=\"{action}\"]")).ok().flatten()) else { return };
  button.set_text_content(Some(text));
  let _ = button.class_list().toggle_with_force("on", on);
}

fn refresh_buttons() {
  let item = ITEM.get();
  set_button("watched", if item.watched { "\u{2713}  İzlendi" } else { "\u{25CB}  İzlendi" }, item.watched);
  set_button("favorite", if item.favorite { "\u{2665}  Favoride" } else { "\u{2661}  Favori" }, item.favorite);
  set_button("watchlist", if item.watchlist { "\u{2713}  Listemde" } else { "\u{FF0B}  Liste" }, item.watchlist);
  match (CHOOSING.get(), item.rating) {
    (Some(0), _) => set_button("rate", "\u{25C0}  Puanı kaldır  \u{25B6}", true),
    (Some(value), _) => set_button("rate", &format!("\u{25C0}  \u{2605} {value}/10  \u{25B6}"), true),
    (None, Some(rating)) => set_button("rate", &format!("\u{2605}  {rating}/10"), true),
    (None, None) => set_button("rate", "\u{2606}  Puanla", false),
  }
}

/// The watched list lives on the TV: TMDB has none.
fn toggle_watched() {
  let (Some(seed), Some(details)) = (current_seed(), DETAILS.with(|details| details.borrow().clone())) else { return toast::show("Yükleniyor…") };
  let on = !ITEM.get().watched;
  store::set_watched(details_title(&details, seed.id, seed.kind), on);
  ITEM.set(Item { watched: on, ..ITEM.get() });
  refresh_buttons();
  toast::show(if on { "İzlendi olarak işaretlendi" } else { "İzlendi işareti kaldırıldı" });
}

/// Called when the player says the title ended.
pub fn watched_by_player(title: Title) {
  let (kind, id) = (title.kind(""), title.id);
  store::set_watched(title, true);
  toast::show("İzlendi olarak işaretlendi");
  if is_open() && is_current(id) && current_seed().is_some_and(|seed| seed.kind == kind) {
    ITEM.set(Item { watched: true, ..ITEM.get() });
    refresh_buttons();
  }
}

/// Favorite and watchlist are TMDB account lists: the button changes at once and the request follows.
fn toggle_account_list(library: Library) {
  let (Some(session), Some(seed)) = (session_or_hint(), current_seed()) else { return };
  let before = ITEM.get();
  let on = if library == Library::Favorites { !before.favorite } else { !before.watchlist };
  let apply = move |on: bool| {
    let item = ITEM.get();
    ITEM.set(if library == Library::Favorites { Item { favorite: on, ..item } } else { Item { watchlist: on, ..item } });
    refresh_buttons();
  };
  apply(on);
  wasm_bindgen_futures::spawn_local(async move {
    match api::post(&mark_url(library, &session), &mark_body(library, seed.kind, seed.id, on)).await {
      Ok(_) => toast::show(match (library, on) {
        (Library::Favorites, true) => "Favorilere eklendi",
        (Library::Favorites, false) => "Favorilerden çıkarıldı",
        (_, true) => "İzleme listesine eklendi",
        (_, false) => "İzleme listesinden çıkarıldı",
      }),
      Err(error) => {
        if is_current(seed.id) {
          apply(!on);
        }
        toast::show(&format!("Kaydedilemedi: {error}"));
      }
    }
  });
}

// --- rating ------------------------------------------------------------------------------------------------------

pub fn rating_open() -> bool {
  CHOOSING.get().is_some()
}

fn start_rating() {
  if session_or_hint().is_some() {
    CHOOSING.set(Some(ITEM.get().rating.unwrap_or(7)));
    refresh_buttons();
  }
}

/// Left and right while choosing: 0 (remove) to 10.
pub fn rating_step(delta: i32) {
  if let Some(value) = CHOOSING.get() {
    CHOOSING.set(Some((i32::from(value) + delta).clamp(0, 10) as u8));
    refresh_buttons();
  }
}

pub fn rating_cancel() {
  CHOOSING.set(None);
  refresh_buttons();
}

/// Enter while choosing: saves the rating (0 removes it).
pub fn rating_confirm() {
  let (Some(value), Some(session), Some(seed)) = (CHOOSING.take(), store::session(), current_seed()) else { return };
  let before = ITEM.get().rating;
  let new = if value == 0 { None } else { Some(value) };
  ITEM.set(Item { rating: new, ..ITEM.get() });
  refresh_buttons();
  wasm_bindgen_futures::spawn_local(async move {
    let url = rating_url(seed.kind, seed.id, &session);
    let result = match new {
      Some(value) => api::post(&url, &rating_body(value)).await,
      None => api::delete(&url, None).await,
    };
    match result {
      Ok(_) => toast::show(
        match new {
          Some(value) => format!("{value}/10 puan verdin"),
          None => "Puanın kaldırıldı".to_string(),
        }
        .as_str(),
      ),
      Err(error) => {
        if is_current(seed.id) {
          ITEM.set(Item { rating: before, ..ITEM.get() });
          refresh_buttons();
        }
        toast::show(&format!("Kaydedilemedi: {error}"));
      }
    }
  });
}
