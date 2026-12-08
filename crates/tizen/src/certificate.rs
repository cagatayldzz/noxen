//! Makes the Samsung certificate for the TV: reads the TV's DUID, signs in to Samsung in the browser, asks Samsung
//! for the certificate and keeps it in the Noxen data directory (`settings::import_certificate`).

use crate::{settings, tv};
use anyhow::{Context, Result};
use std::time::Duration;

const SIGN_IN_TIMEOUT: Duration = Duration::from_secs(5 * 60);

/// Creates and imports the certificate for the TV at `ip` (Developer Mode must list this Mac's IP).
pub fn create(ip: &str) -> Result<String> {
  let log = std::cell::RefCell::new(String::new());
  let say = |line: &str| {
    eprintln!("{line}");
    let mut log = log.borrow_mut();
    log.push_str(line);
    log.push('\n');
  };
  let duid = tv::duid(ip).context("cannot read the TV's DUID; is Developer Mode on and the TV on the same network?")?;
  say(&format!("TV DUID: {duid}"));
  let auth = noxen_cert::sign_in(SIGN_IN_TIMEOUT, &say)?;
  let folder = private_dir()?;
  let created = noxen_cert::create_profile(&auth, &duid, &folder, &say);
  let imported = created.and_then(|_| settings::import_certificate(&folder));
  let _ = std::fs::remove_dir_all(&folder);
  imported?;
  say(&format!("certificate created for DUID {duid} and kept in {}", settings::certificate_dir().display()));
  Ok(log.into_inner())
}

/// A fresh private folder for the files before they are checked and copied.
fn private_dir() -> Result<std::path::PathBuf> {
  let folder = std::env::temp_dir().join(format!("noxen-certificate-{}", std::process::id()));
  let _ = std::fs::remove_dir_all(&folder);
  std::fs::create_dir_all(&folder)?;
  #[cfg(unix)]
  {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o700))?;
  }
  Ok(folder)
}
