//! What the TV remembers between runs (browser local storage): the watched list and the TMDB account.

use noxen_tmdb::{contains_mark, marks_json, parse_marks, set_mark, Kind, Session, Title};
use std::cell::RefCell;

const WATCHED_KEY: &str = "noxen.watched";
const SESSION_KEY: &str = "noxen.session";

thread_local! {
  static WATCHED: RefCell<Option<Vec<Title>>> = const { RefCell::new(None) };
}

fn storage() -> Option<web_sys::Storage> {
  web_sys::window()?.local_storage().ok()?
}

fn with_watched<R>(action: impl FnOnce(&mut Vec<Title>) -> R) -> R {
  WATCHED.with(|cell| {
    let mut cell = cell.borrow_mut();
    let list =
      cell.get_or_insert_with(|| storage().and_then(|s| s.get_item(WATCHED_KEY).ok().flatten()).map(|text| parse_marks(&text)).unwrap_or_default());
    action(list)
  })
}

/// Watched titles, newest first.
pub fn watched() -> Vec<Title> {
  with_watched(|list| list.clone())
}

pub fn is_watched(kind: Kind, id: u64) -> bool {
  with_watched(|list| contains_mark(list, kind, id))
}

pub fn set_watched(title: Title, on: bool) {
  let json = with_watched(|list| {
    set_mark(list, title, on);
    marks_json(list)
  });
  if let Some(storage) = storage() {
    let _ = storage.set_item(WATCHED_KEY, &json);
  }
}

pub fn session() -> Option<Session> {
  serde_json::from_str(&storage()?.get_item(SESSION_KEY).ok()??).ok()
}

pub fn save_session(session: &Session) {
  if let (Some(storage), Ok(json)) = (storage(), serde_json::to_string(session)) {
    let _ = storage.set_item(SESSION_KEY, &json);
  }
}

pub fn clear_session() {
  if let Some(storage) = storage() {
    let _ = storage.remove_item(SESSION_KEY);
  }
}
