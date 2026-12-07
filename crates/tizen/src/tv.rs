//! TV workflow: connect over the network, package and sign the app, install it and launch it.

use crate::Studio;
use anyhow::{bail, Context, Result};
use std::path::Path;

/// Application id from `web/config.xml` (`tizen:application id`).
pub const APP_ID: &str = "Noxen0001.Noxen";

/// Connects `sdb` to the TV's developer-mode address and returns the device name.
pub fn connect(studio: &Studio, ip: &str) -> Result<String> {
  studio.sdb(&["connect", ip])?;
  device_name(studio, ip)
}

/// Looks up the `sdb devices` entry for `ip`.
pub fn device_name(studio: &Studio, ip: &str) -> Result<String> {
  let devices = studio.sdb(&["devices"])?;
  find_device(&devices, ip).with_context(|| format!("TV {ip} is not connected; enable Developer Mode and add this computer's IP"))
}

/// Parses `sdb devices` output (`<ip>:26101  device  <name>`) for the entry matching `ip`.
pub fn find_device(devices: &str, ip: &str) -> Option<String> {
  devices.lines().skip(1).find_map(|line| {
    let mut columns = line.split_whitespace();
    let serial = columns.next()?;
    let state = columns.next()?;
    (serial.starts_with(ip) && state == "device").then(|| columns.next().unwrap_or(serial).to_string())
  })
}

/// Packages `dist/` into `dist-wgt/Noxen.wgt`, signed with the certificate profile `profile`.
pub fn package(studio: &Studio, root: &Path, profile: &str) -> Result<String> {
  let dist = root.join("dist");
  if !dist.join("config.xml").is_file() {
    bail!("dist/ is missing; run `noxen build` first");
  }
  let out = root.join("dist-wgt");
  std::fs::create_dir_all(&out)?;
  let output = studio.tizen(&["package", "-t", "wgt", "-s", profile, "-o", &out.to_string_lossy(), "--", &dist.to_string_lossy()])?;
  Ok(output)
}

/// Installs the packaged app on the TV at `ip`.
pub fn install(studio: &Studio, root: &Path, ip: &str) -> Result<String> {
  let device = device_name(studio, ip)?;
  let wgt = root.join("dist-wgt/Noxen.wgt");
  if !wgt.is_file() {
    bail!("{} is missing; run `noxen package` first", wgt.display());
  }
  studio.tizen(&["install", "-n", "Noxen.wgt", "-s", &device, "--", &wgt.parent().unwrap().to_string_lossy()])
}

/// Launches the app on the TV.
pub fn run(studio: &Studio, ip: &str) -> Result<String> {
  let device = device_name(studio, ip)?;
  studio.tizen(&["run", "-p", APP_ID, "-s", &device])
}
