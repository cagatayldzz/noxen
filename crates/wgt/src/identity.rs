//! Signing identities: the author and distributor PKCS#12 files of a Samsung certificate profile.

use anyhow::{bail, Context, Result};
use rsa::{pkcs8::DecodePrivateKey, RsaPrivateKey};
use std::path::Path;

/// A private key and its certificate chain (leaf first, DER).
pub struct Identity {
  pub(crate) key: RsaPrivateKey,
  pub(crate) chain: Vec<Vec<u8>>,
}

impl Identity {
  /// The public key, to check signatures.
  pub fn public_key(&self) -> rsa::RsaPublicKey {
    self.key.to_public_key()
  }

  pub fn from_p12(data: &[u8], password: &str) -> Result<Self> {
    let store = p12_keystore::KeyStore::from_pkcs12(data, password)
      .map_err(|error| anyhow::anyhow!("cannot open the PKCS#12 file (wrong password?): {error}"))?;
    let Some((_, entry)) = store.private_key_chain() else { bail!("the PKCS#12 file has no private key") };
    let key = RsaPrivateKey::from_pkcs8_der(entry.key()).context("the private key is not an RSA PKCS#8 key")?;
    let chain: Vec<Vec<u8>> = entry.chain().iter().map(|certificate| certificate.as_der().to_vec()).collect();
    if chain.is_empty() {
      bail!("the PKCS#12 file has no certificate");
    }
    Ok(Self { key, chain })
  }
}

/// The two identities of a profile: `author.p12` and `distributor.p12` with the password in `password.txt`.
pub struct Profile {
  pub author: Identity,
  pub distributor: Identity,
}

/// Loads a profile folder as Apps2Samsung and Tizen Studio write it.
pub fn load_profile(dir: &Path) -> Result<Profile> {
  let read = |name: &str| std::fs::read(dir.join(name)).with_context(|| format!("cannot read {}", dir.join(name).display()));
  let password = String::from_utf8(read("password.txt")?).context("password.txt is not text")?;
  let password = password.trim();
  Ok(Profile { author: Identity::from_p12(&read("author.p12")?, password)?, distributor: Identity::from_p12(&read("distributor.p12")?, password)? })
}
