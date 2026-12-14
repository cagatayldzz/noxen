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
const MAX_HEAD: usize = 8 * 1024;
const MAX_BODY: usize = 32 * 1024;
/// For one connection from the first byte to the last, however slowly it sends.
const REQUEST_DEADLINE: Duration = Duration::from_secs(5);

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
  let state = random_state()?;
  let url = authorize_url(&state);
  say("Samsung sign-in: opening the browser. Sign in with your Samsung account there.");
  say(&url);
  let _ = std::process::Command::new("open").arg(&url).status();
  wait_for_callback(&listener, &state, timeout)
}

/// Answers connections on `listener` until the sign-in of this attempt arrives, or `timeout` passes.
pub fn wait_for_callback(listener: &TcpListener, state: &str, timeout: Duration) -> Result<Auth> {
  listener.set_nonblocking(true)?;
  let started = Instant::now();
  loop {
    if started.elapsed() > timeout {
      bail!("no Samsung sign-in arrived in {} minutes", timeout.as_secs() / 60);
    }
    match listener.accept() {
      Ok((mut stream, _)) => {
        if let Some(auth) = handle(&mut stream, state) {
          return Ok(auth);
        }
      }
      Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(50)),
      Err(error) => return Err(error.into()),
    }
  }
}

/// Only the callback path itself, with or without a query.
fn is_callback(path: &str) -> bool {
  path.strip_prefix(PATH).is_some_and(|rest| rest.is_empty() || rest.starts_with('?'))
}

/// Answers one request. Only a POST to the callback with this attempt's `state` counts as the sign-in.
fn handle(stream: &mut TcpStream, state: &str) -> Option<Auth> {
  stream.set_nonblocking(false).ok()?;
  stream.set_write_timeout(Some(REQUEST_DEADLINE)).ok()?;
  let request = read_request(stream);
  let auth = request
    .as_ref()
    .filter(|request| request.method == "POST" && is_callback(&request.path))
    .and_then(|request| parse_callback(&request.body, state).ok());
  let (status, text) = match (&auth, &request) {
    (Some(_), _) => ("200 OK", "Signed in. You can close this tab and go back to Noxen."),
    (None, Some(request)) if !is_callback(&request.path) => ("404 Not Found", "Not found"),
    (None, _) => ("400 Bad Request", "Invalid sign-in response."),
  };
  let _ = write!(
    stream,
    "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
    text.len()
  );
  auth
}

struct Request {
  method: String,
  path: String,
  body: String,
}

/// Reads more of the request into `data`; nothing when the peer stopped or the deadline of the whole request passed.
fn read_more(stream: &mut TcpStream, data: &mut Vec<u8>, deadline: Instant) -> Option<()> {
  let left = deadline.checked_duration_since(Instant::now()).filter(|left| !left.is_zero())?;
  stream.set_read_timeout(Some(left)).ok()?;
  let mut buffer = [0u8; 4096];
  let read = stream.read(&mut buffer).ok().filter(|read| *read > 0)?;
  data.extend_from_slice(&buffer[..read]);
  Some(())
}

/// One whole request within the size limits, or nothing.
fn read_request(stream: &mut TcpStream) -> Option<Request> {
  let deadline = Instant::now() + REQUEST_DEADLINE;
  let mut data = Vec::new();
  let header_end = loop {
    if let Some(at) = data.windows(4).position(|window| window == b"\r\n\r\n") {
      break at;
    }
    if data.len() > MAX_HEAD {
      return None;
    }
    read_more(stream, &mut data, deadline)?;
  };
  if header_end > MAX_HEAD {
    return None;
  }
  let head = std::str::from_utf8(&data[..header_end]).ok()?;
  let mut lines = head.split("\r\n");
  let mut first = lines.next()?.split(' ');
  let (method, path, version) = (first.next()?.to_string(), first.next()?.to_string(), first.next()?);
  if !version.starts_with("HTTP/1.") || first.next().is_some() {
    return None;
  }
  let mut length = None;
  for line in lines {
    let (name, value) = line.split_once(':')?;
    if name.eq_ignore_ascii_case("transfer-encoding") {
      return None;
    }
    if name.eq_ignore_ascii_case("content-length") {
      let value = value.trim();
      if length.is_some() || value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
      }
      length = Some(value.parse::<usize>().ok().filter(|length| *length <= MAX_BODY)?);
    }
  }
  let length = length.unwrap_or(0);
  let mut body = data.split_off(header_end + 4);
  while body.len() < length {
    read_more(stream, &mut body, deadline)?;
  }
  body.truncate(length);
  Some(Request { method, path, body: String::from_utf8(body).ok()? })
}

/// The body Samsung posts: URL-encoded `state=...&code=<JSON of the account>`.
pub fn parse_callback(body: &str, expected_state: &str) -> Result<Auth> {
  if body.len() > MAX_BODY {
    bail!("the sign-in answer is too long");
  }
  let field = |name: &str| -> Result<Option<String>> {
    let mut values = body.split('&').filter_map(|part| part.split_once('=')).filter(|(key, _)| *key == name).map(|(_, value)| value);
    match (values.next(), values.next()) {
      (_, Some(_)) => bail!("the sign-in answer repeats {name}"),
      (value, None) => value.map(|value| decode(value).context("the sign-in answer is badly encoded")).transpose(),
    }
  };
  if field("state")?.as_deref() != Some(expected_state) {
    bail!("the sign-in answer does not belong to this attempt");
  }
  let code = field("code")?.context("the sign-in answer has no code")?;
  // The parser's own message would quote the answer, token and all.
  let auth: Auth = serde_json::from_str(&code).map_err(|_| anyhow::anyhow!("the sign-in answer is not the expected JSON"))?;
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

/// Form decoding; nothing for a `%` not followed by two hex digits, or bytes that are not UTF-8.
fn decode(text: &str) -> Option<String> {
  let digit = |byte: Option<u8>| byte.and_then(|byte| char::from(byte).to_digit(16));
  let mut bytes = text.bytes();
  let mut out = Vec::with_capacity(text.len());
  while let Some(byte) = bytes.next() {
    out.push(match byte {
      b'%' => (digit(bytes.next())? * 16 + digit(bytes.next())?) as u8,
      b'+' => b' ',
      byte => byte,
    });
  }
  String::from_utf8(out).ok()
}
