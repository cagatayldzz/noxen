//! Samsung Tizen TV sdb client over TCP (port 26101): capability, shell, file push, install and launch.
//!
//! The wire format is the adb-style one the TV's `sdbd` speaks: a 24-byte little-endian header
//! (`command, arg0, arg1, length, checksum, magic`) followed by the payload.

mod device;
pub mod discover;
mod wire;

pub use device::{Capability, Device, SDB_PORT};
pub use wire::{Command, Message};

/// Whether the output of `vd_appinstall` reports a failure. The TV can exit with status 0 on a failed install, so the
/// text is what counts; the exact success text is not known, so anything that is not a known failure counts as installed.
pub fn install_failed(output: &str) -> bool {
  let lower = output.to_lowercase();
  ["install failed", "val[fail]", "not allowed", "not valid yet", "is expired", "[118,", "[116]"].iter().any(|signature| lower.contains(signature))
}

/// A readable reason for a failed install, from the codes the TV prints.
pub fn install_failure_reason(output: &str) -> String {
  let known = [
    (
      "[118, -12]",
      "the certificate is not valid yet, expired, or does not match the one of the installed app (check the TV clock, or uninstall the app first)",
    ),
    ("[118, -22]", "the package id is blocked"),
    ("[118, -4]", "the TV refused the operation: the certificate does not cover this TV's DUID, or Developer Mode is off"),
    ("[118, -19]", "the TV could not read config.xml"),
    ("[116]", "the TV has no free space"),
    ("Certificate in signature is not valid yet", "the TV's clock is before the certificate's start date"),
    ("Certificate in signature is expired", "the certificate has expired"),
  ];
  for (code, reason) in known {
    if output.contains(code) {
      return format!("{reason} ({code})");
    }
  }
  output.trim().to_string()
}
