//! Puts the answers together: `author.p12` and `distributor.p12` (leaf, then Samsung's intermediate CA) and
//! the random password that opens both, in `password.txt`.

use crate::{csr, request, signin::Auth};
use anyhow::{bail, Context, Result};
use noxen_storage::private::{create_private_dir, write_private};
use p12_keystore::{Certificate, KeyStore, KeyStoreEntry, PrivateKey as StoredKey, PrivateKeyChain};
use rsa::{pkcs8::EncodePrivateKey, PrivateKey};
use std::path::Path;
use x509_cert::{
  der::{Decode, DecodePem, Encode},
  Certificate as X509,
};

const AUTHOR_CA: &[u8] = include_bytes!("../ca/vd_tizen_dev_author_ca.cer");
const DISTRIBUTOR_CA: &[u8] = include_bytes!("../ca/vd_tizen_dev_public2.crt");
const COMMON_NAME: &str = "Noxen";
const PASSWORD_LENGTH: usize = 16;

/// Makes the certificate for the TV with this DUID and writes the three files into `dir`.
/// Needs the Samsung sign-in (`signin::sign_in`) first.
pub fn create_profile(auth: &Auth, duid: &str, dir: &Path, say: &dyn Fn(&str)) -> Result<()> {
  if auth.email.trim().is_empty() {
    bail!("the Samsung account has no email address; add and verify one on account.samsung.com and sign in again");
  }
  say("Creating the keys…");
  let key = csr::new_key()?;
  let password = random_password()?;
  say("Asking Samsung for the author certificate…");
  let author = request::sign_author(auth, &csr::author(&key, COMMON_NAME)?)?;
  say("Asking Samsung for the distributor certificate (it names your TV)…");
  let distributor = request::sign_distributor(auth, &csr::distributor(&key, &[duid.to_string()], &auth.email)?)?;
  let author_p12 = build_p12(&key, &author, AUTHOR_CA, &password).context("author certificate")?;
  let distributor_p12 = build_p12(&key, &distributor, DISTRIBUTOR_CA, &password).context("distributor certificate")?;
  write_profile(dir, &author_p12, &distributor_p12, &password)
}

/// Writes the three files, readable by this user only from the moment they exist.
pub fn write_profile(dir: &Path, author: &[u8], distributor: &[u8], password: &str) -> Result<()> {
  if !dir.is_dir() {
    create_private_dir(dir)?;
  }
  write_private(&dir.join("author.p12"), author)?;
  write_private(&dir.join("distributor.p12"), distributor)?;
  write_private(&dir.join("password.txt"), password.as_bytes())?;
  Ok(())
}

/// A certificate as DER, from the PEM or DER Samsung answers with.
pub fn certificate_der(data: &[u8]) -> Result<Vec<u8>> {
  let certificate = if data.windows(10).any(|window| window == b"-----BEGIN") { X509::from_pem(data) } else { X509::from_der(data) }
    .context("Samsung's answer is not a certificate")?;
  Ok(certificate.to_der()?)
}

/// A PKCS#12 with the key and the chain [signed certificate, intermediate CA]. The signed certificate must be issued by that CA.
pub fn build_p12(key: &PrivateKey, signed: &[u8], intermediate: &[u8], password: &str) -> Result<Vec<u8>> {
  let leaf = certificate_der(signed)?;
  let ca = certificate_der(intermediate)?;
  let (leaf_x509, ca_x509) = (X509::from_der(&leaf)?, X509::from_der(&ca)?);
  if leaf_x509.tbs_certificate().issuer() != ca_x509.tbs_certificate().subject() {
    bail!("the certificate was not issued by the expected Samsung CA ({})", ca_x509.tbs_certificate().subject());
  }
  let chain = vec![Certificate::from_der(&leaf)?, Certificate::from_der(&ca)?];
  let mut store = KeyStore::new();
  let stored = StoredKey::from_der(key.to_pkcs8_der()?.as_bytes())?;
  store.add_entry("usercertificate", KeyStoreEntry::PrivateKeyChain(PrivateKeyChain::new(&[1u8; 20][..], stored, chain)));
  Ok(store.writer(password).write()?)
}

fn random_password() -> Result<String> {
  use std::io::Read;
  const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789";
  let mut bytes = [0u8; PASSWORD_LENGTH];
  std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
  Ok(bytes.iter().map(|byte| ALPHABET[*byte as usize % ALPHABET.len()] as char).collect())
}
