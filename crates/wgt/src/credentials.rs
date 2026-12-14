//! Keeps credential material out of anything that is packaged or shared.

use anyhow::{bail, Result};
use std::path::Path;

const NAMES: [&str; 4] = ["password.txt", "tmdb_token", "tmdb_session.json", ".env"];
const EXTENSIONS: [&str; 5] = ["p12", "pfx", "pem", "key", "pwd"];

/// Whether a file of this name holds credentials.
pub fn is_credential_file(path: &Path) -> bool {
  let name = path.file_name().map(|name| name.to_string_lossy().to_lowercase()).unwrap_or_default();
  let extension = path.extension().map(|extension| extension.to_string_lossy().to_lowercase()).unwrap_or_default();
  NAMES.contains(&name.as_str()) || name.starts_with(".env.") || EXTENSIONS.contains(&extension.as_str())
}

/// Refuses a credential file, by name or by holding a private key.
pub fn refuse_credentials(path: &Path, data: &[u8]) -> Result<()> {
  if is_credential_file(path) {
    bail!("{} holds credentials and must not be packaged; remove it", path.display());
  }
  if data.windows(16).any(|window| window == b"PRIVATE KEY-----") {
    bail!("{} holds a private key and must not be packaged; remove it", path.display());
  }
  Ok(())
}
