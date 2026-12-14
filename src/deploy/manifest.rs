//! Parser for `<version>-rbxPkgManifest.txt`.

use crate::error::{Error, Result};

/// One downloadable package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    /// File name, e.g. `RobloxStudio.zip`.
    pub name: String,
    /// Lowercase hex MD5 of the packed file.
    pub md5: String,
    /// Packed size in bytes.
    pub packed_size: u64,
    /// Unpacked size in bytes.
    pub unpacked_size: u64,
}

/// Parsed manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    /// Packages in file order.
    pub packages: Vec<Package>,
}

impl Manifest {
    /// Parse manifest text: a `v0` line, then 4-line groups (name, md5, packed, unpacked).
    ///
    /// # Errors
    /// Returns [`Error::Deploy`] naming the offending line number when malformed.
    pub fn parse(text: &str) -> Result<Self> {
        let mut lines = text
            .lines()
            .enumerate()
            .map(|(index, line)| (index + 1, line.trim()));
        match lines.next() {
            Some((_, "v0")) => {}
            _ => {
                return Err(Error::Deploy(
                    "manifest line 1: expected `v0` header".to_owned(),
                ));
            }
        }
        let mut packages = Vec::new();
        while let Some((start, name)) = lines.next() {
            if name.is_empty() {
                continue;
            }
            let mut field = |what: &str| {
                lines.next().ok_or_else(|| {
                    Error::Deploy(format!(
                        "manifest line {start}: package `{name}` is truncated, missing {what}"
                    ))
                })
            };
            let (_, md5) = field("md5")?;
            let (packed_line, packed) = field("packed size")?;
            let (unpacked_line, unpacked) = field("unpacked size")?;
            packages.push(Package {
                name: validate_name(name, start)?,
                md5: md5.to_ascii_lowercase(),
                packed_size: parse_size(packed, packed_line)?,
                unpacked_size: parse_size(unpacked, unpacked_line)?,
            });
        }
        Ok(Self { packages })
    }
}

fn validate_name(name: &str, line: usize) -> Result<String> {
    if name.contains(['/', '\\']) || name.starts_with('.') {
        return Err(Error::Deploy(format!(
            "manifest line {line}: unsafe package name `{name}`"
        )));
    }
    Ok(name.to_owned())
}

fn parse_size(text: &str, line: usize) -> Result<u64> {
    text.parse()
        .map_err(|_| Error::Deploy(format!("manifest line {line}: invalid size `{text}`")))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "v0\nA.zip\naaaa\n10\n20\nB.zip\nbbbb\n30\n40\n";

    #[test]
    fn parses_groups() {
        let manifest = Manifest::parse(SAMPLE).unwrap();
        assert_eq!(manifest.packages.len(), 2);
        assert_eq!(manifest.packages[1].name, "B.zip");
        assert_eq!(manifest.packages[1].unpacked_size, 40);
    }

    #[test]
    fn truncated_group_names_line() {
        let err = Manifest::parse("v0\nA.zip\naaaa\n10\n20\nB.zip\nbbbb\n").unwrap_err();
        assert!(
            matches!(&err, Error::Deploy(m) if m.contains("line 6")),
            "{err}"
        );
    }

    #[test]
    fn bad_header_and_size() {
        assert!(Manifest::parse("v1\n").is_err());
        let err = Manifest::parse("v0\nA.zip\naaaa\nx\n2\n").unwrap_err();
        assert!(
            matches!(&err, Error::Deploy(m) if m.contains("line 4")),
            "{err}"
        );
    }
}
