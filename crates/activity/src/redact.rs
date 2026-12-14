//! Removes secrets and device identifiers from text before it is kept: session ids, tokens, passwords, TV DUIDs,
//! account emails and one-time sign-in addresses.

use regex::Regex;
use std::sync::LazyLock;

const HIDDEN: &str = "[redacted]";

/// Each pattern keeps its first group (the label) and hides the rest of the match.
static PATTERNS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
  [
    // JSON web tokens (the TMDB read token is one).
    r"()\beyJ[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+",
    r"(?i)(\bbearer\s+)[A-Za-z0-9._~+/=-]+",
    // key=value, key: value and "key":"value".
    r#"(?i)((?:session_id|request_token|access_token|refresh_token|api_key|password|passwd|userid|user_id|tmdb_token|tmdb_session)["']?\s*[=:]\s*["']?)[^"'&\s,}]+"#,
    r"([?&]state=)[^&\s]+",
    r"(themoviedb\.org/authenticate/)[^\s?]+",
    r"(URN:tizen:deviceid=)[A-Za-z0-9+/=]+",
    r"(?i)(\bDUID\b\s*[:=]?\s*)[A-Za-z0-9+/=]{10,}",
    r"()\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}\b",
  ]
  .iter()
  .map(|pattern| Regex::new(pattern).expect("the redaction patterns are valid"))
  .collect()
});

pub fn redact(text: &str) -> String {
  PATTERNS.iter().fold(text.to_string(), |text, pattern| pattern.replace_all(&text, format!("${{1}}{HIDDEN}")).into_owned())
}
