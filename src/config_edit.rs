//! Edit `config.toml` in place, keeping the user's comments and layout.

use std::path::Path;

use toml_edit::DocumentMut;

use crate::config::Config;
use crate::error::{Error, Result};

/// One `[table] key = "value"` change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// Table name (`studio`, `runner`).
    pub table: &'static str,
    /// Key inside the table.
    pub key: &'static str,
    /// New string value.
    pub value: String,
}

/// Set `[table] key = "value"`, creating the table when missing.
///
/// # Errors
/// Returns [`Error::Config`] (against `path`) when `table` exists but is not a table.
pub fn set_string(
    doc: &mut DocumentMut,
    table: &str,
    key: &str,
    value: &str,
    path: &Path,
) -> Result<()> {
    let item = doc.entry(table).or_insert_with(toml_edit::table);
    let Some(target) = item.as_table_like_mut() else {
        return Err(Error::Config {
            path: path.to_path_buf(),
            message: format!("`{table}` is not a table"),
        });
    };
    target.insert(key, toml_edit::value(value));
    Ok(())
}

/// Apply `changes` to the config file text and return the new text, validated as a [`Config`].
///
/// # Errors
/// Returns [`Error::Config`] when the text is not TOML or the result is not a valid config.
pub fn apply(text: &str, changes: &[Change], path: &Path) -> Result<String> {
    let mut doc: DocumentMut = text
        .parse()
        .map_err(|e: toml_edit::TomlError| Error::Config {
            path: path.to_path_buf(),
            message: e.to_string(),
        })?;
    for change in changes {
        set_string(&mut doc, change.table, change.key, &change.value, path)?;
    }
    let out = doc.to_string();
    Config::parse(&out, path)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(table: &'static str, key: &'static str, value: &str) -> Change {
        Change {
            table,
            key,
            value: value.to_owned(),
        }
    }

    #[test]
    fn keeps_comments_and_inserts_into_existing_table() {
        let text = "# top comment\n[studio]\n# renderer = \"vulkan\"\ntheme = \"dark\" # mine\n";
        let path = Path::new("config.toml");
        let out = apply(
            text,
            &[
                change("studio", "renderer", "opengl"),
                change("studio", "virtual_desktop", ""),
                change("runner", "kind", "wine"),
            ],
            path,
        )
        .unwrap();
        assert!(out.starts_with("# top comment\n[studio]\n# renderer = \"vulkan\"\n"));
        assert!(out.contains("theme = \"dark\" # mine"));
        assert!(out.contains("renderer = \"opengl\""));
        assert!(out.contains("virtual_desktop = \"\""));
        assert!(out.contains("[runner]\nkind = \"wine\""));
        assert_eq!(out.matches("[studio]").count(), 1);
    }

    #[test]
    fn template_round_trips() {
        let out = apply(
            crate::config::TEMPLATE,
            &[change("studio", "file_dialog", "never")],
            Path::new("config.toml"),
        )
        .unwrap();
        let config = Config::parse(&out, Path::new("config.toml")).unwrap();
        assert_eq!(config.studio.file_dialog, crate::config::FileDialog::Never);
    }

    #[test]
    fn rejects_invalid_values() {
        let result = apply("", &[change("studio", "renderer", "bogus")], Path::new("c"));
        assert!(matches!(result, Err(Error::Config { .. })));
    }
}
