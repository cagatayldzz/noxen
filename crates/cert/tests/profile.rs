//! The certificate requests, the sign-in answer and the PKCS#12 files, against a certificate authority made in the test.

use noxen_cert::{csr, profile, signin};
use rsa::{pkcs1v15::SigningKey, RsaPrivateKey};
use sha2::Sha256;
use std::{str::FromStr, time::Duration};
use x509_cert::{
  builder::{Builder, CertificateBuilder, Profile},
  der::{DecodePem, Encode, EncodePem},
  name::Name,
  request::CertReq,
  serial_number::SerialNumber,
  spki::SubjectPublicKeyInfoOwned,
  time::Validity,
};

const DUID: &str = "TESTDUID1234567890ABCDEFGHIJKLMNOPQRSTUV=";

/// What Samsung's server does: a certificate for the request's key, issued by a CA.
fn sign(request_pem: &[u8], ca_key: &RsaPrivateKey, ca_name: &str) -> Vec<u8> {
  let request = CertReq::from_pem(request_pem).expect("the request is PEM");
  let signer = SigningKey::<Sha256>::new(ca_key.clone());
  let spki = SubjectPublicKeyInfoOwned::try_from(request.info.public_key.to_der().unwrap().as_slice()).unwrap();
  let builder = CertificateBuilder::new(
    Profile::Leaf { issuer: Name::from_str(ca_name).unwrap(), enable_key_agreement: false, enable_key_encipherment: true },
    SerialNumber::from(7u32),
    Validity::from_now(Duration::from_secs(3600)).unwrap(),
    request.info.subject.clone(),
    spki,
    &signer,
  )
  .unwrap();
  builder.build::<rsa::pkcs1v15::Signature>().unwrap().to_pem(x509_cert::der::pem::LineEnding::LF).unwrap().into_bytes()
}

fn ca(name: &str) -> (RsaPrivateKey, Vec<u8>) {
  let key = csr::new_key().unwrap();
  let signer = SigningKey::<Sha256>::new(key.clone());
  let public = rsa::pkcs8::EncodePublicKey::to_public_key_der(&rsa::RsaPublicKey::from(&key)).unwrap();
  let spki = SubjectPublicKeyInfoOwned::try_from(public.as_bytes()).unwrap();
  let builder = CertificateBuilder::new(
    Profile::Root,
    SerialNumber::from(1u32),
    Validity::from_now(Duration::from_secs(3600)).unwrap(),
    Name::from_str(name).unwrap(),
    spki,
    &signer,
  )
  .unwrap();
  let pem = builder.build::<rsa::pkcs1v15::Signature>().unwrap().to_pem(x509_cert::der::pem::LineEnding::LF).unwrap().into_bytes();
  (key, pem)
}

#[test]
fn distributor_request_names_the_email_and_the_tv() {
  let key = csr::new_key().unwrap();
  let pem = csr::distributor(&key, &[DUID.to_string()], "me@example.com").unwrap();
  let text = String::from_utf8_lossy(&pem).to_string();
  assert!(text.starts_with("-----BEGIN CERTIFICATE REQUEST-----"));
  let request = CertReq::from_pem(&pem).unwrap();
  let der = request.to_der().unwrap();
  let contains = |needle: &str| der.windows(needle.len()).any(|window| window == needle.as_bytes());
  assert!(contains("me@example.com"));
  assert!(contains("TizenSDK"));
  assert!(contains(&format!("URN:tizen:deviceid={DUID}")));
  assert!(contains("URN:tizen:packageid="));
}

#[test]
fn p12_files_open_with_the_signing_code_and_keep_the_chain_order() {
  let (ca_key, ca_pem) = ca("CN=Test Samsung CA");
  let key = csr::new_key().unwrap();
  let signed = sign(&csr::author(&key, "Noxen").unwrap(), &ca_key, "CN=Test Samsung CA");
  let p12 = profile::build_p12(&key, &signed, &ca_pem, "secret-pass").unwrap();
  let identity = noxen_wgt::Identity::from_p12(&p12, "secret-pass").expect("the signer opens it");
  drop(identity);
  assert!(noxen_wgt::Identity::from_p12(&p12, "wrong").is_err());
}

#[test]
fn a_certificate_from_another_authority_is_refused() {
  let (ca_key, _) = ca("CN=Some Other CA");
  let (_, expected_ca) = ca("CN=Test Samsung CA");
  let key = csr::new_key().unwrap();
  let signed = sign(&csr::author(&key, "Noxen").unwrap(), &ca_key, "CN=Some Other CA");
  let error = profile::build_p12(&key, &signed, &expected_ca, "pw").unwrap_err().to_string();
  assert!(error.contains("not issued by"), "{error}");
}

#[test]
fn the_sign_in_answer_is_read_and_checked_against_its_state() {
  let json = r#"{"access_token":"tok","userId":"uid","inputEmailID":"me@example.com","state":"abc"}"#;
  let encoded: String = json.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
  let body = format!("state=abc&code={encoded}");
  let auth = signin::parse_callback(&body, "abc").unwrap();
  assert_eq!((auth.access_token.as_str(), auth.user_id.as_str(), auth.email.as_str()), ("tok", "uid", "me@example.com"));
  assert!(signin::parse_callback(&body, "other").is_err());
  assert!(signin::parse_callback("state=abc", "abc").is_err());
}

#[test]
fn the_sign_in_address_carries_the_loopback_return_and_the_state() {
  let url = signin::authorize_url("s1");
  assert!(url.contains("state=s1"));
  assert!(url.contains("redirect_uri=http%3A%2F%2Flocalhost%3A4794%2Fsignin%2Fcallback"));
}

#[test]
fn the_form_body_has_every_field_and_the_file() {
  let body = String::from_utf8(noxen_cert::request::multipart(&[("a", "1"), ("b", "2")], "csr", "x.csr", b"CSRDATA")).unwrap();
  for part in ["name=\"a\"\r\n\r\n1", "name=\"b\"\r\n\r\n2", "name=\"csr\"; filename=\"x.csr\"", "CSRDATA"] {
    assert!(body.contains(part), "{part}");
  }
  assert!(body.trim_end().ends_with("--"));
}

#[test]
fn author_request_is_pem() {
  let key = csr::new_key().unwrap();
  let pem = csr::author(&key, "Noxen").unwrap();
  assert!(String::from_utf8(pem).unwrap().contains("BEGIN CERTIFICATE REQUEST"));
}

#[cfg(unix)]
#[test]
fn the_profile_files_are_private_on_first_write_and_on_update() {
  use std::os::unix::fs::PermissionsExt;
  let dir = tempfile::tempdir().unwrap();
  let folder = dir.path().join("certificate");
  for _ in 0..2 {
    profile::write_profile(&folder, b"author", b"distributor", "dummy").unwrap();
    for name in ["author.p12", "distributor.p12", "password.txt"] {
      let mode = std::fs::metadata(folder.join(name)).unwrap().permissions().mode() & 0o777;
      assert_eq!(mode, 0o600, "{name}");
    }
    std::fs::set_permissions(folder.join("author.p12"), std::fs::Permissions::from_mode(0o644)).unwrap();
  }
}
