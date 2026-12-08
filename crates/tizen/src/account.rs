//! The TMDB account, connected from the Mac: the user approves a request token on themoviedb.org in the browser (the
//! password is never typed into Noxen), and the session is kept in the data directory. Every TV build carries it
//! (`TMDB_SESSION`), so a reinstall never leaves the TV signed out.

use anyhow::{bail, Context, Result};
use noxen_tmdb::{account_url, approve_url, parse_account, parse_request_token, parse_session_id, session_body, session_url, token_url, Session};
use std::{io::Read, path::PathBuf, time::Duration};

const POLL: Duration = Duration::from_secs(2);
const POLLS: u32 = 150;

fn session_file() -> PathBuf {
  noxen_storage::data_dir().join("tmdb_session.json")
}

/// The saved session as JSON (the format the TV keeps in its local storage), if the account was connected.
pub fn session_json() -> Option<String> {
  let text = std::fs::read_to_string(session_file()).ok()?;
  serde_json::from_str::<Session>(&text).ok().map(|_| text)
}

fn agent() -> ureq::Agent {
  ureq::Agent::config_builder().http_status_as_error(false).timeout_global(Some(Duration::from_secs(30))).build().into()
}

fn request(agent: &ureq::Agent, token: &str, url: &str, body: Option<String>) -> Result<(u16, String)> {
  let auth = format!("Bearer {token}");
  let mut response = match body {
    Some(body) => agent.post(url).header("Authorization", &auth).header("Content-Type", "application/json;charset=utf-8").send(body.as_bytes()),
    None => agent.get(url).header("Authorization", &auth).call(),
  }
  .with_context(|| format!("cannot reach TMDB ({url})"))?;
  let status = response.status().as_u16();
  let mut text = String::new();
  response.body_mut().as_reader().read_to_string(&mut text)?;
  Ok((status, text))
}

/// Asks for a request token, opens the approval page in the browser and waits until the user approves it.
pub fn connect() -> Result<String> {
  let token = crate::settings::tmdb_token().context("add the TMDB token first (guide step 2)")?;
  let agent = agent();
  let (status, body) = request(&agent, &token, &token_url(), None)?;
  let request_token = parse_request_token(&body).map_err(|error| anyhow::anyhow!("TMDB answered {status}: {error}"))?;
  let url = approve_url(&request_token);
  eprintln!("Opening themoviedb.org: sign in there and press Approve.");
  std::process::Command::new("open").arg(&url).status().context("cannot open the browser")?;
  for _ in 0..POLLS {
    std::thread::sleep(POLL);
    // Until the user approves, TMDB answers an error: ask again.
    let (_, body) = request(&agent, &token, &session_url(), Some(session_body(&request_token)))?;
    let Ok(session_id) = parse_session_id(&body) else { continue };
    let (_, body) = request(&agent, &token, &account_url(&session_id), None)?;
    let session = parse_account(&body, &session_id).map_err(|error| anyhow::anyhow!("cannot read the account: {error}"))?;
    save(&session)?;
    return Ok(format!("TMDB account connected: {} (the next build carries it to the TV)\n", session.display_name()));
  }
  bail!("TMDB was not approved within 5 minutes; press the button again")
}

fn save(session: &Session) -> Result<()> {
  let path = session_file();
  if let Some(dir) = path.parent() {
    std::fs::create_dir_all(dir)?;
  }
  std::fs::write(&path, serde_json::to_string(session)?)?;
  #[cfg(unix)]
  {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
  }
  Ok(())
}
