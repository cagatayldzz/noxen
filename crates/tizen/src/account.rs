//! Disconnects the TMDB session older versions kept on this Mac and built into the TV app. The TV now signs in by
//! itself at run time (QR code), so nothing here signs in any more.

use anyhow::{Context, Result};
use noxen_tmdb::{delete_session_body, delete_session_url, Session};
use std::{
  path::{Path, PathBuf},
  time::Duration,
};

fn session_file() -> PathBuf {
  noxen_storage::data_dir().join("tmdb_session.json")
}

fn saved(file: &Path) -> Option<Session> {
  serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()
}

/// The id of the old saved session, for the check that no build contains it.
pub fn saved_session_id() -> Option<String> {
  saved(&session_file()).map(|session| session.session_id)
}

/// Ends the session on TMDB and deletes it from this Mac.
pub fn disconnect() -> Result<String> {
  disconnect_file(&session_file(), revoke)
}

/// The file is deleted even when TMDB cannot be told; the message then says how to end the session by hand.
pub fn disconnect_file(file: &Path, revoke: impl FnOnce(&str) -> Result<(), String>) -> Result<String> {
  if !file.exists() {
    return Ok("no TMDB session is saved on this Mac\n".into());
  }
  let revoked = match saved(file) {
    Some(session) => revoke(&session.session_id),
    None => Err("the saved session cannot be read".into()),
  };
  std::fs::remove_file(file).with_context(|| format!("cannot delete {}", file.display()))?;
  Ok(match revoked {
    Ok(()) => "TMDB session ended and removed from this Mac\n".into(),
    Err(error) => format!(
      "the session was removed from this Mac, but TMDB did not end it ({error}); \
       remove it at https://www.themoviedb.org/settings/sessions\n"
    ),
  })
}

fn revoke(session_id: &str) -> Result<(), String> {
  let token = crate::settings::tmdb_token().ok_or("no TMDB token")?;
  let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).timeout_global(Some(Duration::from_secs(30))).build().into();
  let response = agent
    .delete(delete_session_url())
    .header("Authorization", &format!("Bearer {token}"))
    .header("Content-Type", "application/json;charset=utf-8")
    .force_send_body()
    .send(delete_session_body(session_id).as_bytes())
    .map_err(|error| error.to_string())?;
  match response.status().as_u16() {
    // 404: the session is already gone.
    200..=299 | 404 => Ok(()),
    status => Err(format!("TMDB answered {status}")),
  }
}
