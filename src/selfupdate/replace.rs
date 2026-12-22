//! Swap the installed executable for a verified one.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::process::Command;

use super::manifest::ReleaseVersion;
use crate::error::{Error, IoContext, Result};

/// Refuse to touch executables that a package manager or root owns.
///
/// # Errors
/// Returns [`Error::Deploy`] when running as root or when another user owns `executable`.
pub fn check_owner(executable: &Path) -> Result<()> {
    let owner = |path: &Path| {
        fs::metadata(path)
            .map(|metadata| metadata.uid())
            .io_context(format!("reading {}", path.display()))
    };
    let user = owner(Path::new("/proc/self"))?;
    if user == 0 {
        return Err(Error::Deploy(
            "refusing to self-update as root; run it as your own user".to_owned(),
        ));
    }
    if owner(executable)? != user {
        return Err(Error::Deploy(format!(
            "{} belongs to another user; update it with the tool that installed it",
            executable.display()
        )));
    }
    Ok(())
}

/// Replace `executable` with `binary`, which must already be verified.
///
/// The new file is written next to the old one, started once with `--version`, and renamed
/// over it. The old executable stays in place on any failure.
///
/// # Errors
/// Returns an error when the directory is not writable or the new binary does not start.
pub fn replace(executable: &Path, binary: &[u8], version: ReleaseVersion) -> Result<()> {
    let staged = executable.with_file_name(format!(".radiostrap-update-{}", std::process::id()));
    let result = write_new(&staged, binary)
        .and_then(|()| check_starts(&staged, version))
        .and_then(|()| {
            fs::rename(&staged, executable)
                .io_context(format!("replacing {}", executable.display()))
        });
    if result.is_err() {
        let _ = fs::remove_file(&staged);
    }
    result
}

fn write_new(path: &Path, binary: &[u8]) -> Result<()> {
    let context = || format!("writing {}", path.display());
    // `create_new` never follows a symlink or reuses a file someone else prepared.
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o700)
        .open(path)
        .io_context(context())?;
    file.write_all(binary).io_context(context())?;
    file.set_permissions(fs::Permissions::from_mode(0o755))
        .io_context(context())?;
    file.sync_all().io_context(context())
}

fn check_starts(path: &Path, version: ReleaseVersion) -> Result<()> {
    let output = Command::new(path)
        .arg("--version")
        .output()
        .io_context(format!("starting {}", path.display()))?;
    let expected = format!("radiostrap {version}\n");
    if output.status.success() && output.stdout == expected.as_bytes() {
        return Ok(());
    }
    Err(Error::Deploy(format!(
        "Radiostrap {version} does not start on this system ({}): {}; keeping the current version",
        output.status,
        String::from_utf8_lossy(&output.stderr).trim()
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swaps_working_binary_and_keeps_old_one_otherwise() {
        let dir = tempfile::tempdir().unwrap();
        let executable = dir.path().join("radiostrap");
        fs::write(&executable, "old").unwrap();
        let version = ReleaseVersion::parse("9.8.7").unwrap();

        for bad in [
            "#!/bin/sh\necho radiostrap 1.0.0\n",
            "#!/bin/sh\necho radiostrap 9.8.7\nexit 1\n",
            "not a program",
        ] {
            assert!(replace(&executable, bad.as_bytes(), version).is_err());
            assert_eq!(fs::read_to_string(&executable).unwrap(), "old");
            assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        }

        let good = "#!/bin/sh\necho radiostrap 9.8.7\n";
        replace(&executable, good.as_bytes(), version).unwrap();
        assert_eq!(fs::read_to_string(&executable).unwrap(), good);
        assert_eq!(
            fs::metadata(&executable).unwrap().permissions().mode() & 0o777,
            0o755
        );
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn refuses_executables_owned_by_root() {
        assert!(check_owner(Path::new("/bin/sh")).is_err());
    }

    #[test]
    fn never_writes_through_a_planted_file() {
        let dir = tempfile::tempdir().unwrap();
        let victim = dir.path().join("victim");
        fs::write(&victim, "keep").unwrap();
        let staged = dir.path().join("staged");
        std::os::unix::fs::symlink(&victim, &staged).unwrap();
        assert!(write_new(&staged, b"evil").is_err());
        assert_eq!(fs::read_to_string(&victim).unwrap(), "keep");
    }
}
