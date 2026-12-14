//! Secrets (the TMDB token, the certificate password) live in the macOS Keychain. Older versions kept them in
//! plaintext files; `migrate` moves those in and removes the file only after the Keychain returns the same value.

use std::{fs, io, path::Path};

/// Where secrets are kept. The app uses `Keychain`; tests use their own.
pub trait SecretStore {
  fn get(&self, name: &str) -> Result<Option<String>, String>;
  fn set(&self, name: &str, value: &str) -> Result<(), String>;
}

/// The login Keychain. Items are per data directory, so a test directory never sees the real ones.
pub struct Keychain {
  scope: String,
}

impl Keychain {
  pub fn new(data_dir: &Path) -> Self {
    Self { scope: data_dir.to_string_lossy().into_owned() }
  }

  #[cfg(target_os = "macos")]
  fn account(&self, name: &str) -> String {
    format!("{name} ({})", self.scope)
  }
}

#[cfg(target_os = "macos")]
const SERVICE: &str = "com.cagatayldzz.noxen";
/// `errSecItemNotFound`.
#[cfg(target_os = "macos")]
const NOT_FOUND: i32 = -25300;

#[cfg(target_os = "macos")]
impl SecretStore for Keychain {
  fn get(&self, name: &str) -> Result<Option<String>, String> {
    match security_framework::passwords::get_generic_password(SERVICE, &self.account(name)) {
      Ok(data) => String::from_utf8(data).map(Some).map_err(|_| format!("the Keychain item {name} is not text")),
      Err(error) if error.code() == NOT_FOUND => Ok(None),
      Err(error) => Err(format!("cannot read {name} from the Keychain: {error}")),
    }
  }

  fn set(&self, name: &str, value: &str) -> Result<(), String> {
    security_framework::passwords::set_generic_password(SERVICE, &self.account(name), value.as_bytes())
      .map_err(|error| format!("cannot save {name} in the Keychain: {error}"))
  }
}

#[cfg(not(target_os = "macos"))]
impl SecretStore for Keychain {
  fn get(&self, _name: &str) -> Result<Option<String>, String> {
    Ok(None)
  }

  fn set(&self, name: &str, _value: &str) -> Result<(), String> {
    Err(format!("cannot save {name} for {}: the Keychain exists only on macOS", self.scope))
  }
}

fn legacy(file: &Path) -> Result<Option<String>, String> {
  match fs::read_to_string(file) {
    Ok(text) => Ok(Some(text.trim().to_string()).filter(|text| !text.is_empty())),
    Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
    Err(error) => Err(format!("cannot read {}: {error}", file.display())),
  }
}

/// The secret: a plaintext file not yet migrated is the newest value, otherwise the store's.
pub fn read(store: &dyn SecretStore, name: &str, file: &Path) -> Result<Option<String>, String> {
  match legacy(file)? {
    Some(value) => Ok(Some(value)),
    None => store.get(name),
  }
}

/// Moves a plaintext secret file into the store. The file stays when anything fails. True when something moved.
pub fn migrate(store: &dyn SecretStore, name: &str, file: &Path) -> Result<bool, String> {
  let Some(value) = legacy(file)? else { return Ok(false) };
  store.set(name, &value)?;
  if store.get(name)?.as_deref() != Some(value.as_str()) {
    return Err(format!("the Keychain did not return {name} as saved; {} is kept", file.display()));
  }
  fs::remove_file(file).map_err(|error| format!("cannot remove {}: {error}", file.display()))?;
  Ok(true)
}
