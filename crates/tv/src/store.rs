//! What the TV remembers between runs (browser local storage): the watched list, where each title was left, and the TMDB account.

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

/// The account the Mac connected, carried inside the build (`TMDB_SESSION`).
const BAKED_SESSION: Option<&str> = option_env!("TMDB_SESSION");
/// Set when the user signs out on the TV, so the carried account does not sign them back in.
const SIGNED_OUT_KEY: &str = "noxen.signedout";

/// The signed-in account: the one kept on the TV, otherwise the one the Mac carried in the build.
pub fn session() -> Option<Session> {
  let storage = storage()?;
  if let Some(session) = storage.get_item(SESSION_KEY).ok().flatten().and_then(|text| serde_json::from_str(&text).ok()) {
    return Some(session);
  }
  if storage.get_item(SIGNED_OUT_KEY).ok().flatten().is_some() {
    return None;
  }
  BAKED_SESSION.and_then(|text| serde_json::from_str(text).ok())
}

pub fn save_session(session: &Session) {
  if let (Some(storage), Ok(json)) = (storage(), serde_json::to_string(session)) {
    let _ = storage.set_item(SESSION_KEY, &json);
    let _ = storage.remove_item(SIGNED_OUT_KEY);
  }
}

pub fn clear_session() {
  if let Some(storage) = storage() {
    let _ = storage.remove_item(SESSION_KEY);
    let _ = storage.set_item(SIGNED_OUT_KEY, "1");
  }
}

const PROGRESS_KEY: &str = "noxen.progress";

fn progress_map() -> serde_json::Map<String, serde_json::Value> {
  storage().and_then(|s| s.get_item(PROGRESS_KEY).ok().flatten()).and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

/// Where a title was left, in seconds (`key` is like "movie:603").
pub fn progress(key: &str) -> Option<f64> {
  progress_map().get(key).and_then(|value| value.as_f64())
}

/// Remembers where a title was left; `None` forgets it (watched to the end).
pub fn set_progress(key: &str, seconds: Option<f64>) {
  let mut map = progress_map();
  match seconds {
    Some(seconds) => map.insert(key.to_string(), serde_json::json!(seconds.round())),
    None => map.remove(key),
  };
  if let (Some(storage), Ok(json)) = (storage(), serde_json::to_string(&map)) {
    let _ = storage.set_item(PROGRESS_KEY, &json);
  }
}
