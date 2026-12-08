//! The two certificate requests: the author (who made the app) and the distributor (which TVs may run it).

use anyhow::{anyhow, Result};
use rsa::{pkcs1v15::SigningKey, RsaPrivateKey};
use sha2::Sha256;
use std::str::FromStr;
use x509_cert::{
  builder::{Builder, RequestBuilder},
  der::{asn1::Ia5String, EncodePem},
  ext::pkix::{name::GeneralName, SubjectAltName},
  name::Name,
};

const RSA_BITS: usize = 2048;

/// A fresh RSA key. One key signs both requests, so the author and the distributor certificate share it.
pub fn new_key() -> Result<RsaPrivateKey> {
  Ok(RsaPrivateKey::new(&mut rsa::rand_core::OsRng, RSA_BITS)?)
}

fn pem(request: x509_cert::request::CertReq) -> Result<Vec<u8>> {
  Ok(request.to_pem(x509_cert::der::pem::LineEnding::LF)?.into_bytes())
}

/// The author request (PEM): only a name; Samsung's server decides the rest.
pub fn author(key: &RsaPrivateKey, common_name: &str) -> Result<Vec<u8>> {
  let signer = SigningKey::<Sha256>::new(key.clone());
  let subject = Name::from_str(&format!("CN={}", escape(common_name)))?;
  let builder = RequestBuilder::new(subject, &signer)?;
  pem(builder.build::<rsa::pkcs1v15::Signature>()?)
}

/// The distributor request (PEM): the Samsung account's email and one `URN:tizen:deviceid=<DUID>` per TV.
pub fn distributor(key: &RsaPrivateKey, duids: &[String], email: &str) -> Result<Vec<u8>> {
  let signer = SigningKey::<Sha256>::new(key.clone());
  let subject = Name::from_str(&format!("CN=TizenSDK,1.2.840.113549.1.9.1={}", escape(email)))?;
  let mut builder = RequestBuilder::new(subject, &signer)?;
  let uri = |text: String| -> Result<GeneralName> {
    Ok(GeneralName::UniformResourceIdentifier(Ia5String::new(&text).map_err(|error| anyhow!("{text}: {error}"))?))
  };
  let mut names = vec![uri("URN:tizen:packageid=".to_string())?];
  for duid in duids {
    names.push(uri(format!("URN:tizen:deviceid={duid}"))?);
  }
  builder.add_extension(&SubjectAltName(names))?;
  pem(builder.build::<rsa::pkcs1v15::Signature>()?)
}

/// A value inside a distinguished name string: commas, plus signs and the like are escaped.
fn escape(value: &str) -> String {
  value.chars().flat_map(|c| if ",+\"\\<>;=#".contains(c) { vec!['\\', c] } else { vec![c] }).collect()
}
