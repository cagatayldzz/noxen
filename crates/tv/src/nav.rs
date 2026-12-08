//! The header: the account's initial at the left, the tabs (Ara, Anasayfa, Filmler, ...) in the middle and the logo at the right, with its own focus moved by the remote.

use crate::{
  account_menu, focus, home,
  html::{document, escape},
  search, store,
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
  let initial = store::session().and_then(|session| session.display_name().chars().next()).unwrap_or('N').to_uppercase().to_string();
  format!(
    "<header class=\"top\"><div class=\"who\" id=\"who\"><span class=\"avatar\">{}</span><i class=\"caret\"></i></div>\
     <nav id=\"tabs\">{tabs}</nav><div class=\"mark\">N</div></header>",
    escape(&initial)
  )
}

pub fn active() -> usize {
  ACTIVE.get()
}

fn tab_elements() -> Vec<Element> {
  let Some(tabs) = document().and_then(|d| d.get_element_by_id("tabs")) else { return Vec::new() };
  (0..tabs.child_element_count()).filter_map(|index| tabs.children().item(index)).collect()
}

fn who() -> Option<Element> {
  document().and_then(|d| d.get_element_by_id("who"))
}

/// The element with the header focus: a tab, or the account's initial (-1).
fn focused() -> Option<Element> {
  tab_elements().into_iter().chain(who()).find(|tab| tab.class_list().contains(NAV_FOCUS))
}

fn focused_index() -> Option<i32> {
  let element = focused()?;
  Some(element.get_attribute("data-tab").and_then(|tab| tab.parse().ok()).unwrap_or(-1))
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

fn mark(tab: Option<i32>) {
  for (index, element) in tab_elements().iter().enumerate() {
    let _ = element.class_list().toggle_with_force(NAV_FOCUS, Some(index as i32) == tab);
  }
  if let Some(who) = who() {
    let _ = who.class_list().toggle_with_force(NAV_FOCUS, tab == Some(-1));
  }
}

/// Moves focus up into the header, onto the tab that is shown.
pub fn enter() {
  focus::clear();
  focus::scroll_top();
  search::blur();
  mark(Some(ACTIVE.get() as i32));
}

/// Left (-1) or right (+1) between tabs. True when focus moved.
pub fn step(columns: i32) -> bool {
  let Some(current) = focused_index() else { return false };
  let next = current + columns;
  if next < -1 || next >= labels().len() as i32 {
    return false;
  }
  mark(Some(next));
  true
}

/// Down: leaves the header for the content (or for the search box).
pub fn leave_down() {
  mark(None);
  if ACTIVE.get() == SEARCH_TAB {
    search::enter();
  } else {
    focus::ensure();
  }
}

/// Enter on a tab: shows it.
pub fn activate() {
  let Some(tab) = focused_index() else { return };
  if tab < 0 {
    return account_menu::open();
  }
  let tab = tab as usize;
  home::select(tab);
  if tab == SEARCH_TAB {
    mark(None);
    search::enter();
  }
}
