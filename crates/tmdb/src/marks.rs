//! Lists kept on the TV itself (the watched list): TMDB has no "watched" list, so Noxen stores one.

use crate::{Kind, Title};

/// Parses the stored JSON; anything unreadable is an empty list.
pub fn parse_marks(text: &str) -> Vec<Title> {
  serde_json::from_str(text).unwrap_or_default()
}

pub fn marks_json(list: &[Title]) -> String {
  serde_json::to_string(list).unwrap_or_else(|_| "[]".to_string())
}

fn same(a: &Title, kind: Kind, id: u64) -> bool {
  a.id == id && a.kind("") == kind
}

pub fn contains_mark(list: &[Title], kind: Kind, id: u64) -> bool {
  list.iter().any(|title| same(title, kind, id))
}

/// Adds the title (newest first) or removes it. `title.media_type` must say movie or tv.
pub fn set_mark(list: &mut Vec<Title>, title: Title, on: bool) {
  let kind = title.kind("");
  list.retain(|existing| !same(existing, kind, title.id));
  if on {
    list.insert(0, title);
  }
}
