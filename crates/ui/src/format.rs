//! Text for the history list: how long ago a step ran and how long it took.

use crate::i18n::{tr, trf};
use gpui_kit::SharedString;
use noxen_storage::Language;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub fn ago(language: Language, at: u64) -> SharedString {
  let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO).as_secs();
  let seconds = now.saturating_sub(at);
  match seconds {
    0..=59 => tr(language, "justNow"),
    60..=3599 => trf(language, "minutesAgo", &[&(seconds / 60).to_string()]),
    3600..=86399 => trf(language, "hoursAgo", &[&(seconds / 3600).to_string()]),
    _ => trf(language, "daysAgo", &[&(seconds / 86400).to_string()]),
  }
}

pub fn duration(millis: u64) -> String {
  if millis < 1000 {
    format!("{millis} ms")
  } else {
    format!("{:.1} s", millis as f64 / 1000.)
  }
}
