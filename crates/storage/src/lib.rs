//! Noxen data directory and user settings (language, theme).

use serde::{Deserialize, Serialize};
use std::{
  fs, io,
  path::{Path, PathBuf},
};

/// `$NOXEN_DATA_DIR`, or `~/Library/Application Support/Noxen`.
pub fn data_dir() -> PathBuf {
  if let Some(dir) = std::env::var_os("NOXEN_DATA_DIR") {
    return PathBuf::from(dir);
  }
  PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Library/Application Support/Noxen")
}

/// The look of the window: follow the system, or always light or dark.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemePreference {
  #[default]
  System,
  Light,
  Dark,
}

/// The language of the Noxen interface.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
  #[default]
  English,
  Turkish,
}

impl Language {
  pub const ALL: [Language; 2] = [Language::English, Language::Turkish];

  /// The name of the language in that language, so people find their own.
  pub fn native_name(self) -> &'static str {
    match self {
      Language::English => "English",
      Language::Turkish => "Türkçe",
    }
  }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Settings {
  pub language: Language,
  pub theme: ThemePreference,
}

impl Settings {
  /// Missing file means defaults; an unreadable or corrupt file is an error so it is never overwritten silently.
  pub fn load(path: &Path) -> io::Result<Self> {
    match fs::read(path) {
      Ok(data) => serde_json::from_slice(&data).map_err(io::Error::other),
      Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
      Err(error) => Err(error),
    }
  }

  pub fn save(&self, path: &Path) -> io::Result<()> {
    let parent = path.parent().ok_or_else(|| io::Error::other("Missing data directory"))?;
    fs::create_dir_all(parent)?;
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, serde_json::to_vec_pretty(self).map_err(io::Error::other)?)?;
    fs::rename(temporary, path)
  }
}
