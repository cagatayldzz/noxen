//! TMDB season summaries and episode lists, with season and episode numbers for playback.

use crate::endpoint_url;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct EpisodeNumber {
  pub season: u32,
  pub episode: u32,
}

impl EpisodeNumber {
  pub const FIRST: Self = Self { season: 1, episode: 1 };
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Season {
  pub season_number: u32,
}

#[derive(Debug, Deserialize)]
pub struct Episode {
  pub episode_number: u32,
  #[serde(default)]
  pub name: String,
  pub still_path: Option<String>,
  pub runtime: Option<u32>,
}

pub fn season_url(id: u64, season: u32, language: &str) -> String {
  endpoint_url(&format!("/tv/{id}/season/{season}"), language)
}

pub fn parse_episodes(body: &str) -> Result<Vec<Episode>, String> {
  #[derive(Deserialize)]
  struct SeasonDetails {
    episodes: Vec<Episode>,
  }

  serde_json::from_str::<SeasonDetails>(body).map(|season| season.episodes).map_err(|error| error.to_string())
}
