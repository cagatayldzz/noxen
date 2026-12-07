use noxen_storage::{Language, Settings, ThemePreference};

#[test]
fn missing_file_gives_defaults() {
  let dir = tempfile::tempdir().unwrap();
  assert_eq!(Settings::load(&dir.path().join("settings.json")).unwrap(), Settings::default());
}

#[test]
fn saves_and_loads_language_and_theme() {
  let dir = tempfile::tempdir().unwrap();
  let path = dir.path().join("nested/settings.json");
  let settings = Settings { language: Language::Turkish, theme: ThemePreference::Dark };
  settings.save(&path).unwrap();
  assert_eq!(Settings::load(&path).unwrap(), settings);
}

#[test]
fn corrupt_file_is_an_error() {
  let dir = tempfile::tempdir().unwrap();
  let path = dir.path().join("settings.json");
  std::fs::write(&path, "{").unwrap();
  assert!(Settings::load(&path).is_err());
}

#[test]
fn unknown_and_missing_fields_are_tolerated() {
  let dir = tempfile::tempdir().unwrap();
  let path = dir.path().join("settings.json");
  std::fs::write(&path, r#"{"theme":"dark","future":1}"#).unwrap();
  assert_eq!(Settings::load(&path).unwrap().theme, ThemePreference::Dark);
}
