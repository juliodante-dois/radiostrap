//! File-dialog policy read by radiowine's portal-enabled comdlg32.

use crate::config::FileDialog;

/// `.reg` section setting `HKCU\Software\Wine\X11 Driver\FileDialogPortal`.
/// Stock Wine ignores the key.
#[must_use]
pub fn reg_section(policy: FileDialog) -> String {
    format!(
        "[HKEY_CURRENT_USER\\Software\\Wine\\X11 Driver]\r\n\"FileDialogPortal\"=\"{}\"\r\n\r\n",
        policy.as_str()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn policy_value() {
        assert!(reg_section(FileDialog::Never).contains("\"FileDialogPortal\"=\"never\""));
        assert!(reg_section(FileDialog::default()).contains("=\"auto\""));
    }
}
