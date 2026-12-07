//! Settings that must reach builds started from the Mac app, which does not inherit the shell's environment.

use std::path::PathBuf;

fn token_file() -> PathBuf {
  noxen_storage::data_dir().join("tmdb_token")
}

/// The TMDB v4 read token: `$TMDB_TOKEN`, or the token saved from the Mac app.
pub fn tmdb_token() -> Option<String> {
  let from_env = std::env::var("TMDB_TOKEN").ok().filter(|t| !t.trim().is_empty());
  from_env.or_else(|| std::fs::read_to_string(token_file()).ok().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()))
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

/// Whether the Tizen certificate profile `name` exists (Tizen Studio keeps them in `profiles.xml`).
pub fn has_certificate_profile(name: &str) -> bool {
  let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
  let path = home.join("tizen-studio-data/profile/profiles.xml");
  std::fs::read_to_string(path).is_ok_and(|xml| xml.contains(&format!("name=\"{name}\"")))
}
