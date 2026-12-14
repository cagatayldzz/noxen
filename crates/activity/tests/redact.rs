use noxen_activity::{load, record, redact, scrub};

const SECRETS: [&str; 8] = [
  "eyJhbGciOiJIUzI1NiJ9.eyJhdWQiOiJkdW1teSJ9.c2lnbmF0dXJl",
  "s3ss10nvalue",
  "rq-token-value",
  "hunter2hunter2",
  "DUMMYDUID1234567890ABCDEFGH=",
  "owner@example.com",
  "0123456789abcdef",
  "sam-access-token",
];

fn report() -> String {
  let [jwt, session, request, password, duid, email, state, access] = SECRETS;
  format!(
    "token {jwt}\n{{\"session_id\":\"{session}\"}}\nhttps://www.themoviedb.org/authenticate/{request}\n\
     password={password}\nTV DUID: {duid}\nURN:tizen:deviceid={duid}\ncertificate created for DUID {duid} and kept\n\
     {email}\nhttps://account.samsung.com/x?state={state}&a=1\naccess_token: {access}\nplatform_version: 8.0\n"
  )
}

#[test]
fn representative_secrets_are_removed_and_the_rest_stays() {
  let clean = redact(&report());
  for secret in SECRETS {
    assert!(!clean.contains(secret), "{secret} survived:\n{clean}");
  }
  assert!(clean.contains("platform_version: 8.0"));
  assert!(clean.contains("TV DUID: [redacted]"));
  let ordinary = "Compiling noxen-tv v0.1.0\nsigned package: Noxen.wgt (1024 bytes)\nthe TV's DUID; is it on?";
  assert_eq!(redact(ordinary), ordinary);
}

#[test]
fn the_history_never_holds_a_secret_but_the_caller_sees_the_output() {
  let dir = tempfile::tempdir().unwrap();
  let ok = record(dir.path(), "connect", || Ok::<_, String>(report()));
  assert!(ok.output.contains(SECRETS[4]));
  record(dir.path(), "install", || Err::<String, _>(report()));
  let stored = std::fs::read_to_string(dir.path().join("activity.jsonl")).unwrap();
  for secret in SECRETS {
    assert!(!stored.contains(secret), "{secret}");
  }
  assert!(!load(dir.path(), 10)[0].output.contains(SECRETS[4]));
}

#[test]
fn an_older_history_is_scrubbed_and_made_private() {
  let dir = tempfile::tempdir().unwrap();
  let file = dir.path().join("activity.jsonl");
  std::fs::write(&file, "{\"at\":1,\"step\":\"connect\",\"ok\":true,\"millis\":1,\"output\":\"DUID: DUMMYDUID1234567890\"}\n").unwrap();
  scrub(dir.path()).unwrap();
  assert!(!std::fs::read_to_string(&file).unwrap().contains("DUMMYDUID"));
  #[cfg(unix)]
  {
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
  }
  scrub(&dir.path().join("missing")).unwrap();
}
