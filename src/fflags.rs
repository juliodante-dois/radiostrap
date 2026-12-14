//! Roblox `FFlags`: merge user flags with renderer flags and write `ClientAppSettings.json`.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{Error, IoContext, Result};
use crate::render::Renderer;

/// One `FFlag` value as it appears in `ClientAppSettings.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FlagValue {
    /// `true` / `false`.
    Bool(bool),
    /// Integer flag.
    Int(i64),
    /// String flag.
    Text(String),
}

impl fmt::Display for FlagValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Bool(value) => write!(f, "{value}"),
            Self::Int(value) => write!(f, "{value}"),
            Self::Text(value) => write!(f, "{value:?}"),
        }
    }
}

/// Merged flags plus the names of user flags the renderer choice replaced.
#[derive(Debug, PartialEq, Eq)]
pub struct Effective {
    /// Flags written to the file.
    pub flags: BTreeMap<String, FlagValue>,
    /// User flags whose value was overridden by the renderer.
    pub overridden: Vec<String>,
}

/// User flags first, renderer flags on top (the `renderer` setting is authoritative).
#[must_use]
pub fn merge(renderer: Renderer, user: &BTreeMap<String, FlagValue>) -> Effective {
    let mut flags = user.clone();
    let mut overridden = Vec::new();
    for (name, value) in renderer.fflags() {
        let value = FlagValue::Bool(value);
        if user.get(&name).is_some_and(|existing| *existing != value) {
            overridden.push(name.clone());
        }
        flags.insert(name, value);
    }
    Effective { flags, overridden }
}

/// Write `<version_dir>/ClientSettings/ClientAppSettings.json`.
///
/// # Errors
/// Returns an error when the directory or file cannot be written.
pub fn apply(version_dir: &Path, flags: &BTreeMap<String, FlagValue>) -> Result<()> {
    let dir = version_dir.join("ClientSettings");
    fs::create_dir_all(&dir).io_context(format!("creating {}", dir.display()))?;
    let path = dir.join("ClientAppSettings.json");
    let json = serde_json::to_string_pretty(flags)
        .map_err(|e| Error::Deploy(format!("serialising FFlags for {}: {e}", path.display())))?;
    fs::write(&path, json).io_context(format!("writing {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renderer_wins_and_conflicts_are_reported() {
        let user = BTreeMap::from([
            (
                "FFlagDebugGraphicsPreferOpenGL".to_owned(),
                FlagValue::Bool(true),
            ),
            (
                "DFIntTaskSchedulerTargetFps".to_owned(),
                FlagValue::Int(144),
            ),
        ]);
        let effective = merge(Renderer::Vulkan, &user);
        assert_eq!(effective.overridden, ["FFlagDebugGraphicsPreferOpenGL"]);
        assert_eq!(
            effective.flags.get("FFlagDebugGraphicsPreferOpenGL"),
            Some(&FlagValue::Bool(false))
        );
        assert_eq!(
            effective.flags.get("DFIntTaskSchedulerTargetFps"),
            Some(&FlagValue::Int(144))
        );
    }

    #[test]
    fn writes_typed_json() {
        let dir = tempfile::tempdir().unwrap();
        let flags = BTreeMap::from([
            ("A".to_owned(), FlagValue::Bool(true)),
            ("B".to_owned(), FlagValue::Int(3)),
            ("C".to_owned(), FlagValue::Text("x".to_owned())),
        ]);
        apply(dir.path(), &flags).unwrap();
        let text =
            fs::read_to_string(dir.path().join("ClientSettings/ClientAppSettings.json")).unwrap();
        let json: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(json, serde_json::json!({"A": true, "B": 3, "C": "x"}));
    }
}
