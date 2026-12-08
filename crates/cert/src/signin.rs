//! Samsung account sign-in: the browser opens Samsung's sign-in page, and Samsung posts the token to a
//! small listener on this Mac (port 4794). The password is only ever typed on Samsung's page.

use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::{
  io::{Read, Write},
  net::{TcpListener, TcpStream},
  time::{Duration, Instant},
};

const SIGN_IN_GATE: &str = "https://account.samsung.com/accounts/be1dce529476c1a6d407c4c7578c31bd/signInGate";
const CLIENT_ID: &str = "v285zxnl3h";
pub const PORT: u16 = 4794;
const PATH: &str = "/signin/callback";

/// What Samsung hands back after a sign-in.
#[derive(Debug, Clone, Deserialize)]
pub struct Auth {
  pub access_token: String,
  #[serde(rename = "userId")]
  pub user_id: String,
  /// The account's email; the distributor certificate carries it.
  #[serde(rename = "inputEmailID", default)]
  pub email: String,
}

/// The address to open in the browser. `state` ties the answer to this attempt.
pub fn authorize_url(state: &str) -> String {
  let redirect = format!("http://localhost:{PORT}{PATH}");
  format!("{SIGN_IN_GATE}?locale=&clientId={CLIENT_ID}&redirect_uri={}&state={}&tokenType=TOKEN", encode(&redirect), encode(state))
}

/// Opens the browser, waits for the sign-in (up to `timeout`) and returns the account.
/// `say` receives the sign-in address too, for a Mac whose browser does not open.
pub fn sign_in(timeout: Duration, say: &dyn Fn(&str)) -> Result<Auth> {
  let listener =
    TcpListener::bind(("127.0.0.1", PORT)).with_context(|| format!("port {PORT} is in use; close whatever is using it (Apps2Samsung?) and retry"))?;
  listener.set_nonblocking(true)?;
  let state = random_state()?;
  let url = authorize_url(&state);
  say("Samsung sign-in: opening the browser. Sign in with your Samsung account there.");
  say(&url);
  let _ = std::process::Command::new("open").arg(&url).status();
  let started = Instant::now();
  loop {
    if started.elapsed() > timeout {
      bail!("no Samsung sign-in arrived in {} minutes", timeout.as_secs() / 60);
    }
    match listener.accept() {
      Ok((mut stream, _)) => {
        if let Some(auth) = handle(&mut stream, &state) {
          return Ok(auth);
        }
      }
      Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(200)),
      Err(error) => return Err(error.into()),
    }
  }
}

/// Answers one request. Only a POST to the callback with this attempt's `state` counts as the sign-in.
fn handle(stream: &mut TcpStream, state: &str) -> Option<Auth> {
  stream.set_nonblocking(false).ok()?;
  stream.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
  let (method, path, body) = read_request(stream)?;
  let auth = (method == "POST" && path.starts_with(PATH)).then(|| parse_callback(&body, state)).and_then(Result::ok);
  let (status, text) = match (&auth, path.starts_with(PATH)) {
    (Some(_), _) => ("200 OK", "Signed in. You can close this tab and go back to Noxen."),
    (None, true) => ("400 Bad Request", "Invalid sign-in response."),
    (None, false) => ("404 Not Found", "Not found"),
  };
  let _ = write!(
    stream,
    "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
    text.len()
  );
  auth
}

fn read_request(stream: &mut TcpStream) -> Option<(String, String, String)> {
  let mut data = Vec::new();
  let mut buffer = [0u8; 4096];
  let header_end = loop {
    if let Some(at) = data.windows(4).position(|window| window == b"\r\n\r\n") {
      break at;
    }
    let read = stream.read(&mut buffer).ok()?;
    if read == 0 || data.len() > 1 << 20 {
      return None;
    }
    data.extend_from_slice(&buffer[..read]);
  };
  let head = String::from_utf8_lossy(&data[..header_end]).to_string();
  let mut lines = head.split("\r\n");
  let mut request = lines.next()?.split(' ');
  let (method, path) = (request.next()?.to_string(), request.next()?.to_string());
  let length: usize = lines
    .filter_map(|line| line.split_once(':'))
    .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
    .and_then(|(_, value)| value.trim().parse().ok())
    .unwrap_or(0);
  let mut body = data[header_end + 4..].to_vec();
  while body.len() < length {
    let read = stream.read(&mut buffer).ok()?;
    if read == 0 {
      break;
    }
    body.extend_from_slice(&buffer[..read]);
  }
  Some((method, path, String::from_utf8_lossy(&body).to_string()))
}

/// The body Samsung posts: URL-encoded `state=...&code=<JSON of the account>`.
pub fn parse_callback(body: &str, expected_state: &str) -> Result<Auth> {
  let field = |name: &str| body.split('&').filter_map(|part| part.split_once('=')).find(|(key, _)| *key == name).map(|(_, value)| decode(value));
  if field("state").as_deref() != Some(expected_state) {
    bail!("the sign-in answer does not belong to this attempt");
  }
  let code = field("code").context("the sign-in answer has no code")?;
  let auth: Auth = serde_json::from_str(&code).context("the sign-in answer is not the expected JSON")?;
  if auth.access_token.is_empty() || auth.user_id.is_empty() {
    bail!("the sign-in answer has no access token");
  }
  Ok(auth)
}

fn random_state() -> Result<String> {
  let mut bytes = [0u8; 16];
  std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
  Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn encode(text: &str) -> String {
  text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn decode(text: &str) -> String {
  let bytes = text.as_bytes();
  let mut out = Vec::with_capacity(bytes.len());
  let mut i = 0;
  while i < bytes.len() {
    match bytes[i] {
      b'%' if i + 2 < bytes.len() && u8::from_str_radix(&text[i + 1..i + 3], 16).is_ok() => {
        out.push(u8::from_str_radix(&text[i + 1..i + 3], 16).unwrap_or(b'%'));
        i += 3;
      }
      b'+' => {
        out.push(b' ');
        i += 1;
      }
      byte => {
        out.push(byte);
        i += 1;
      }
    }
  }
  String::from_utf8_lossy(&out).to_string()
}
