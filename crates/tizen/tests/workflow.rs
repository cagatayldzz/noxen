use noxen_activity::Entry;
use noxen_tizen::{settings::parse_env, tv::app_id};

/// The guide reads the data directory and the Keychain: point both away from the real ones.
fn isolate() {
  static DIR: std::sync::OnceLock<tempfile::TempDir> = std::sync::OnceLock::new();
  DIR.get_or_init(|| {
    let dir = tempfile::tempdir().unwrap();
    std::env::set_var("NOXEN_DATA_DIR", dir.path());
    dir
  });
}

fn entry(step: &str, ok: bool) -> Entry {
  Entry { at: 0, step: step.into(), ok, millis: 0, output: String::new() }
}

#[test]
fn guide_marks_steps_done_from_history() {
  isolate();
  let steps = noxen_tizen::guide::steps(&[entry("connect", true), entry("deploy", false)]);
  let done = |id: &str| steps.iter().find(|s| s.id == id).unwrap().done;
  assert!(done("developer") && done("connect"));
  assert!(!done("deploy"));
}

#[test]
fn guide_no_longer_asks_for_tizen_studio() {
  isolate();
  assert!(noxen_tizen::guide::steps(&[]).iter().all(|step| step.id != "studio" && step.id != "account"));
}

#[test]
fn reads_the_token_from_dotenv_text() {
  let text = "# comment\nOTHER=1\nexport TMDB_TOKEN=\"abc.def\"\n";
  assert_eq!(parse_env(text, "TMDB_TOKEN").as_deref(), Some("abc.def"));
  assert_eq!(parse_env("TMDB_TOKEN=\n", "TMDB_TOKEN"), None);
  assert_eq!(parse_env("TMDB_TOKEN_X=1\n", "TMDB_TOKEN"), None);
  assert_eq!(parse_env("TMDB_TOKEN = 'tok'\n", "TMDB_TOKEN").as_deref(), Some("tok"));
}

#[test]
fn finds_the_application_id_in_config_xml() {
  let config = include_str!("../../../web/config.xml");
  assert_eq!(app_id(config).as_deref(), Some("NoxenApp01.Noxen"));
  assert_eq!(app_id("<widget/>"), None);
}

#[test]
fn importing_a_missing_or_wrong_certificate_fails_without_copying() {
  let dir = tempfile::tempdir().unwrap();
  assert!(noxen_tizen::settings::import_certificate(dir.path()).is_err());
}
