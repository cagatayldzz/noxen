//! The menu under the account's initial in the header: the account (opens the profile page) and leaving the app.

use crate::{
  home,
  html::{document, escape},
  keys, nav, store,
};
use std::cell::Cell;

const ITEMS: usize = 2;

thread_local! {
  static OPEN: Cell<bool> = const { Cell::new(false) };
  static AT: Cell<usize> = const { Cell::new(0) };
}

pub fn is_open() -> bool {
  OPEN.get()
}

/// Shows the menu under the account's initial.
pub fn open() {
  let Some(document) = document() else { return };
  let name = store::session().map(|session| session.display_name().to_string()).unwrap_or_else(|| "Noxen".to_string());
  let initial = name.chars().next().unwrap_or('N').to_uppercase().to_string();
  let html = format!(
    "<div id=\"acct-menu\"><div class=\"am-item\"><span class=\"avatar\">{}</span><span><b>{}</b><small>Profili görüntüle</small></span></div>\
     <div class=\"am-item\"><span class=\"am-icon\">\u{2192}</span><span><b>Uygulamadan Çık</b></span></div></div>",
    escape(&initial),
    escape(&name)
  );
  if let Some(body) = document.body() {
    let _ = body.insert_adjacent_html("beforeend", &html);
  }
  OPEN.set(true);
  AT.set(0);
  mark();
}

pub fn close() {
  if let Some(menu) = document().and_then(|d| d.get_element_by_id("acct-menu")) {
    menu.remove();
  }
  OPEN.set(false);
}

fn mark() {
  let Some(menu) = document().and_then(|d| d.get_element_by_id("acct-menu")) else { return };
  for index in 0..menu.child_element_count() {
    if let Some(item) = menu.children().item(index) {
      let _ = item.class_list().toggle_with_force("cur", index as usize == AT.get());
    }
  }
}

/// A remote key while the menu is open. True when it was used.
pub fn handle(code: u32) -> bool {
  match code {
    38 => AT.set(AT.get().saturating_sub(1)),
    40 => AT.set((AT.get() + 1).min(ITEMS - 1)),
    13 => {
      let item = AT.get();
      close();
      if item == 0 {
        home::select(nav::PROFILE_TAB);
        nav::enter();
      } else {
        keys::exit();
      }
      return true;
    }
    10009 | 8 | 27 => close(),
    37 | 39 => {}
    _ => return false,
  }
  mark();
  true
}
