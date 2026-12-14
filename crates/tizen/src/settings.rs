//! Settings that must reach builds started from the Mac app, which does not inherit the shell's environment.
//! Secrets are kept in the Keychain (`noxen_storage::secrets`); plaintext files of older versions are moved there.

use anyhow::{anyhow, Result};
use noxen_storage::{
  private::{create_private_dir, write_private},
  secrets::{self, Keychain, SecretStore},
};
use std::path::{Path, PathBuf};

const TOKEN: &str = "tmdb-token";
const CERTIFICATE_PASSWORD: &str = "certificate-password";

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
  from_env.or_else(from_dotenv).or_else(|| saved(&keychain(), TOKEN, &token_file()))
}

/// Saves the token for later builds, in the Keychain.
pub fn save_tmdb_token(token: &str) -> Result<()> {
  keychain().set(TOKEN, token.trim()).map_err(|error| anyhow!(error))?;
  remove_if_present(&token_file())
}

fn keychain() -> Keychain {
  Keychain::new(&noxen_storage::data_dir())
}

fn saved(store: &dyn SecretStore, name: &str, file: &Path) -> Option<String> {
  secrets::read(store, name, file).unwrap_or_else(|error| {
    eprintln!("{error}");
    None
  })
}

fn remove_if_present(path: &Path) -> Result<()> {
  match std::fs::remove_file(path) {
    Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
    _ => Ok(()),
  }
}

/// Where the imported certificate lives: `author.p12` and `distributor.p12`; their password is in the Keychain.
pub fn certificate_dir() -> PathBuf {
  noxen_storage::data_dir().join("certificate")
}

const CERTIFICATE_FILES: [&str; 2] = ["author.p12", "distributor.p12"];
const PASSWORD_FILE: &str = "password.txt";

/// The password of the imported certificate, for the check that no build contains it.
pub fn certificate_password() -> Option<String> {
  saved(&keychain(), CERTIFICATE_PASSWORD, &certificate_dir().join(PASSWORD_FILE))
}

/// Opens the imported certificate.
pub fn load_certificate() -> Result<noxen_wgt::Profile> {
  load_certificate_from(&certificate_dir(), &keychain())
}

pub fn load_certificate_from(dir: &Path, store: &dyn SecretStore) -> Result<noxen_wgt::Profile> {
  let password = secrets::read(store, CERTIFICATE_PASSWORD, &dir.join(PASSWORD_FILE))
    .map_err(|error| anyhow!(error))?
    .ok_or_else(|| anyhow!("no certificate password is saved"))?;
  noxen_wgt::load_profile_with_password(dir, &password)
}

/// Whether a certificate was imported and opens with its password.
pub fn has_certificate() -> bool {
  load_certificate().is_ok()
}

/// Checks the certificate files in `source` (a folder made by Apps2Samsung or Tizen Studio) and keeps a copy: the
/// two PKCS#12 files in the Noxen data directory, their password in the Keychain. Nothing is copied when they do
/// not open.
pub fn import_certificate(source: &Path) -> Result<()> {
  import_certificate_to(source, &certificate_dir(), &keychain())
}

pub fn import_certificate_to(source: &Path, target: &Path, store: &dyn SecretStore) -> Result<()> {
  noxen_wgt::load_profile(source)?;
  let password = std::fs::read_to_string(source.join(PASSWORD_FILE))?;
  let files = CERTIFICATE_FILES.map(|name| (name, std::fs::read(source.join(name))));
  // The password first: when the Keychain refuses it, the certificate in use stays as it was.
  store.set(CERTIFICATE_PASSWORD, password.trim()).map_err(|error| anyhow!(error))?;
  create_private_dir(target)?;
  for (name, data) in files {
    write_private(&target.join(name), &data?)?;
  }
  remove_if_present(&target.join(PASSWORD_FILE))
}

/// Moves what older versions left in plaintext: the secrets into the Keychain, the history through redaction, and
/// the files that stay are made readable by this user only. Safe to run at every start.
pub fn migrate_secrets() {
  let data_dir = noxen_storage::data_dir();
  if data_dir.is_dir() {
    for error in migrate_secrets_in(&data_dir, &keychain()) {
      eprintln!("{error}");
    }
  }
}

/// What could not be migrated; those files are kept as they were.
pub fn migrate_secrets_in(data_dir: &Path, store: &dyn SecretStore) -> Vec<String> {
  let mut errors = Vec::new();
  if let Err(error) = create_private_dir(data_dir) {
    errors.push(format!("cannot protect {}: {error}", data_dir.display()));
  }
  let certificate = data_dir.join("certificate");
  for (name, file) in [(TOKEN, data_dir.join("tmdb_token")), (CERTIFICATE_PASSWORD, certificate.join(PASSWORD_FILE))] {
    if let Err(error) = secrets::migrate(store, name, &file) {
      errors.push(error);
    }
  }
  if certificate.is_dir() {
    let protect = create_private_dir(&certificate).and_then(|()| {
      for name in CERTIFICATE_FILES {
        let file = certificate.join(name);
        if file.is_file() {
          write_private(&file, &std::fs::read(&file)?)?;
        }
      }
      Ok(())
    });
    if let Err(error) = protect {
      errors.push(format!("cannot protect the certificate: {error}"));
    }
  }
  if let Err(error) = noxen_activity::scrub(data_dir) {
    errors.push(format!("cannot clean the history: {error}"));
  }
  errors
}
