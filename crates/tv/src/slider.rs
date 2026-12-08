//! The slider at the top of a page: the first row's ten titles, one after another every few seconds. The remote can
//! move onto it (Up from the first row, Down from the header), flip through it with Left and Right and open the
//! title with Enter.

use crate::{
  detail, hero,
  html::{document, sleep},
  player,
};
use noxen_tmdb::{image_url, Title};
use std::cell::{Cell, RefCell};
use web_sys::Element;

const SLIDES: usize = 10;
const SLIDE_MS: i32 = 7000;
const FOCUS: &str = "hero-focus";

thread_local! {
  static TITLES: RefCell<Vec<Title>> = const { RefCell::new(Vec::new()) };
  static PATH: RefCell<String> = const { RefCell::new(String::new()) };
  static INDEX: Cell<usize> = const { Cell::new(0) };
  /// Bumped on every new page and every manual move; the timer of an older one stops.
  static TOKEN: Cell<u32> = const { Cell::new(0) };
}

fn hero_element() -> Option<Element> {
  document()?.get_element_by_id("hero")
}

/// True when the page has a slider with slides.
pub fn active() -> bool {
  TITLES.with(|titles| !titles.borrow().is_empty()) && hero_element().is_some()
}

/// Starts the slider with the first titles of a list that have a picture.
pub fn start(titles: &[Title], list_path: &str) {
  let slides: Vec<Title> = titles.iter().filter(|title| title.backdrop_path.is_some()).take(SLIDES).cloned().collect();
  TITLES.with(|list| *list.borrow_mut() = slides);
  PATH.with(|path| *path.borrow_mut() = list_path.to_string());
  INDEX.set(0);
  render();
  run_timer();
}

/// Forgets the slides (a page without a slider, or a new page).
pub fn clear() {
  TOKEN.set(TOKEN.get() + 1);
  TITLES.with(|titles| titles.borrow_mut().clear());
  blur();
  hero::clear();
  if let Some(dots) = document().and_then(|d| d.get_element_by_id("hero-dots")) {
    dots.set_inner_html("");
  }
}

fn render() {
  let Some(hero_box) = hero_element() else { return };
  let index = INDEX.get();
  let path = PATH.with(|path| path.borrow().clone());
  let Some(title) = TITLES.with(|titles| titles.borrow().get(index).cloned()) else { return };
  let set = |name: &str, value: &str| {
    let _ = hero_box.set_attribute(name, value);
  };
  set("data-id", &title.id.to_string());
  set("data-kind", title.kind(&path).as_str());
  set("data-title", &title.title);
  set("data-meta", &title.meta(&path));
  set("data-overview", &title.overview);
  set("data-backdrop", &title.backdrop_path.as_deref().map(|backdrop| image_url(backdrop, "w1280")).unwrap_or_default());
  hero::show(&hero_box);
  let count = TITLES.with(|titles| titles.borrow().len());
  if let Some(dots) = document().and_then(|d| d.get_element_by_id("hero-dots")) {
    let html: String = (0..count).map(|dot| if dot == index { "<i class=\"on\"></i>" } else { "<i></i>" }).collect();
    dots.set_inner_html(&html);
  }
}

/// Moves to the next slide every few seconds, until the page changes or the slider is moved by hand.
fn run_timer() {
  let token = TOKEN.get() + 1;
  TOKEN.set(token);
  wasm_bindgen_futures::spawn_local(async move {
    loop {
      sleep(SLIDE_MS).await;
      if TOKEN.get() != token || hero_element().is_none() {
        return;
      }
      // Nothing moves behind the detail screen or the player.
      if !detail::is_open() && !player::is_open() {
        step(1, false);
      }
    }
  });
}

/// Shows the slide `delta` away (wrapping around). `manual`: the timer starts over, so the slide stays a while.
pub fn step(delta: i32, manual: bool) {
  let count = TITLES.with(|titles| titles.borrow().len()) as i32;
  if count == 0 {
    return;
  }
  INDEX.set((INDEX.get() as i32 + delta).rem_euclid(count) as usize);
  render();
  if manual {
    run_timer();
  }
}

pub fn focused() -> bool {
  hero_element().is_some_and(|hero_box| hero_box.class_list().contains(FOCUS))
}

/// Puts the remote's focus on the slider.
pub fn focus() {
  if let Some(hero_box) = hero_element() {
    let _ = hero_box.class_list().add_1(FOCUS);
  }
  crate::focus::scroll_top();
}

pub fn blur() {
  if let Some(hero_box) = hero_element() {
    let _ = hero_box.class_list().remove_1(FOCUS);
  }
}

/// Enter: opens the title on the slide.
pub fn open() {
  if let Some(hero_box) = hero_element() {
    detail::open(&hero_box);
  }
}
