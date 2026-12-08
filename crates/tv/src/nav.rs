//! The header: logo and tabs (Ara, Anasayfa, Filmler, ...), with its own focus moved by the remote.

use crate::{
  focus, home,
  html::{document, escape},
  search,
};
use noxen_tmdb::SECTIONS;
use std::cell::Cell;
use web_sys::Element;

const NAV_FOCUS: &str = "nav-focus";
/// Tab 0 is the search; tab `n` shows `SECTIONS[n - 1]`.
pub const SEARCH_TAB: usize = 0;
pub const HOME_TAB: usize = 1;
/// The last tab, after the sections.
pub const PROFILE_TAB: usize = SECTIONS.len() + 1;

thread_local! {
  static ACTIVE: Cell<usize> = const { Cell::new(HOME_TAB) };
}

fn labels() -> Vec<&'static str> {
  std::iter::once("Ara").chain(SECTIONS.iter().map(|section| section.label)).chain(std::iter::once("Profil")).collect()
}

/// Magnifier icon for the search tab (the tab has no text).
pub const SEARCH_ICON: &str = "<svg viewBox=\"0 0 24 24\" width=\"1.6rem\" height=\"1.6rem\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2.4\" stroke-linecap=\"round\"><circle cx=\"10.5\" cy=\"10.5\" r=\"6.5\"/><path d=\"M15.5 15.5 21 21\"/></svg>";

pub fn header_html() -> String {
  let tabs: String = labels()
    .iter()
    .enumerate()
    .map(|(index, label)| {
      let content = if index == SEARCH_TAB { SEARCH_ICON.to_string() } else { escape(label) };
      let class = if index == SEARCH_TAB { "tab icon" } else { "tab" };
      format!("<div class=\"{class}\" data-tab=\"{index}\">{content}</div>")
    })
    .collect();
  format!(
    "<header class=\"top\"><div class=\"logo\"><span class=\"logo-mark\">N</span><span class=\"brand\">NOXEN</span></div>\
     <nav id=\"tabs\">{tabs}</nav><div class=\"clock\" id=\"clock\"></div></header>"
  )
}

/// Shows the time at the right of the header and keeps it current.
pub fn start_clock() {
  fn tick() {
    let now = js_sys::Date::new_0();
    if let Some(clock) = document().and_then(|d| d.get_element_by_id("clock")) {
      clock.set_text_content(Some(&format!("{:02}:{:02}", now.get_hours(), now.get_minutes())));
    }
  }
  tick();
  let handler = wasm_bindgen::closure::Closure::<dyn FnMut()>::new(tick);
  if let Some(window) = web_sys::window() {
    use wasm_bindgen::JsCast;
    let _ = window.set_interval_with_callback_and_timeout_and_arguments_0(handler.as_ref().unchecked_ref(), 20_000);
  }
  handler.forget();
}

pub fn active() -> usize {
  ACTIVE.get()
}

fn tab_elements() -> Vec<Element> {
  let Some(tabs) = document().and_then(|d| d.get_element_by_id("tabs")) else { return Vec::new() };
  (0..tabs.child_element_count()).filter_map(|index| tabs.children().item(index)).collect()
}

fn focused() -> Option<Element> {
  tab_elements().into_iter().find(|tab| tab.class_list().contains(NAV_FOCUS))
}

/// The tab that is shown gets an underline.
pub fn set_active(tab: usize) {
  ACTIVE.set(tab);
  for (index, element) in tab_elements().iter().enumerate() {
    let _ = element.class_list().toggle_with_force("active", index == tab);
  }
}

pub fn in_header() -> bool {
  focused().is_some()
}

fn mark(tab: Option<usize>) {
  for (index, element) in tab_elements().iter().enumerate() {
    let _ = element.class_list().toggle_with_force(NAV_FOCUS, Some(index) == tab);
  }
}

/// Moves focus up into the header, onto the tab that is shown.
pub fn enter() {
  focus::clear();
  search::blur();
  mark(Some(ACTIVE.get()));
}

/// Left (-1) or right (+1) between tabs. True when focus moved.
pub fn step(columns: i32) -> bool {
  let Some(current) = focused().and_then(|tab| tab.get_attribute("data-tab")).and_then(|tab| tab.parse::<i32>().ok()) else { return false };
  let next = current + columns;
  if next < 0 || next >= labels().len() as i32 {
    return false;
  }
  mark(Some(next as usize));
  true
}

/// Down: leaves the header for the content (or for the search box).
pub fn leave_down() {
  mark(None);
  if ACTIVE.get() == SEARCH_TAB {
    search::focus_input();
  } else {
    focus::ensure();
  }
}

/// Enter on a tab: shows it.
pub fn activate() {
  let Some(tab) = focused().and_then(|tab| tab.get_attribute("data-tab")).and_then(|tab| tab.parse::<usize>().ok()) else { return };
  home::select(tab);
  if tab == SEARCH_TAB {
    mark(None);
    search::focus_input();
  }
}
