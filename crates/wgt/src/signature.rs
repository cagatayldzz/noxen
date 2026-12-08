//! The two W3C widget signatures (`author-signature.xml`, `signature1.xml`): XML-DSig with RSA-SHA256.
//!
//! The XML is written already in canonical form (Canonical XML 1.1: no whitespace between elements, attributes in
//! order, empty elements as start/end pairs), so canonicalization is a matter of adding the inherited namespace to the
//! element that is signed.

use crate::identity::Identity;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use rsa::{
  pkcs1v15::SigningKey,
  sha2::{Digest, Sha256},
  signature::{SignatureEncoding, Signer},
};

pub const AUTHOR_SIGNATURE: &str = "author-signature.xml";
pub const DISTRIBUTOR_SIGNATURE: &str = "signature1.xml";

const DSIG: &str = "http://www.w3.org/2000/09/xmldsig#";
const C14N: &str = "http://www.w3.org/2006/12/xml-c14n11";
const RSA_SHA256: &str = "http://www.w3.org/2001/04/xmldsig-more#rsa-sha256";
const SHA256: &str = "http://www.w3.org/2001/04/xmlenc#sha256";
const PROPS: &str = "http://www.w3.org/2009/xmldsig-properties";
const PROFILE: &str = "http://www.w3.org/ns/widgets-digsig#profile";

/// Name of the distributor signature file (`signature<N>.xml`; Tizen uses 1).
pub fn distributor_signature_name() -> &'static str {
  DISTRIBUTOR_SIGNATURE
}

pub(crate) enum Role {
  Author,
  Distributor,
}

impl Role {
  fn id(&self) -> &'static str {
    match self {
      Role::Author => "AuthorSignature",
      Role::Distributor => "DistributorSignature",
    }
  }

  fn uri(&self) -> &'static str {
    match self {
      Role::Author => "http://www.w3.org/ns/widgets-digsig#role-author",
      Role::Distributor => "http://www.w3.org/ns/widgets-digsig#role-distributor",
    }
  }
}

/// Percent-encodes a file name for a `Reference URI` (slashes stay).
/// Base64 the way Tizen Studio writes it: a line break first, lines of 76 characters, a line break last. The TV's reader
/// refuses a certificate on one line ("Invalid format of certificate in signature").
fn wrapped(data: &[u8]) -> String {
  let encoded = STANDARD.encode(data);
  let lines: Vec<&str> = encoded.as_bytes().chunks(76).map(|chunk| std::str::from_utf8(chunk).unwrap_or_default()).collect();
  format!("\n{}\n", lines.join("\n"))
}

fn uri(path: &str) -> String {
  path.bytes().fold(String::new(), |mut out, byte| {
    if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
      out.push(byte as char);
    } else {
      out.push_str(&format!("%{byte:02X}"));
    }
    out
  })
}

fn digest_b64(data: &[u8]) -> String {
  STANDARD.encode(Sha256::digest(data))
}

/// The `Object` that carries the signature properties, in canonical form for the document it sits in.
fn properties(role: &Role, apex_namespace: bool) -> String {
  let target = role.id();
  let namespace = if apex_namespace { format!(" xmlns=\"{DSIG}\"") } else { String::new() };
  format!(
    "<Object{namespace} Id=\"prop\"><SignatureProperties xmlns:dsp=\"{PROPS}\">\
     <SignatureProperty Id=\"profile\" Target=\"#{target}\"><dsp:Profile URI=\"{PROFILE}\"></dsp:Profile></SignatureProperty>\
     <SignatureProperty Id=\"role\" Target=\"#{target}\"><dsp:Role URI=\"{}\"></dsp:Role></SignatureProperty>\
     <SignatureProperty Id=\"identifier\" Target=\"#{target}\"><dsp:Identifier></dsp:Identifier></SignatureProperty>\
     </SignatureProperties></Object>",
    role.uri()
  )
}

/// `SignedInfo` for the given file digests, canonical for the document it sits in.
fn signed_info(role: &Role, files: &[(String, Vec<u8>)], apex_namespace: bool) -> String {
  let namespace = if apex_namespace { format!(" xmlns=\"{DSIG}\"") } else { String::new() };
  let mut out = format!(
    "<SignedInfo{namespace}><CanonicalizationMethod Algorithm=\"{C14N}\"></CanonicalizationMethod>\
     <SignatureMethod Algorithm=\"{RSA_SHA256}\"></SignatureMethod>"
  );
  for (name, data) in files {
    out += &format!(
      "<Reference URI=\"{}\"><DigestMethod Algorithm=\"{SHA256}\"></DigestMethod><DigestValue>{}</DigestValue></Reference>",
      uri(name),
      digest_b64(data)
    );
  }
  out += &format!(
    "<Reference URI=\"#prop\"><Transforms><Transform Algorithm=\"{C14N}\"></Transform></Transforms>\
     <DigestMethod Algorithm=\"{SHA256}\"></DigestMethod><DigestValue>{}</DigestValue></Reference></SignedInfo>",
    digest_b64(properties(role, true).as_bytes())
  );
  out
}

/// Builds the signature document over `files` (path inside the package and contents) with `identity`.
pub(crate) fn sign(role: Role, files: &[(String, Vec<u8>)], identity: &Identity) -> String {
  let to_sign = signed_info(&role, files, true);
  let value = SigningKey::<Sha256>::new(identity.key.clone()).sign(to_sign.as_bytes());
  let certificates: String = identity.chain.iter().map(|der| format!("<X509Certificate>{}</X509Certificate>", wrapped(der))).collect();
  format!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?><Signature xmlns=\"{DSIG}\" Id=\"{}\">{}<SignatureValue>{}</SignatureValue>\
     <KeyInfo><X509Data>{certificates}</X509Data></KeyInfo>{}</Signature>",
    role.id(),
    signed_info(&role, files, false),
    wrapped(&value.to_bytes()),
    properties(&role, false)
  )
}
