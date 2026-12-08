//! TV workflow: look at the TV, package and sign the app, install it and launch it, over sdb.

use crate::settings;
use anyhow::{bail, Context, Result};
use noxen_sdb::{install_failed, install_failure_reason, Device};
use std::path::Path;

/// Where sdbd of older TVs accepts packages when the TV does not report a tool path.
const FALLBACK_TOOL_PATH: &str = "/home/owner/share/tmp/sdk_tools";
const WGT_NAME: &str = "Noxen.wgt";

/// The application id from `config.xml` (`tizen:application id="..."`).
pub fn app_id(config: &str) -> Option<String> {
  let rest = &config[config.find("<tizen:application")?..];
  let tag = &rest[..rest.find('>')?];
  let value = &tag[tag.find(" id=\"")? + 5..];
  Some(value[..value.find('"')?].to_string())
}

fn read_app_id(root: &Path) -> Result<String> {
  let config = std::fs::read_to_string(root.join("dist-tv/config.xml")).context("dist-tv/config.xml is missing; run the build first")?;
  app_id(&config).context("config.xml has no tizen:application id")
}

/// Connects to the TV and describes it: platform version and the DUID the certificate must cover.
pub fn connect(ip: &str) -> Result<String> {
  let mut device = Device::connect(ip)?;
  let capability = device.capability()?;
  let duid = device.shell("0 getduid").unwrap_or_default();
  Ok(format!("connected: {}\nplatform_version: {}\nDUID: {}\n", device.banner, capability.get("platform_version").unwrap_or("unknown"), duid.trim()))
}

/// The TV's DUID: the certificate must name it.
pub fn duid(ip: &str) -> Result<String> {
  let mut device = Device::connect(ip)?;
  let duid = device.shell("0 getduid")?.trim().to_string();
  if duid.is_empty() {
    bail!("the TV returned no DUID");
  }
  Ok(duid)
}

/// Packages and signs `dist-tv/` into `dist-wgt/Noxen.wgt` with the imported certificate.
pub fn package(root: &Path) -> Result<String> {
  let profile = noxen_wgt::load_profile(&settings::certificate_dir())
    .context("no usable certificate: create one in the Guide, step 2 (or: noxen create-certificate <tv-ip>)")?;
  let output = root.join("dist-wgt").join(WGT_NAME);
  noxen_wgt::package(&root.join("dist-tv"), &output, &profile)?;
  Ok(format!("signed package: {} ({} bytes)\n", output.display(), std::fs::metadata(&output)?.len()))
}

/// Installs the packaged app on the TV at `ip`.
pub fn install(root: &Path, ip: &str) -> Result<String> {
  let wgt = root.join("dist-wgt").join(WGT_NAME);
  let data = std::fs::read(&wgt).with_context(|| format!("{} is missing; run package first", wgt.display()))?;
  let app = read_app_id(root)?;
  let mut device = Device::connect(ip)?;
  let capability = device.capability()?;
  let directory = capability.get("sdk_toolpath").filter(|path| !path.is_empty()).unwrap_or(FALLBACK_TOOL_PATH).trim_end_matches('/').to_string();
  let remote = format!("{directory}/install-package.wgt");
  device.push(&data, &remote).with_context(|| format!("cannot copy the package to {remote}"))?;
  let output = device.shell(&format!("0 vd_appinstall {app} {remote}"))?;
  if install_failed(&output) {
    bail!("the TV could not install the app: {}\n{output}", install_failure_reason(&output));
  }
  Ok(format!("pushed {remote}\n{output}"))
}

/// Launches the app on the TV.
pub fn run(root: &Path, ip: &str) -> Result<String> {
  let app = read_app_id(root)?;
  let mut device = Device::connect(ip)?;
  let output = device.shell(&format!("0 was_execute {app}"))?;
  Ok(format!("launched {app}\n{output}"))
}
