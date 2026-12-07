use noxen_tizen::tv::find_device;

const OUTPUT: &str = "List of devices attached\n192.168.1.20:26101\tdevice\t55\"OLED\n192.168.1.30:26101\toffline\tOther\n";

#[test]
fn finds_a_connected_tv() {
  assert_eq!(find_device(OUTPUT, "192.168.1.20").as_deref(), Some("55\"OLED"));
}

#[test]
fn ignores_offline_and_unknown_devices() {
  assert_eq!(find_device(OUTPUT, "192.168.1.30"), None);
  assert_eq!(find_device(OUTPUT, "10.0.0.1"), None);
}

#[test]
fn studio_must_exist() {
  let dir = tempfile::tempdir().unwrap();
  assert!(noxen_tizen::Studio::at(dir.path().to_path_buf()).is_err());
}

#[test]
fn guide_marks_steps_done_from_history() {
  use noxen_activity::Entry;
  let entry = |step: &str, ok| Entry { at: 0, step: step.into(), ok, millis: 0, output: String::new() };
  let history = [entry("connect", true), entry("deploy", false)];
  let steps = noxen_tizen::guide::steps(&history, "no-such-profile");
  let done = |id: &str| steps.iter().find(|s| s.id == id).unwrap().done;
  assert!(done("developer") && done("connect"));
  assert!(!done("deploy"));
  assert!(!done("certificate"));
}

#[test]
fn reads_the_token_from_dotenv_text() {
  use noxen_tizen::settings::parse_env;
  let text = "# comment\nOTHER=1\nexport TMDB_TOKEN=\"abc.def\"\n";
  assert_eq!(parse_env(text, "TMDB_TOKEN").as_deref(), Some("abc.def"));
  assert_eq!(parse_env("TMDB_TOKEN=\n", "TMDB_TOKEN"), None);
  assert_eq!(parse_env("TMDB_TOKEN_X=1\n", "TMDB_TOKEN"), None);
  assert_eq!(parse_env("TMDB_TOKEN = 'tok'\n", "TMDB_TOKEN").as_deref(), Some("tok"));
}
