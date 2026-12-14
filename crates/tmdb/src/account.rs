//! TMDB account features: signing in (the user approves on themoviedb.org), favorites, watchlist, ratings.
//! Only URL and body builders and parsers; the TV app does the requests.

use crate::{image_url, percent_encode, Kind, API_BASE};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// A signed-in TMDB account on this TV.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Session {
  pub session_id: String,
  pub account_id: u64,
  pub name: String,
  pub username: String,
  pub avatar_path: Option<String>,
}

impl Session {
  /// The name to show: the real name when the account has one.
  pub fn display_name(&self) -> &str {
    if self.name.is_empty() {
      &self.username
    } else {
      &self.name
    }
  }

  pub fn avatar_url(&self) -> Option<String> {
    self.avatar_path.as_deref().map(|path| image_url(path, "w185"))
  }
}

/// The lists of an account.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Library {
  Favorites,
  Watchlist,
  Rated,
}

impl Library {
  fn segment(self) -> &'static str {
    match self {
      Library::Favorites => "favorite",
      Library::Watchlist => "watchlist",
      Library::Rated => "rated",
    }
  }
}

pub fn token_url() -> String {
  format!("{API_BASE}/authentication/token/new")
}

pub fn session_url() -> String {
  format!("{API_BASE}/authentication/session/new")
}

pub fn delete_session_url() -> String {
  format!("{API_BASE}/authentication/session")
}

/// The page where the user approves the request token (on a phone or computer).
pub fn approve_url(request_token: &str) -> String {
  format!("https://www.themoviedb.org/authenticate/{}", percent_encode(request_token))
}

pub fn session_body(request_token: &str) -> String {
  json!({ "request_token": request_token }).to_string()
}

pub fn delete_session_body(session_id: &str) -> String {
  json!({ "session_id": session_id }).to_string()
}

fn string_field(body: &str, field: &str) -> Result<String, String> {
  let value: Value = serde_json::from_str(body).map_err(|error| error.to_string())?;
  value.get(field).and_then(Value::as_str).map(str::to_string).ok_or_else(|| format!("no {field} in the answer"))
}

/// Whether a sign-out needs no further try: TMDB ended the session, or no longer has it.
pub fn revocation_settled(answer: &Result<String, String>) -> bool {
  match answer {
    Ok(_) => true,
    Err(error) => error == "TMDB answered 404",
  }
}

pub fn parse_request_token(body: &str) -> Result<String, String> {
  string_field(body, "request_token")
}

pub fn parse_session_id(body: &str) -> Result<String, String> {
  string_field(body, "session_id")
}

pub fn account_url(session_id: &str) -> String {
  format!("{API_BASE}/account?session_id={}", percent_encode(session_id))
}

pub fn parse_account(body: &str, session_id: &str) -> Result<Session, String> {
  let value: Value = serde_json::from_str(body).map_err(|error| error.to_string())?;
  let text = |field: &str| value.get(field).and_then(Value::as_str).unwrap_or_default().to_string();
  Ok(Session {
    session_id: session_id.to_string(),
    account_id: value.get("id").and_then(Value::as_u64).ok_or("no account id in the answer")?,
    name: text("name"),
    username: text("username"),
    avatar_path: value.pointer("/avatar/tmdb/avatar_path").and_then(Value::as_str).map(str::to_string),
  })
}

/// One list of the account for movies or shows, newest first.
pub fn library_url(library: Library, kind: Kind, session: &Session, language: &str) -> String {
  let segment = if kind == Kind::Tv { "tv" } else { "movies" };
  format!(
    "{API_BASE}/account/{}/{}/{segment}?session_id={}&language={language}&sort_by=created_at.desc",
    session.account_id,
    library.segment(),
    percent_encode(&session.session_id)
  )
}

/// POST target for favorite and watchlist changes.
pub fn mark_url(library: Library, session: &Session) -> String {
  format!("{API_BASE}/account/{}/{}?session_id={}", session.account_id, library.segment(), percent_encode(&session.session_id))
}

/// Body for `mark_url`: add (`on`) or remove the title. `library` is `Favorites` or `Watchlist`.
pub fn mark_body(library: Library, kind: Kind, id: u64, on: bool) -> String {
  let flag = if library == Library::Watchlist { "watchlist" } else { "favorite" };
  json!({ "media_type": kind.as_str(), flag: on, "media_id": id }).to_string()
}

/// POST (rate) and DELETE (remove the rating) target.
pub fn rating_url(kind: Kind, id: u64, session: &Session) -> String {
  format!("{API_BASE}/{}/{id}/rating?session_id={}", kind.as_str(), percent_encode(&session.session_id))
}

/// Body for rating: 1 to 10.
pub fn rating_body(value: u8) -> String {
  json!({ "value": value.clamp(1, 10) }).to_string()
}

/// What the account says about one title.
pub fn states_url(kind: Kind, id: u64, session: &Session) -> String {
  format!("{API_BASE}/{}/{id}/account_states?session_id={}", kind.as_str(), percent_encode(&session.session_id))
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct States {
  pub favorite: bool,
  pub watchlist: bool,
  /// The account's rating, 1 to 10.
  pub rating: Option<u8>,
}

/// TMDB answers `"rated": false` or `"rated": {"value": 8.0}`.
pub fn parse_states(body: &str) -> Result<States, String> {
  let value: Value = serde_json::from_str(body).map_err(|error| error.to_string())?;
  let flag = |field: &str| value.get(field).and_then(Value::as_bool).unwrap_or(false);
  Ok(States {
    favorite: flag("favorite"),
    watchlist: flag("watchlist"),
    rating: value.pointer("/rated/value").and_then(Value::as_f64).map(|rating| rating.round().clamp(1.0, 10.0) as u8),
  })
}
