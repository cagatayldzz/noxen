//! Files and folders only this user may read: they are created that way, never widened and tightened afterwards.

use std::{
  fs, io,
  io::Write,
  path::{Path, PathBuf},
};

/// Creates `dir` (and missing parents) as 0700 and tightens it when it already exists.
pub fn create_private_dir(dir: &Path) -> io::Result<()> {
  let mut builder = fs::DirBuilder::new();
  builder.recursive(true);
  #[cfg(unix)]
  {
    use std::os::unix::fs::DirBuilderExt;
    builder.mode(0o700);
  }
  builder.create(dir)?;
  #[cfg(unix)]
  {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
  }
  Ok(())
}

/// Writes `data` to a new 0600 file next to `path`, then renames it over `path`: an existing file with wider
/// permissions is replaced, and the content is never readable by others.
pub fn write_private(path: &Path, data: &[u8]) -> io::Result<()> {
  let temporary = temporary_name(path)?;
  let mut options = fs::OpenOptions::new();
  options.write(true).create_new(true);
  #[cfg(unix)]
  {
    use std::os::unix::fs::OpenOptionsExt;
    options.mode(0o600);
  }
  let _ = fs::remove_file(&temporary);
  let written = options.open(&temporary).and_then(|mut file| file.write_all(data)).and_then(|()| fs::rename(&temporary, path));
  if written.is_err() {
    let _ = fs::remove_file(&temporary);
  }
  written
}

fn temporary_name(path: &Path) -> io::Result<PathBuf> {
  let mut name = path.file_name().ok_or_else(|| io::Error::other("the path has no file name"))?.to_os_string();
  name.push(format!(".{}.tmp", std::process::id()));
  Ok(path.with_file_name(name))
}
