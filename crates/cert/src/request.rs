//! Samsung's certificate server: the author request, then the distributor request (answered twice: once with
//! the device profile, once with the signed certificate).

use crate::signin::Auth;
use anyhow::{bail, Context, Result};
use std::io::Read;

const AUTHOR: &str = "https://svdca.samsungqbe.com/apis/v3/authors";
const DISTRIBUTOR_V1: &str = "https://svdca.samsungqbe.com/apis/v1/distributors";
const DISTRIBUTOR_V3: &str = "https://svdca.samsungqbe.com/apis/v3/distributors";
const BOUNDARY: &str = "----noxen-certificate-form";

/// A `multipart/form-data` body: text fields, then the request file.
pub fn multipart(fields: &[(&str, &str)], file_field: &str, file_name: &str, file: &[u8]) -> Vec<u8> {
  let mut body = Vec::new();
  for (name, value) in fields {
    body.extend_from_slice(format!("--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n").as_bytes());
  }
  body.extend_from_slice(
    format!("--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{file_field}\"; filename=\"{file_name}\"\r\nContent-Type: application/octet-stream\r\n\r\n").as_bytes(),
  );
  body.extend_from_slice(file);
  body.extend_from_slice(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());
  body
}

fn post(url: &str, body: &[u8]) -> Result<Vec<u8>> {
  let agent: ureq::Agent =
    ureq::Agent::config_builder().http_status_as_error(false).timeout_global(Some(std::time::Duration::from_secs(60))).build().into();
  let mut response = agent
    .post(url)
    .header("Content-Type", &format!("multipart/form-data; boundary={BOUNDARY}"))
    .send(body)
    .with_context(|| format!("cannot reach Samsung's certificate server ({url})"))?;
  let status = response.status().as_u16();
  let mut data = Vec::new();
  response.body_mut().as_reader().read_to_end(&mut data)?;
  if !(200..300).contains(&status) {
    bail!("Samsung's certificate server answered {status}: {}", String::from_utf8_lossy(&data).chars().take(300).collect::<String>());
  }
  Ok(data)
}

/// The author certificate for `csr`, signed by Samsung (PEM or DER).
pub fn sign_author(auth: &Auth, csr: &[u8]) -> Result<Vec<u8>> {
  let fields = [("access_token", auth.access_token.as_str()), ("user_id", auth.user_id.as_str()), ("platform", "VD")];
  post(AUTHOR, &multipart(&fields, "csr", "author.csr", csr))
}

/// The distributor certificate for `csr` (public privilege level, an individual developer), signed by Samsung.
pub fn sign_distributor(auth: &Auth, csr: &[u8]) -> Result<Vec<u8>> {
  let fields = [
    ("access_token", auth.access_token.as_str()),
    ("user_id", auth.user_id.as_str()),
    ("privilege_level", "public"),
    ("developer_type", "Individual"),
    ("platform", "VD"),
  ];
  let body = multipart(&fields, "csr", "distributor.csr", csr);
  // Samsung's own tools call the v1 endpoint first (it returns the device profile) and then v3 for the certificate.
  post(DISTRIBUTOR_V1, &body)?;
  post(DISTRIBUTOR_V3, &body)
}
