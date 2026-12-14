//! Messages of the embedded player (`vidrift:*`) as typed, bounded values. The TV app checks the sender first; a
//! message of an unknown type, or with a number that is missing, not finite or out of range, changes nothing.

use crate::EpisodeNumber;
use serde_json::Value;

/// Longer messages are ignored whole.
const MAX_MESSAGE: usize = 256 * 1024;
const MAX_CHOICES: usize = 500;
const MAX_TEXT: usize = 300;
/// A week: no film or episode is longer.
const MAX_SECONDS: f64 = 7.0 * 24.0 * 3600.0;
/// Players report a position slightly past the end.
const END_TOLERANCE: f64 = 5.0;
const MAX_SEASON: u64 = 1_000;
const MAX_EPISODE: u64 = 100_000;

#[derive(Debug, Clone, PartialEq)]
pub enum PlayerEvent {
  Exit,
  Ended,
  Paused { time: Option<f64> },
  Unpaused { time: Option<f64> },
  CommandError { command: String, field: String },
  Episode(EpisodeNumber),
  Progress { time: f64, duration: f64 },
  State(PlayerState),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlayerState {
  pub time: Option<f64>,
  pub paused: Option<bool>,
  pub quality: PlayerSetting,
  pub server: PlayerSetting,
  pub audio: PlayerSetting,
  pub subtitle: PlayerSetting,
}

/// The current value of one setting and, when the message lists them, the choices.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlayerSetting {
  pub current: Option<String>,
  pub choices: Option<Vec<PlayerChoice>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlayerChoice {
  pub value: String,
  pub label: String,
  /// A server the player could not use.
  pub failed: bool,
}

/// A position or length in seconds.
fn seconds(value: &Value) -> Option<f64> {
  value.as_f64().filter(|seconds| seconds.is_finite() && (0.0..=MAX_SECONDS).contains(seconds))
}

fn whole(value: &Value, max: u64) -> Option<u32> {
  let number = value.as_f64().filter(|number| number.fract() == 0.0 && (0.0..=max as f64).contains(number))?;
  Some(number as u32)
}

fn text(value: &Value) -> Option<String> {
  let text = match value {
    Value::String(text) => text.clone(),
    Value::Number(number) => number.to_string(),
    _ => return None,
  };
  (text.chars().count() <= MAX_TEXT).then_some(text)
}

fn setting(data: &Value, current: &str, list: &str) -> PlayerSetting {
  let choices = data[list].as_array().map(|items| {
    items
      .iter()
      .take(MAX_CHOICES)
      .filter_map(|item| {
        let value = text(&item["value"])?;
        let label = text(&item["label"]).unwrap_or_else(|| value.clone());
        Some(PlayerChoice { value, label, failed: item["state"] == "failed" })
      })
      .collect()
  });
  PlayerSetting { current: text(&data[current]), choices }
}

/// The message (its JSON text) as an event, or nothing.
pub fn parse_player_event(message: &str) -> Option<PlayerEvent> {
  if message.len() > MAX_MESSAGE {
    return None;
  }
  let data: Value = serde_json::from_str(message).ok()?;
  let time = || seconds(&data["currentTime"]);
  Some(match data["type"].as_str()? {
    "vidrift:exit" => PlayerEvent::Exit,
    "vidrift:ended" => PlayerEvent::Ended,
    "vidrift:paused" => PlayerEvent::Paused { time: time() },
    "vidrift:unpaused" => PlayerEvent::Unpaused { time: time() },
    "vidrift:command-error" => {
      PlayerEvent::CommandError { command: text(&data["command"]).unwrap_or_default(), field: text(&data["field"]).unwrap_or_default() }
    }
    "vidrift:episode" => {
      PlayerEvent::Episode(EpisodeNumber { season: whole(&data["season"], MAX_SEASON)?, episode: whole(&data["episode"], MAX_EPISODE)? })
    }
    "vidrift:progress" => {
      let (time, duration) = (time()?, seconds(&data["duration"])?);
      if duration <= 0.0 || time > duration + END_TOLERANCE {
        return None;
      }
      PlayerEvent::Progress { time, duration }
    }
    "vidrift:state" => PlayerEvent::State(PlayerState {
      time: time(),
      paused: data["paused"].as_bool(),
      quality: setting(&data, "quality", "qualities"),
      server: setting(&data, "server", "servers"),
      audio: setting(&data, "audio", "audios"),
      subtitle: setting(&data, "subtitle", "subtitles"),
    }),
    _ => return None,
  })
}
