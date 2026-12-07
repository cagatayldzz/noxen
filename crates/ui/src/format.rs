//! Text for the history list: local time and duration.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// "12:34:56" in UTC offset-free form is misleading, so ask the system for local time through `date`-free math:
/// the history stores Unix seconds and the list shows how long ago they were.
pub fn ago(at: u64) -> String {
  let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO).as_secs();
  let seconds = now.saturating_sub(at);
  match seconds {
    0..=59 => "just now".into(),
    60..=3599 => format!("{} min ago", seconds / 60),
    3600..=86399 => format!("{} h ago", seconds / 3600),
    _ => format!("{} d ago", seconds / 86400),
  }
}

pub fn duration(millis: u64) -> String {
  if millis < 1000 {
    format!("{millis} ms")
  } else {
    format!("{:.1} s", millis as f64 / 1000.)
  }
}
