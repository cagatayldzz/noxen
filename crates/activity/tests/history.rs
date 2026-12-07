use noxen_activity::{load, record};

#[test]
fn records_success_and_failure_newest_first() {
  let dir = tempfile::tempdir().unwrap();
  record(dir.path(), "build", || Ok::<_, String>("done".into()));
  let failed = record(dir.path(), "install", || Err::<String, _>("no tv"));
  assert!(!failed.ok);
  let entries = load(dir.path(), 10);
  assert_eq!(entries.len(), 2);
  assert_eq!(entries[0].step, "install");
  assert_eq!(entries[0].output, "no tv");
  assert_eq!(entries[1].output, "done");
}

#[test]
fn limit_and_missing_history() {
  let dir = tempfile::tempdir().unwrap();
  assert!(load(dir.path(), 5).is_empty());
  for _ in 0..3 {
    record(dir.path(), "run", || Ok::<_, String>(String::new()));
  }
  assert_eq!(load(dir.path(), 2).len(), 2);
}

#[test]
fn skips_corrupt_lines() {
  let dir = tempfile::tempdir().unwrap();
  std::fs::write(dir.path().join("activity.jsonl"), "garbage\n").unwrap();
  record(dir.path(), "doctor", || Ok::<_, String>(String::new()));
  assert_eq!(load(dir.path(), 10).len(), 1);
}
