//! Package to install-directory map.
//!
//! Source: the `PackageDirectories` JSON embedded in `RobloxStudioInstaller.exe`
//! (the same data Vinegar's `rbxbin` extracts), verified against version 0.750.

/// `(package file, directory relative to the version dir)`; empty means the root.
pub const PACKAGE_DIRS: &[(&str, &str)] = &[
    ("ApplicationConfig.zip", "ApplicationConfig"),
    ("redist.zip", ""),
    ("RobloxStudio.zip", ""),
    ("Libraries.zip", ""),
    ("content-avatar.zip", "content/avatar"),
    ("content-configs.zip", "content/configs"),
    ("content-fonts.zip", "content/fonts"),
    ("content-sky.zip", "content/sky"),
    ("content-sounds.zip", "content/sounds"),
    ("content-textures2.zip", "content/textures"),
    (
        "content-studio_svg_textures.zip",
        "content/studio_svg_textures",
    ),
    ("content-models.zip", "content/models"),
    ("content-textures3.zip", "PlatformContent/pc/textures"),
    ("content-terrain.zip", "PlatformContent/pc/terrain"),
    ("content-platform-fonts.zip", "PlatformContent/pc/fonts"),
    (
        "content-platform-dictionaries.zip",
        "PlatformContent/pc/shared_compression_dictionaries",
    ),
    ("content-qt_translations.zip", "content/qt_translations"),
    ("content-api-docs.zip", "content/api_docs"),
    ("extracontent-scripts.zip", "ExtraContent/scripts"),
    ("extracontent-luapackages.zip", "ExtraContent/LuaPackages"),
    ("extracontent-translations.zip", "ExtraContent/translations"),
    ("extracontent-models.zip", "ExtraContent/models"),
    ("extracontent-textures.zip", "ExtraContent/textures"),
    ("studiocontent-models.zip", "StudioContent/models"),
    ("studiocontent-textures.zip", "StudioContent/textures"),
    ("shaders.zip", "shaders"),
    ("BuiltInPlugins.zip", "BuiltInPlugins"),
    ("BuiltInStandalonePlugins.zip", "BuiltInStandalonePlugins"),
    ("LibrariesQt5.zip", ""),
    ("Plugins.zip", "Plugins"),
    ("StudioFonts.zip", "StudioFonts"),
    ("ssl.zip", "ssl"),
    ("WebView2.zip", ""),
    ("WebView2RuntimeInstaller.zip", "WebView2RuntimeInstaller"),
];

/// Directory for `package`, if known.
#[must_use]
pub fn directory_for(package: &str) -> Option<&'static str> {
    PACKAGE_DIRS
        .iter()
        .find(|(name, _)| *name == package)
        .map(|(_, dir)| *dir)
}

/// Settings file Studio needs next to its executable (same content Vinegar writes).
pub const APP_SETTINGS: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<Settings>\r\n        <ContentFolder>content</ContentFolder>\r\n        <BaseUrl>http://www.roblox.com</BaseUrl>\r\n</Settings>\r\n";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookup() {
        assert_eq!(directory_for("content-sky.zip"), Some("content/sky"));
        assert_eq!(directory_for("RobloxStudio.zip"), Some(""));
        assert_eq!(directory_for("nope.zip"), None);
    }
}
