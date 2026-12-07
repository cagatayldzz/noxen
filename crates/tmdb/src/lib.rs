//! TMDB API types and URL builders shared by the TV app (no I/O).

use serde::Deserialize;

const API_BASE: &str = "https://api.themoviedb.org/3";
const IMAGE_BASE: &str = "https://image.tmdb.org/t/p";

/// A movie or TV show as returned by the `trending` and list endpoints.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Title {
  pub id: u64,
  /// Movies use `title`, shows use `name`.
  #[serde(alias = "name")]
  pub title: String,
  pub poster_path: Option<String>,
  pub backdrop_path: Option<String>,
  #[serde(default)]
  pub overview: String,
  #[serde(default)]
  pub vote_average: f32,
  pub media_type: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
struct Page {
  results: Vec<Title>,
}

/// Kind of title, used for endpoints and for the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
  Movie,
  Tv,
}

impl Kind {
  pub fn as_str(self) -> &'static str {
    match self {
      Kind::Movie => "movie",
      Kind::Tv => "tv",
    }
  }
}

/// Home screen rows, in display order.
pub const HOME_ROWS: &[(&str, &str)] = &[
  ("Trending this week", "/trending/all/week"),
  ("Popular movies", "/movie/popular"),
  ("Top rated movies", "/movie/top_rated"),
  ("Popular shows", "/tv/popular"),
];

/// Full request URL for an endpoint path from `HOME_ROWS`.
pub fn endpoint_url(path: &str, language: &str) -> String {
  format!("{API_BASE}{path}?language={language}")
}

/// Poster or backdrop URL; `size` is a TMDB size such as `w342` or `w1280`.
pub fn image_url(path: &str, size: &str) -> String {
  format!("{IMAGE_BASE}/{size}{path}")
}

/// Parses the body of a list endpoint into titles.
pub fn parse_titles(body: &str) -> Result<Vec<Title>, String> {
  serde_json::from_str::<Page>(body).map(|page| page.results).map_err(|error| error.to_string())
}
