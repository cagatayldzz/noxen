//! Signing identities: the author and distributor PKCS#12 files of a Samsung certificate profile.

use anyhow::{bail, Context, Result};
use p12_keystore::{KeyStore, Pkcs12ImportPolicy};
use rsa::pkcs8::DecodePrivateKey;
use std::path::Path;

/// A private key and its certificate chain (leaf first, DER).
pub struct Identity {
  pub(crate) key: rsa::PrivateKey,
  pub(crate) chain: Vec<Vec<u8>>,
}

impl Identity {
  /// The public key, to check signatures.
  pub fn public_key(&self) -> rsa::PublicKey {
    self.key.to_public_key()
  }

  pub fn from_p12(data: &[u8], password: &str) -> Result<Self> {
    let store = KeyStore::from_pkcs12(data, password, Pkcs12ImportPolicy::Strict)
      .map_err(|error| anyhow::anyhow!("cannot open the PKCS#12 file (wrong password?): {error}"))?;
    let Some((_, entry)) = store.private_key_chain() else { bail!("the PKCS#12 file has no private key") };
    let key = rsa::PrivateKey::from_pkcs8_der(entry.key().as_der()).context("the private key is not an RSA PKCS#8 key")?;
    let chain: Vec<Vec<u8>> = entry.certs().iter().map(|certificate| certificate.as_der().to_vec()).collect();
    if chain.is_empty() {
      bail!("the PKCS#12 file has no certificate");
    }
    Ok(Self { key, chain })
  }
}

/// The two identities of a profile: `author.p12` and `distributor.p12` with one password.
pub struct Profile {
  pub author: Identity,
  pub distributor: Identity,
}

/// Loads a profile folder as Apps2Samsung and Tizen Studio write it, with the password in its `password.txt`.
pub fn load_profile(dir: &Path) -> Result<Profile> {
  let password = String::from_utf8(read(dir, "password.txt")?).context("password.txt is not text")?;
  load_profile_with_password(dir, password.trim())
}

/// Loads `author.p12` and `distributor.p12` with a password kept elsewhere (the Keychain).
pub fn load_profile_with_password(dir: &Path, password: &str) -> Result<Profile> {
  Ok(Profile {
    author: Identity::from_p12(&read(dir, "author.p12")?, password)?,
    distributor: Identity::from_p12(&read(dir, "distributor.p12")?, password)?,
  })
}

fn read(dir: &Path, name: &str) -> Result<Vec<u8>> {
  std::fs::read(dir.join(name)).with_context(|| format!("cannot read {}", dir.join(name).display()))
}
