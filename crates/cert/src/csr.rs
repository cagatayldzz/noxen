//! The two certificate requests: the author (who made the app) and the distributor (which TVs may run it).

use anyhow::{anyhow, Result};
use getrandom::SysRng;
use rsa::{pkcs1v15::SigningKey, rand_core::UnwrapErr, PrivateKey};
use sha2::Sha256;
use std::str::FromStr;
use x509_cert::{
  builder::{Builder, RequestBuilder},
  der::{
    asn1::{Ia5String, Utf8StringRef},
    Encode, EncodePem,
  },
  ext::pkix::{name::GeneralName, SubjectAltName},
  name::Name,
};

const RSA_BITS: usize = 2048;

/// A fresh RSA key. One key signs both requests, so the author and the distributor certificate share it.
pub fn new_key() -> Result<PrivateKey> {
  Ok(PrivateKey::new(&mut UnwrapErr(SysRng), RSA_BITS)?)
}

fn pem(request: x509_cert::request::CertReq) -> Result<Vec<u8>> {
  Ok(request.to_pem(x509_cert::der::pem::LineEnding::LF)?.into_bytes())
}

/// The author request (PEM): only a name; Samsung's server decides the rest.
pub fn author(key: &PrivateKey, common_name: &str) -> Result<Vec<u8>> {
  let signer = SigningKey::<Sha256>::new(key.clone());
  let subject = Name::from_str(&format!("CN={}", escape(common_name)))?;
  let builder = RequestBuilder::new(subject)?;
  pem(builder.build::<_, rsa::pkcs1v15::Signature>(&signer)?)
}

/// The distributor request (PEM): the Samsung account's email and one `URN:tizen:deviceid=<DUID>` per TV.
pub fn distributor(key: &PrivateKey, duids: &[String], email: &str) -> Result<Vec<u8>> {
  let signer = SigningKey::<Sha256>::new(key.clone());
  // The email stays a UTF8String, as Samsung has been receiving it; written as text it would become an IA5String.
  // `#<hex of the DER value>` states the encoding exactly.
  let email: String = Utf8StringRef::new(email)?.to_der()?.iter().map(|byte| format!("{byte:02x}")).collect();
  let subject = Name::from_str(&format!("CN=TizenSDK,1.2.840.113549.1.9.1=#{email}"))?;
  let mut builder = RequestBuilder::new(subject)?;
  let uri = |text: String| -> Result<GeneralName> {
    Ok(GeneralName::UniformResourceIdentifier(Ia5String::new(&text).map_err(|error| anyhow!("{text}: {error}"))?))
  };
  let mut names = vec![uri("URN:tizen:packageid=".to_string())?];
  for duid in duids {
    names.push(uri(format!("URN:tizen:deviceid={duid}"))?);
  }
  builder.add_extension(&SubjectAltName(names))?;
  pem(builder.build::<_, rsa::pkcs1v15::Signature>(&signer)?)
}

/// A value inside a distinguished name string: commas, plus signs and the like are escaped.
fn escape(value: &str) -> String {
  value.chars().flat_map(|c| if ",+\"\\<>;=#".contains(c) { vec!['\\', c] } else { vec![c] }).collect()
}
