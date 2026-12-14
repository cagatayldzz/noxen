use noxen_storage::secrets::SecretStore;
use noxen_tizen::{account, build, settings};
use std::{cell::RefCell, collections::HashMap, fs, path::Path};

#[derive(Default)]
struct Memory {
  items: RefCell<HashMap<String, String>>,
  refuses: bool,
}

impl SecretStore for Memory {
  fn get(&self, name: &str) -> Result<Option<String>, String> {
    Ok(self.items.borrow().get(name).cloned())
  }

  fn set(&self, name: &str, value: &str) -> Result<(), String> {
    if self.refuses {
      return Err("locked".into());
    }
    self.items.borrow_mut().insert(name.into(), value.into());
    Ok(())
  }
}

fn fixtures() -> &'static Path {
  Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../wgt/tests/fixtures"))
}

#[cfg(unix)]
fn mode(path: &Path) -> u32 {
  use std::os::unix::fs::PermissionsExt;
  fs::metadata(path).unwrap().permissions().mode() & 0o777
}

#[cfg(unix)]
#[test]
fn an_import_and_its_update_keep_private_files_and_no_plaintext_password() {
  use std::os::unix::fs::PermissionsExt;
  let dir = tempfile::tempdir().unwrap();
  let target = dir.path().join("certificate");
  let store = Memory::default();
  for _ in 0..2 {
    settings::import_certificate_to(fixtures(), &target, &store).unwrap();
    assert_eq!(mode(&target), 0o700);
    assert_eq!(mode(&target.join("author.p12")), 0o600);
    assert_eq!(mode(&target.join("distributor.p12")), 0o600);
    assert!(!target.join("password.txt").exists());
    settings::load_certificate_from(&target, &store).unwrap();
    fs::set_permissions(target.join("author.p12"), fs::Permissions::from_mode(0o644)).unwrap();
  }
}

#[test]
fn an_import_the_keychain_refuses_copies_nothing() {
  let dir = tempfile::tempdir().unwrap();
  let target = dir.path().join("certificate");
  assert!(settings::import_certificate_to(fixtures(), &target, &Memory { refuses: true, ..Default::default() }).is_err());
  assert!(!target.exists());
}

fn old_install(data: &Path) {
  fs::create_dir_all(data.join("certificate")).unwrap();
  for name in ["author.p12", "distributor.p12", "password.txt"] {
    fs::copy(fixtures().join(name), data.join("certificate").join(name)).unwrap();
  }
  fs::write(data.join("tmdb_token"), "dummy-token").unwrap();
}

#[test]
fn plaintext_secrets_of_older_versions_move_to_the_keychain() {
  let dir = tempfile::tempdir().unwrap();
  old_install(dir.path());
  let store = Memory::default();
  assert!(settings::migrate_secrets_in(dir.path(), &store).is_empty());
  assert!(!dir.path().join("tmdb_token").exists());
  assert!(!dir.path().join("certificate/password.txt").exists());
  assert_eq!(store.get("tmdb-token").unwrap().as_deref(), Some("dummy-token"));
  settings::load_certificate_from(&dir.path().join("certificate"), &store).unwrap();
  #[cfg(unix)]
  assert_eq!(mode(&dir.path().join("certificate/author.p12")), 0o600);
}

#[test]
fn a_locked_keychain_leaves_the_old_files_usable() {
  let dir = tempfile::tempdir().unwrap();
  old_install(dir.path());
  let store = Memory { refuses: true, ..Default::default() };
  assert_eq!(settings::migrate_secrets_in(dir.path(), &store).len(), 2);
  assert!(dir.path().join("tmdb_token").exists());
  settings::load_certificate_from(&dir.path().join("certificate"), &store).unwrap();
}

#[test]
fn builds_with_personal_credentials_are_refused_and_removed() {
  let clean: [(&str, &str); 1] = [("app.js", "const token = 'dummy-ci-token';")];
  let leaking: [(&str, &str); 3] = [("app.wasm", "....dummy-session-id...."), ("author.p12", "x"), ("key.txt", "-----BEGIN RSA PRIVATE KEY-----")];
  let secrets = vec!["dummy-session-id".to_string()];
  for (files, ok) in [(&clean[..], true), (&leaking[..1], false), (&leaking[1..2], false), (&leaking[2..], false)] {
    let dir = tempfile::tempdir().unwrap();
    let dist = dir.path().join("dist");
    fs::create_dir_all(&dist).unwrap();
    for (name, text) in files {
      fs::write(dist.join(name), text).unwrap();
    }
    assert_eq!(build::check_artifacts(&dist, &secrets).is_ok(), ok, "{files:?}");
    assert_eq!(dist.exists(), ok);
  }
}

#[test]
fn neither_the_build_nor_the_tv_app_takes_a_session_from_the_mac() {
  assert!(include_str!("../src/build.rs").contains("env_remove(\"TMDB_SESSION\")"));
  assert!(!include_str!("../../tv/src/store.rs").contains("env!(\"TMDB_SESSION"));
}

#[test]
fn disconnecting_removes_the_saved_session_even_when_tmdb_cannot_be_told() {
  let dir = tempfile::tempdir().unwrap();
  let file = dir.path().join("tmdb_session.json");
  let session = r#"{"session_id":"dummy-session-id","account_id":1,"name":"","username":"u","avatar_path":null}"#;
  fs::write(&file, session).unwrap();
  let report = account::disconnect_file(&file, |id| {
    assert_eq!(id, "dummy-session-id");
    Ok(())
  })
  .unwrap();
  assert!(report.contains("ended") && !file.exists());
  fs::write(&file, session).unwrap();
  let report = account::disconnect_file(&file, |_| Err("offline".into())).unwrap();
  assert!(report.contains("settings/sessions") && !file.exists());
  assert!(account::disconnect_file(&file, |_| unreachable!()).unwrap().contains("no TMDB session"));
}
