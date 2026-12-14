//! TMDB API types and URL builders shared by the TV app (no I/O).

mod account;
mod episodes;
mod marks;
mod player_events;

pub use account::*;
pub use episodes::*;
pub use marks::{contains_mark, marks_json, parse_marks, set_mark};
pub use player_events::{parse_player_event, PlayerChoice, PlayerEvent, PlayerSetting, PlayerState};

use serde::{Deserialize, Serialize};

pub(crate) const API_BASE: &str = "https://api.themoviedb.org/3";
const IMAGE_BASE: &str = "https://image.tmdb.org/t/p";

/// A movie or TV show as returned by the `trending` and list endpoints.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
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
  pub release_date: Option<String>,
  pub first_air_date: Option<String>,
}

impl Title {
  /// The release year of a movie or the first air year of a show.
  pub fn year(&self) -> Option<&str> {
    let date = self.release_date.as_deref().filter(|d| !d.is_empty()).or(self.first_air_date.as_deref())?;
    date.get(..4)
  }

  /// "Film" or "Dizi". `list_path` is the endpoint the title came from, used when TMDB does not say.
  pub fn kind_label(&self, list_path: &str) -> &'static str {
    match self.media_type.as_deref() {
      Some("tv") => "Dizi",
      Some("movie") => "Film",
      _ if list_path.contains("/tv") => "Dizi",
      _ => "Film",
    }
  }

  /// False for people in search results.
  pub fn is_playable(&self) -> bool {
    self.media_type.as_deref() != Some("person")
  }

  /// Movie or show, from TMDB's `media_type` or the endpoint the title came from.
  pub fn kind(&self, list_path: &str) -> Kind {
    if self.kind_label(list_path) == "Dizi" {
      Kind::Tv
    } else {
      Kind::Movie
    }
  }

  /// The line under a title: "2024 · ★ 8.1 · Film".
  pub fn meta(&self, list_path: &str) -> String {
    let mut parts = Vec::new();
    if let Some(year) = self.year() {
      parts.push(year.to_string());
    }
    if self.vote_average > 0.0 {
      parts.push(format!("★ {:.1}", self.vote_average));
    }
    parts.push(self.kind_label(list_path).to_string());
    parts.join(" · ")
  }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
struct Page {
  results: Vec<Title>,
  #[serde(default)]
  total_results: u32,
}

/// One page of an account list: the titles and how many the whole list has.
#[derive(Debug, Clone, PartialEq)]
pub struct ListPage {
  pub titles: Vec<Title>,
  pub total: u32,
}

/// Parses an account list page; titles that carry no `media_type` get `kind`.
pub fn parse_list_page(body: &str, kind: Kind) -> Result<ListPage, String> {
  let page: Page = serde_json::from_str(body).map_err(|error| error.to_string())?;
  let titles = page
    .results
    .into_iter()
    .map(|mut title| {
      title.media_type.get_or_insert_with(|| kind.as_str().to_string());
      title
    })
    .collect();
  Ok(ListPage { titles, total: page.total_results })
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

/// One page of the header menu: its name and its poster rows (label, endpoint path).
pub struct Section {
  pub label: &'static str,
  pub rows: &'static [(&'static str, &'static str)],
}

/// The header tabs after "Ara", in order. Anime is Japanese animation (TMDB genre 16, original language `ja`).
pub const SECTIONS: &[Section] = &[
  Section {
    label: "Anasayfa",
    rows: &[
      ("Bu hafta trend: İlk 10", "/trending/all/week"),
      ("Şimdi vizyonda", "/movie/now_playing"),
      ("Popüler filmler", "/movie/popular"),
      ("Popüler diziler", "/tv/popular"),
      ("Aksiyon filmleri", "/discover/movie?with_genres=28&sort_by=popularity.desc"),
      ("Komedi filmleri", "/discover/movie?with_genres=35&sort_by=popularity.desc"),
      ("Bilim kurgu", "/discover/movie?with_genres=878&sort_by=popularity.desc"),
      ("Dram dizileri", "/discover/tv?with_genres=18&sort_by=popularity.desc"),
      ("Korku filmleri", "/discover/movie?with_genres=27&sort_by=popularity.desc"),
      ("Belgeseller", "/discover/movie?with_genres=99&sort_by=popularity.desc"),
      ("En çok oy alan filmler", "/movie/top_rated"),
      ("En çok oy alan diziler", "/tv/top_rated"),
      ("Yakında", "/movie/upcoming"),
    ],
  },
  Section {
    label: "Filmler",
    rows: &[
      ("Popüler", "/movie/popular"),
      ("Vizyondakiler", "/movie/now_playing"),
      ("Aksiyon", "/discover/movie?with_genres=28&sort_by=popularity.desc"),
      ("Komedi", "/discover/movie?with_genres=35&sort_by=popularity.desc"),
      ("Bilim kurgu", "/discover/movie?with_genres=878&sort_by=popularity.desc"),
      ("Gerilim", "/discover/movie?with_genres=53&sort_by=popularity.desc"),
      ("Romantik", "/discover/movie?with_genres=10749&sort_by=popularity.desc"),
      ("Dram", "/discover/movie?with_genres=18&sort_by=popularity.desc"),
      ("Korku", "/discover/movie?with_genres=27&sort_by=popularity.desc"),
      ("En çok oy alanlar", "/movie/top_rated"),
      ("Yakında", "/movie/upcoming"),
    ],
  },
  Section {
    label: "Diziler",
    rows: &[
      ("Popüler", "/tv/popular"),
      ("Yayında olanlar", "/tv/on_the_air"),
      ("Bugün yayınlananlar", "/tv/airing_today"),
      ("Dram", "/discover/tv?with_genres=18&sort_by=popularity.desc"),
      ("Komedi", "/discover/tv?with_genres=35&sort_by=popularity.desc"),
      ("Suç", "/discover/tv?with_genres=80&sort_by=popularity.desc"),
      ("Bilim kurgu ve fantastik", "/discover/tv?with_genres=10765&sort_by=popularity.desc"),
      ("Belgesel", "/discover/tv?with_genres=99&sort_by=popularity.desc"),
      ("En çok oy alanlar", "/tv/top_rated"),
    ],
  },
  Section {
    label: "Animeler",
    rows: &[
      ("Popüler animeler", "/discover/tv?with_genres=16&with_original_language=ja&sort_by=popularity.desc"),
      ("En çok oy alan animeler", "/discover/tv?with_genres=16&with_original_language=ja&sort_by=vote_average.desc&vote_count.gte=300"),
      ("Anime filmleri", "/discover/movie?with_genres=16&with_original_language=ja&sort_by=popularity.desc"),
    ],
  },
];

/// Full request URL for an endpoint path from `SECTIONS` (the path may already have a query).
pub fn endpoint_url(path: &str, language: &str) -> String {
  let separator = if path.contains('?') { '&' } else { '?' };
  format!("{API_BASE}{path}{separator}language={language}")
}

/// Request URL for the search box: movies and shows (and people, which `Title::is_playable` filters out).
pub fn search_url(query: &str, language: &str) -> String {
  format!("{API_BASE}/search/multi?query={}&language={language}&include_adult=false", percent_encode(query))
}

pub(crate) fn percent_encode(text: &str) -> String {
  text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Poster or backdrop URL; `size` is a TMDB size such as `w342` or `w1280`.
pub fn image_url(path: &str, size: &str) -> String {
  format!("{IMAGE_BASE}/{size}{path}")
}

/// Parses the body of a list endpoint into titles.
pub fn parse_titles(body: &str) -> Result<Vec<Title>, String> {
  serde_json::from_str::<Page>(body).map(|page| page.results).map_err(|error| error.to_string())
}

/// Request URL for the detail screen: the title plus its cast in one call.
pub fn details_url(kind: Kind, id: u64, language: &str) -> String {
  format!("{API_BASE}/{}/{id}?language={language}&append_to_response=credits,recommendations", kind.as_str())
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
struct Named {
  name: String,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
struct Recommendations {
  #[serde(default)]
  results: Vec<Title>,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
struct Credits {
  #[serde(default)]
  cast: Vec<Named>,
}

/// What the detail screen shows about one movie or show.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Details {
  #[serde(alias = "name")]
  pub title: String,
  #[serde(default)]
  pub tagline: String,
  #[serde(default)]
  pub overview: String,
  #[serde(default)]
  pub vote_average: f32,
  pub release_date: Option<String>,
  pub first_air_date: Option<String>,
  pub runtime: Option<u32>,
  #[serde(default)]
  episode_run_time: Vec<u32>,
  pub number_of_seasons: Option<u32>,
  #[serde(default)]
  pub seasons: Vec<Season>,
  #[serde(default)]
  genres: Vec<Named>,
  #[serde(default)]
  credits: Credits,
  #[serde(default)]
  recommendations: Recommendations,
  pub backdrop_path: Option<String>,
  pub poster_path: Option<String>,
}

impl Details {
  pub fn genres(&self) -> Vec<&str> {
    self.genres.iter().map(|genre| genre.name.as_str()).collect()
  }

  /// The first `count` cast members.
  pub fn cast(&self, count: usize) -> Vec<&str> {
    self.credits.cast.iter().take(count).map(|person| person.name.as_str()).collect()
  }

  /// Titles TMDB recommends after this one.
  pub fn recommendations(&self) -> &[Title] {
    &self.recommendations.results
  }

  /// "2024 · ★ 8.1 · 2 sa 15 dk" (or "3 sezon" for shows).
  pub fn meta(&self) -> String {
    let mut parts = Vec::new();
    let date = self.release_date.as_deref().filter(|d| !d.is_empty()).or(self.first_air_date.as_deref());
    if let Some(year) = date.and_then(|d| d.get(..4)) {
      parts.push(year.to_string());
    }
    if self.vote_average > 0.0 {
      parts.push(format!("★ {:.1}", self.vote_average));
    }
    if let Some(seasons) = self.number_of_seasons {
      parts.push(format!("{seasons} sezon"));
    }
    let minutes = self.runtime.filter(|m| *m > 0).or(self.episode_run_time.first().copied());
    if let Some(minutes) = minutes {
      parts.push(if minutes >= 60 { format!("{} sa {} dk", minutes / 60, minutes % 60) } else { format!("{minutes} dk") });
    }
    parts.join(" · ")
  }
}

/// The details as a list entry (for lists kept on the TV, such as the watched list).
pub fn details_title(details: &Details, id: u64, kind: Kind) -> Title {
  Title {
    id,
    title: details.title.clone(),
    poster_path: details.poster_path.clone(),
    backdrop_path: details.backdrop_path.clone(),
    overview: details.overview.clone(),
    vote_average: details.vote_average,
    media_type: Some(kind.as_str().to_string()),
    release_date: details.release_date.clone(),
    first_air_date: details.first_air_date.clone(),
  }
}

/// Parses the body of the details endpoint.
pub fn parse_details(body: &str) -> Result<Details, String> {
  serde_json::from_str(body).map_err(|error| error.to_string())
}

/// Player origin; messages from the player come from here.
pub const PLAYER_ORIGIN: &str = "https://embed.vidrift.net";

/// Full-screen player URL for a movie or the first episode of a show.
pub fn player_url(kind: Kind, id: u64, title: &str) -> String {
  match kind {
    Kind::Movie => embed_url(&format!("movie/{id}"), title),
    Kind::Tv => episode_player_url(id, title, EpisodeNumber::FIRST),
  }
}

/// Full-screen player URL for a specific TV episode.
pub fn episode_player_url(id: u64, title: &str, number: EpisodeNumber) -> String {
  embed_url(&format!("tv/{id}/{}/{}", number.season, number.episode), title)
}

fn embed_url(path: &str, title: &str) -> String {
  let title = percent_encode(title);
  format!("{PLAYER_ORIGIN}/embed/{path}?title={title}&brand=NOXEN&exit=1&uiScale=1.5&sub=tr")
}
