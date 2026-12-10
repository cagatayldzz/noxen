//! What the TV remembers between runs (browser local storage): the watched list, where each title was left, search history, and the TMDB account.

use noxen_tmdb::{contains_mark, marks_json, parse_marks, set_mark, EpisodeNumber, Kind, Session, Title};
use std::cell::RefCell;

const WATCHED_KEY: &str = "noxen.watched";
const SESSION_KEY: &str = "noxen.session";

thread_local! {
  static WATCHED: RefCell<Option<Vec<Title>>> = const { RefCell::new(None) };
}

fn storage() -> Option<web_sys::Storage> {
  web_sys::window()?.local_storage().ok()?
}

const SEARCH_HISTORY_KEY: &str = "noxen.search-history";
const SEARCH_HISTORY_LIMIT: usize = 8;

/// Recent search queries, newest first.
pub fn recent_searches() -> Vec<String> {
  storage().and_then(|s| s.get_item(SEARCH_HISTORY_KEY).ok().flatten()).and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

/// Moves a completed search to the front of the history.
pub fn remember_search(query: &str) {
  let query = query.trim();
  if query.is_empty() {
    return;
  }
  let mut history = recent_searches();
  let normalized = query.to_lowercase();
  history.retain(|previous| previous.to_lowercase() != normalized);
  history.insert(0, query.to_owned());
  history.truncate(SEARCH_HISTORY_LIMIT);
  if let (Some(storage), Ok(json)) = (storage(), serde_json::to_string(&history)) {
    let _ = storage.set_item(SEARCH_HISTORY_KEY, &json);
  }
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

/// The signed-in account: the one kept on the TV, otherwise the one the Mac carried in the build.
pub fn session() -> Option<Session> {
  let stored = storage().and_then(|storage| storage.get_item(SESSION_KEY).ok().flatten()).and_then(|text| serde_json::from_str(&text).ok());
  if stored.is_some() {
    return stored;
  }
  BAKED_SESSION.and_then(|text| serde_json::from_str(text).ok())
}

pub fn save_session(session: &Session) {
  if let (Some(storage), Ok(json)) = (storage(), serde_json::to_string(session)) {
    let _ = storage.set_item(SESSION_KEY, &json);
  }
}

const PROGRESS_KEY: &str = "noxen.progress";
const CONTINUE_KEY: &str = "noxen.continue";

fn progress_map() -> serde_json::Map<String, serde_json::Value> {
  storage().and_then(|s| s.get_item(PROGRESS_KEY).ok().flatten()).and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

/// Where a title was left and how long it is, in seconds (`key` is like "movie:603").
pub fn progress_info(key: &str) -> Option<(f64, f64)> {
  let entry = progress_map().get(key).cloned()?;
  Some((entry.get("t")?.as_f64()?, entry.get("d")?.as_f64()?))
}

/// The episode and position saved for the title. Older TV entries were saved without an episode number.
pub fn progress(key: &str) -> Option<(Option<EpisodeNumber>, f64)> {
  let map = progress_map();
  let entry = map.get(key)?;
  Some((saved_episode(key, entry), entry.get("t")?.as_f64()?))
}

fn saved_episode(key: &str, entry: &serde_json::Value) -> Option<EpisodeNumber> {
  let episode = entry.get("episode").and_then(|value| serde_json::from_value(value.clone()).ok());
  episode.or_else(|| key.starts_with("tv:").then_some(EpisodeNumber::FIRST))
}

/// Saves the latest position, or clears it on completion if it belongs to the episode that finished.
pub fn set_progress(key: &str, episode: Option<EpisodeNumber>, left: Option<(f64, f64)>) -> bool {
  let mut map = progress_map();
  match left {
    Some((time, length)) => map.insert(key.to_string(), serde_json::json!({ "t": time.round(), "d": length.round(), "episode": episode })),
    None => {
      if map.get(key).is_some_and(|entry| saved_episode(key, entry) != episode) {
        return false;
      }
      map.remove(key)
    }
  };
  if let (Some(storage), Ok(json)) = (storage(), serde_json::to_string(&map)) {
    let _ = storage.set_item(PROGRESS_KEY, &json);
  }
  true
}

/// The titles left in the middle, newest first (the "İzlemeye Devam Edin" row).
pub fn continuing() -> Vec<Title> {
  storage().and_then(|s| s.get_item(CONTINUE_KEY).ok().flatten()).map(|text| parse_marks(&text)).unwrap_or_default()
}

pub fn set_continuing(title: Title, on: bool) {
  let mut list = continuing();
  set_mark(&mut list, title, on);
  if let Some(storage) = storage() {
    let _ = storage.set_item(CONTINUE_KEY, &marks_json(&list));
  }
}
