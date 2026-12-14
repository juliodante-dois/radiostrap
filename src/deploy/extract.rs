//! Safe zip extraction.

use std::fs::{self, File};
use std::io::{Read, Seek};
use std::path::{Component, Path, PathBuf};

use zip::ZipArchive;

use crate::error::{Error, IoContext, Result};

/// Normalise `\` to `/` and keep only plain components; `None` if the path escapes.
fn sanitize(name: &str) -> Option<PathBuf> {
    if name.starts_with('/') {
        return None;
    }
    // Windows-built archives may start entries with `\`; treat that as relative to the target.
    let normalized = name.replace('\\', "/");
    let normalized = normalized.trim_start_matches('/');
    let mut clean = PathBuf::new();
    for component in Path::new(normalized).components() {
        match component {
            Component::Normal(part) => clean.push(part),
            Component::CurDir => {}
            _ => return None,
        }
    }
    Some(clean)
}

/// Extract `reader` into `target`, rejecting entries that would escape it.
///
/// `label` names the archive in error messages.
///
/// # Errors
/// Returns an error for unreadable archives, I/O failures or unsafe entry names.
pub fn extract_zip<R: Read + Seek>(reader: R, target: &Path, label: &str) -> Result<()> {
    let zip_error = |source| Error::Zip {
        context: label.to_owned(),
        source,
    };
    let mut archive = ZipArchive::new(reader).map_err(zip_error)?;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(zip_error)?;
        let raw = entry.name().map_err(zip_error)?.into_owned();
        // Roblox archives contain a bare `\` entry meaning "the target directory".
        if raw.chars().all(|c| c == '/' || c == '\\') {
            continue;
        }
        let unsafe_entry = || Error::Deploy(format!("{label}: unsafe entry name {raw:?}"));
        if entry.enclosed_name().is_none() {
            return Err(unsafe_entry());
        }
        let relative = sanitize(&raw).ok_or_else(unsafe_entry)?;
        let destination = target.join(relative);
        if entry.is_dir() || raw.ends_with('\\') {
            fs::create_dir_all(&destination)
                .io_context(format!("creating {}", destination.display()))?;
            continue;
        }
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent).io_context(format!("creating {}", parent.display()))?;
        }
        let mut file =
            File::create(&destination).io_context(format!("creating {}", destination.display()))?;
        std::io::copy(&mut entry, &mut file)
            .io_context(format!("extracting {raw:?} from {label}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Write};

    use zip::write::SimpleFileOptions;

    use super::*;

    fn zip_with(entries: &[(&str, &[u8])]) -> Cursor<Vec<u8>> {
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, data) in entries {
            writer
                .start_file(*name, SimpleFileOptions::default())
                .unwrap();
            writer.write_all(data).unwrap();
        }
        Cursor::new(writer.finish().unwrap().into_inner())
    }

    #[test]
    fn extracts_nested_and_backslash_paths() {
        let dir = tempfile::tempdir().unwrap();
        let zip = zip_with(&[("a/b.txt", b"1"), ("c\\d.txt", b"2")]);
        extract_zip(zip, dir.path(), "t.zip").unwrap();
        assert_eq!(fs::read(dir.path().join("a/b.txt")).unwrap(), b"1");
        assert_eq!(fs::read(dir.path().join("c/d.txt")).unwrap(), b"2");
    }

    #[test]
    fn rejects_parent_escape() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("target");
        fs::create_dir(&target).unwrap();
        for evil in ["../evil", "..\\evil", "/abs"] {
            let err = extract_zip(zip_with(&[(evil, b"x")]), &target, "t.zip").unwrap_err();
            assert!(matches!(err, Error::Deploy(_)), "{evil}: {err}");
        }
        assert!(!dir.path().join("evil").exists());
        assert_eq!(fs::read_dir(&target).unwrap().count(), 0);
    }
}
