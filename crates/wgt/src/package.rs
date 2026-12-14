//! Packs a build folder into a signed `.wgt` (a ZIP with the two signature files added).

use crate::{
  credentials::{is_credential_file, refuse_credentials},
  identity::Profile,
  signature::{sign, Role},
  AUTHOR_SIGNATURE, DISTRIBUTOR_SIGNATURE,
};
use anyhow::{bail, Context, Result};
use std::{
  io::Write,
  path::{Path, PathBuf},
};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipWriter};

fn collect(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) -> Result<()> {
  for entry in std::fs::read_dir(dir).with_context(|| format!("cannot read {}", dir.display()))? {
    let entry = entry?;
    let path = entry.path();
    // A link could bring a file from anywhere on the Mac into the package.
    if entry.file_type()?.is_symlink() {
      bail!("{} is a symbolic link; the package takes plain files only", path.display());
    }
    if path.is_dir() {
      collect(root, &path, out)?;
    } else {
      let name = path.strip_prefix(root)?.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
      // Before hidden files are skipped: a `.env` in the build folder is a mistake to report, not to ignore.
      if is_credential_file(&path) {
        bail!("{} holds credentials and must not be packaged; remove it", path.display());
      }
      if !name.starts_with('.') && name != AUTHOR_SIGNATURE && name != DISTRIBUTOR_SIGNATURE {
        out.push((name, path));
      }
    }
  }
  Ok(())
}

/// Signs every file of `dist` as author, then signs those files and the author signature as distributor, and writes
/// the ZIP to `output`.
pub fn package(dist: &Path, output: &Path, profile: &Profile) -> Result<()> {
  if !dist.join("config.xml").is_file() {
    bail!("{} has no config.xml; run the build first", dist.display());
  }
  let mut listed = Vec::new();
  collect(dist, dist, &mut listed)?;
  listed.sort();
  let mut files = Vec::new();
  for (name, path) in listed {
    let data = std::fs::read(&path).with_context(|| format!("cannot read {}", path.display()))?;
    refuse_credentials(&path, &data)?;
    files.push((name, data));
  }
  let author = sign(Role::Author, &files, &profile.author).into_bytes();
  let mut signed_by_distributor = files.clone();
  signed_by_distributor.push((AUTHOR_SIGNATURE.to_string(), author.clone()));
  let distributor = sign(Role::Distributor, &signed_by_distributor, &profile.distributor).into_bytes();
  files.push((AUTHOR_SIGNATURE.to_string(), author));
  files.push((DISTRIBUTOR_SIGNATURE.to_string(), distributor));

  if let Some(parent) = output.parent() {
    std::fs::create_dir_all(parent)?;
  }
  let mut zip = ZipWriter::new(std::fs::File::create(output).with_context(|| format!("cannot write {}", output.display()))?);
  let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
  for (name, data) in files {
    zip.start_file(name, options)?;
    zip.write_all(&data)?;
  }
  zip.finish()?;
  Ok(())
}
