use base64::{engine::general_purpose::STANDARD, Engine as _};
use noxen_wgt::{load_profile, package};
use rsa::{
  pkcs1v15::{Signature, VerifyingKey},
  sha2::{Digest, Sha256},
  signature::Verifier,
};
use std::{fs, io::Read, path::Path};

fn fixtures() -> &'static Path {
  Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures"))
}

fn between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
  let from = text.find(start).unwrap() + start.len();
  &text[from..from + text[from..].find(end).unwrap()]
}

fn read_zip(path: &Path) -> Vec<(String, Vec<u8>)> {
  let mut archive = zip::ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
  (0..archive.len())
    .map(|index| {
      let mut file = archive.by_index(index).unwrap();
      let mut data = Vec::new();
      file.read_to_end(&mut data).unwrap();
      (file.name().unwrap().into_owned(), data)
    })
    .collect()
}

fn build(dir: &Path) -> Vec<(String, Vec<u8>)> {
  let dist = dir.join("dist");
  fs::create_dir_all(dist.join("pkg")).unwrap();
  fs::write(dist.join("config.xml"), "<widget/>").unwrap();
  fs::write(dist.join("index.html"), "<html></html>").unwrap();
  fs::write(dist.join("pkg/app bg.wasm"), [0u8, 1, 2, 3]).unwrap();
  let profile = load_profile(fixtures()).unwrap();
  let output = dir.join("out/App.wgt");
  package(&dist, &output, &profile).unwrap();
  read_zip(&output)
}

#[test]
fn package_holds_every_file_and_both_signatures() {
  let dir = tempfile::tempdir().unwrap();
  let entries = build(dir.path());
  let mut names: Vec<_> = entries.iter().map(|(name, _)| name.as_str()).collect();
  names.sort_unstable();
  assert_eq!(names, ["author-signature.xml", "config.xml", "index.html", "pkg/app bg.wasm", "signature1.xml"]);
}

/// Checks one signature document: every reference digest matches the packed bytes and the RSA signature matches the
/// canonical `SignedInfo`.
fn verify(document: &str, entries: &[(String, Vec<u8>)]) {
  let signed_info = between(document, "<SignedInfo>", "</SignedInfo>");
  let canonical = format!("<SignedInfo xmlns=\"http://www.w3.org/2000/09/xmldsig#\">{signed_info}</SignedInfo>");
  let value = STANDARD.decode(between(document, "<SignatureValue>", "</SignatureValue>").replace('\n', "")).unwrap();
  let key = load_profile(fixtures()).unwrap().author.public_key();
  VerifyingKey::<Sha256>::new(key).verify(canonical.as_bytes(), &Signature::try_from(value.as_slice()).unwrap()).unwrap();
  let mut checked = 0;
  for reference in signed_info.split("<Reference URI=\"").skip(1) {
    let name = reference.split('"').next().unwrap();
    if name == "#prop" {
      continue;
    }
    let decoded = name.replace("%20", " ").replace("%2F", "/");
    let (_, data) = entries.iter().find(|(entry, _)| *entry == decoded).unwrap_or_else(|| panic!("{decoded} is not in the package"));
    assert_eq!(between(reference, "<DigestValue>", "</DigestValue>"), STANDARD.encode(Sha256::digest(data)), "digest of {decoded}");
    checked += 1;
  }
  assert!(checked >= 3);
}

#[test]
fn author_signature_verifies_against_the_packed_files() {
  let dir = tempfile::tempdir().unwrap();
  let entries = build(dir.path());
  let (_, author) = entries.iter().find(|(name, _)| name == "author-signature.xml").unwrap();
  verify(std::str::from_utf8(author).unwrap(), &entries);
}

#[test]
fn distributor_signature_covers_the_author_signature() {
  let dir = tempfile::tempdir().unwrap();
  let entries = build(dir.path());
  let (_, distributor) = entries.iter().find(|(name, _)| name == "signature1.xml").unwrap();
  let document = std::str::from_utf8(distributor).unwrap();
  assert!(document.contains("URI=\"author-signature.xml\""));
  assert!(document.contains("role-distributor"));
  verify(document, &entries);
}

#[test]
fn missing_config_is_an_error() {
  let dir = tempfile::tempdir().unwrap();
  fs::create_dir_all(dir.path().join("dist")).unwrap();
  let profile = load_profile(fixtures()).unwrap();
  assert!(package(&dir.path().join("dist"), &dir.path().join("a.wgt"), &profile).is_err());
}

#[test]
fn wrong_password_is_an_error() {
  let dir = tempfile::tempdir().unwrap();
  for name in ["author.p12", "distributor.p12"] {
    fs::copy(fixtures().join(name), dir.path().join(name)).unwrap();
  }
  fs::write(dir.path().join("password.txt"), "nope").unwrap();
  assert!(load_profile(dir.path()).is_err());
}

#[test]
fn credential_material_is_never_packaged() {
  let profile = load_profile(fixtures()).unwrap();
  let cases: [(&str, &[u8]); 7] = [
    ("author.p12", b"x"),
    ("password.txt", b"x"),
    (".env", b"TMDB_TOKEN=x"),
    ("pkg/.env.local", b"x"),
    ("tmdb_session.json", b"{}"),
    ("pkg/tmdb_token", b"x"),
    ("notes.txt", b"-----BEGIN PRIVATE KEY-----"),
  ];
  for (name, data) in cases {
    let dir = tempfile::tempdir().unwrap();
    let dist = dir.path().join("dist");
    fs::create_dir_all(dist.join("pkg")).unwrap();
    fs::write(dist.join("config.xml"), "<widget/>").unwrap();
    fs::write(dist.join(name), data).unwrap();
    let output = dir.path().join("App.wgt");
    assert!(package(&dist, &output, &profile).is_err(), "{name} was packaged");
    assert!(!output.exists());
  }
}

#[cfg(unix)]
#[test]
fn links_are_refused() {
  let dir = tempfile::tempdir().unwrap();
  let dist = dir.path().join("dist");
  fs::create_dir_all(&dist).unwrap();
  fs::write(dist.join("config.xml"), "<widget/>").unwrap();
  std::os::unix::fs::symlink(fixtures().join("author.p12"), dist.join("data.bin")).unwrap();
  assert!(package(&dist, &dir.path().join("App.wgt"), &load_profile(fixtures()).unwrap()).is_err());
}

#[test]
fn the_fixtures_are_the_documented_throwaway_certificate() {
  let pem = fs::read_to_string(fixtures().join("c.pem")).unwrap();
  assert!(!pem.contains("PRIVATE KEY"));
  assert_eq!(fs::read_to_string(fixtures().join("password.txt")).unwrap().trim(), "testpass");
  let der = STANDARD.decode(pem.lines().filter(|line| !line.starts_with("-----")).collect::<String>()).unwrap();
  assert!(der.windows(10).any(|window| window == b"noxen-test"), "the test certificate must be self-signed as noxen-test");
  let ignore = include_str!("../../../.gitignore");
  for rule in ["*.p12", "*.pwd", "password.txt", "tmdb_session.json", "tmdb_token", "!/crates/wgt/tests/fixtures/*.p12"] {
    assert!(ignore.lines().any(|line| line == rule), ".gitignore lost {rule}");
  }
}
