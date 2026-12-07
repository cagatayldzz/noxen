//! Settings that must reach builds started from the Mac app, which does not inherit the shell's environment.

use std::path::PathBuf;

fn token_file() -> PathBuf {
  noxen_storage::data_dir().join("tmdb_token")
}

/// The project's env files, strongest first: `.env.local` (your machine), then `.env`. Both are ignored by Git.
fn env_files() -> [PathBuf; 2] {
  let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
  [root.join(".env.local"), root.join(".env")]
}

/// The value of `key` in the text of a `.env` file: `KEY=value`, optional quotes, `#` comments, empty values ignored.
pub fn parse_env(text: &str, key: &str) -> Option<String> {
  text.lines().find_map(|line| {
    let (name, value) = line.trim().strip_prefix("export ").unwrap_or(line.trim()).split_once('=')?;
    let value = value.trim().trim_matches(|c| c == '"' || c == '\'');
    (name.trim() == key && !value.is_empty()).then(|| value.to_string())
  })
}

/// The TMDB v4 read token: `$TMDB_TOKEN`, then `TMDB_TOKEN` in `.env.local` or `.env`, then the token saved from the Mac app.
pub fn tmdb_token() -> Option<String> {
  let from_env = std::env::var("TMDB_TOKEN").ok().filter(|t| !t.trim().is_empty());
  let from_dotenv = || env_files().iter().find_map(|file| std::fs::read_to_string(file).ok().and_then(|text| parse_env(&text, "TMDB_TOKEN")));
  let from_file = || std::fs::read_to_string(token_file()).ok().map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
  from_env.or_else(from_dotenv).or_else(from_file)
}

/// Saves the token for later builds (readable by this user only).
pub fn save_tmdb_token(token: &str) -> std::io::Result<()> {
  let path = token_file();
  if let Some(dir) = path.parent() {
    std::fs::create_dir_all(dir)?;
  }
  std::fs::write(&path, token.trim())?;
  #[cfg(unix)]
  {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
  }
  Ok(())
}

/// Where the imported certificate lives: `author.p12`, `distributor.p12` and `password.txt`.
pub fn certificate_dir() -> PathBuf {
  noxen_storage::data_dir().join("certificate")
}

const CERTIFICATE_FILES: [&str; 3] = ["author.p12", "distributor.p12", "password.txt"];

/// Whether a certificate was imported and opens with its password.
pub fn has_certificate() -> bool {
  noxen_wgt::load_profile(&certificate_dir()).is_ok()
}

/// Checks the certificate files in `source` (a folder made by Apps2Samsung or Tizen Studio) and copies them to
/// the Noxen data directory. Nothing is copied when they do not open.
pub fn import_certificate(source: &std::path::Path) -> anyhow::Result<()> {
  noxen_wgt::load_profile(source)?;
  let target = certificate_dir();
  std::fs::create_dir_all(&target)?;
  for name in CERTIFICATE_FILES {
    std::fs::copy(source.join(name), target.join(name))?;
    #[cfg(unix)]
    {
      use std::os::unix::fs::PermissionsExt;
      std::fs::set_permissions(target.join(name), std::fs::Permissions::from_mode(0o600))?;
    }
  }
  Ok(())
}
