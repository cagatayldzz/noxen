use noxen_storage::{
  private::{create_private_dir, write_private},
  secrets::{migrate, read, Keychain, SecretStore},
};
use std::{cell::RefCell, collections::HashMap, fs};

#[derive(Default)]
struct Memory {
  items: RefCell<HashMap<String, String>>,
  refuses: bool,
  forgets: bool,
}

impl SecretStore for Memory {
  fn get(&self, name: &str) -> Result<Option<String>, String> {
    Ok(self.items.borrow().get(name).cloned())
  }

  fn set(&self, name: &str, value: &str) -> Result<(), String> {
    if self.refuses {
      return Err("locked".into());
    }
    if !self.forgets {
      self.items.borrow_mut().insert(name.into(), value.into());
    }
    Ok(())
  }
}

#[test]
fn a_plaintext_secret_moves_into_the_store() {
  let dir = tempfile::tempdir().unwrap();
  let file = dir.path().join("tmdb_token");
  let store = Memory::default();
  fs::write(&file, "dummy-token\n").unwrap();
  assert_eq!(read(&store, "token", &file).unwrap().as_deref(), Some("dummy-token"));
  assert!(migrate(&store, "token", &file).unwrap());
  assert!(!file.exists());
  assert_eq!(read(&store, "token", &file).unwrap().as_deref(), Some("dummy-token"));
  assert!(!migrate(&store, "token", &file).unwrap());
}

#[test]
fn a_failed_migration_keeps_the_file() {
  let dir = tempfile::tempdir().unwrap();
  let file = dir.path().join("password.txt");
  for store in [Memory { refuses: true, ..Default::default() }, Memory { forgets: true, ..Default::default() }] {
    fs::write(&file, "dummy").unwrap();
    assert!(migrate(&store, "password", &file).is_err());
    assert_eq!(fs::read_to_string(&file).unwrap(), "dummy");
  }
}

/// Touches the real login Keychain (a throwaway item): `cargo test -p noxen-storage -- --ignored`.
#[test]
#[ignore = "writes to the macOS Keychain"]
fn the_keychain_returns_what_was_saved() {
  let store = Keychain::new(std::path::Path::new("/noxen-keychain-test"));
  store.set("dummy", "first").unwrap();
  store.set("dummy", "second").unwrap();
  assert_eq!(store.get("dummy").unwrap().as_deref(), Some("second"));
  assert_eq!(store.get("never-saved").unwrap(), None);
}

#[cfg(unix)]
#[test]
fn private_files_are_0600_and_replace_wider_ones() {
  use std::os::unix::fs::PermissionsExt;
  let dir = tempfile::tempdir().unwrap();
  let mode = |path: &std::path::Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
  let folder = dir.path().join("data");
  create_private_dir(&folder).unwrap();
  assert_eq!(mode(&folder), 0o700);
  let file = folder.join("secret");
  write_private(&file, b"one").unwrap();
  assert_eq!(mode(&file), 0o600);
  fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
  write_private(&file, b"two").unwrap();
  assert_eq!((mode(&file), fs::read(&file).unwrap().as_slice()), (0o600, &b"two"[..]));
  assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
}
