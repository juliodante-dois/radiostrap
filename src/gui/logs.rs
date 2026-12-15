//! Logs page: pick a session log and read its tail.

use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use adw::prelude::*;

use super::Shared;

/// Bytes shown from the end of a log.
const TAIL_BYTES: u64 = 256 * 1024;

/// Session log names, newest first (names sort chronologically).
#[must_use]
pub fn session_logs(names: Vec<String>) -> Vec<String> {
    let mut logs: Vec<String> = names
        .into_iter()
        .filter(|name| {
            name.starts_with("session-")
                && Path::new(name).extension().is_some_and(|ext| ext == "log")
        })
        .collect();
    logs.sort_unstable_by(|a, b| b.cmp(a));
    logs
}

/// Index of the newest log that is not the GUI's own.
fn default_index(logs: &[String]) -> u32 {
    let index = logs
        .iter()
        .position(|name| !name.ends_with("-gui.log"))
        .unwrap_or(0);
    u32::try_from(index).unwrap_or(0)
}

fn list(dir: &Path) -> Vec<String> {
    let names = fs::read_dir(dir).map_or_else(
        |_| Vec::new(),
        |entries| {
            entries
                .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
                .collect()
        },
    );
    session_logs(names)
}

fn tail(path: &Path) -> String {
    let read = || -> std::io::Result<Vec<u8>> {
        let mut file = File::open(path)?;
        let length = file.metadata()?.len();
        file.seek(SeekFrom::Start(length.saturating_sub(TAIL_BYTES)))?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        Ok(bytes)
    };
    match read() {
        Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
        Err(error) => format!("cannot read {}: {error}", path.display()),
    }
}

/// Build the page.
pub fn page(shared: &Rc<Shared>) -> gtk::Box {
    let dir: PathBuf = shared.ctx.dirs.logs();
    let names = gtk::StringList::new(&[]);
    let picker = gtk::DropDown::builder().model(&names).hexpand(true).build();
    let refresh = gtk::Button::builder()
        .icon_name("view-refresh-symbolic")
        .tooltip_text("Reload")
        .build();
    let bar = gtk::Box::builder()
        .spacing(6)
        .margin_top(6)
        .margin_start(6)
        .margin_end(6)
        .build();
    bar.append(&picker);
    bar.append(&refresh);
    let text = gtk::TextView::builder()
        .monospace(true)
        .editable(false)
        .cursor_visible(false)
        .wrap_mode(gtk::WrapMode::WordChar)
        .build();
    let scroller = gtk::ScrolledWindow::builder()
        .child(&text)
        .vexpand(true)
        .build();
    let page = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(6)
        .build();
    page.append(&bar);
    page.append(&scroller);
    wire(&dir, &names, &picker, &refresh, &text);
    page
}

fn wire(
    dir: &Path,
    names: &gtk::StringList,
    picker: &gtk::DropDown,
    refresh: &gtk::Button,
    text: &gtk::TextView,
) {
    let show = {
        let dir = dir.to_path_buf();
        let text = text.clone();
        move |picker: &gtk::DropDown| {
            let selected = picker
                .selected_item()
                .and_downcast::<gtk::StringObject>()
                .map(|name| dir.join(name.string().as_str()));
            let content =
                selected.map_or_else(|| "no session logs yet".to_owned(), |path| tail(&path));
            text.buffer().set_text(&content);
        }
    };
    let reload = {
        let dir = dir.to_path_buf();
        let names = names.clone();
        let picker = picker.clone();
        let show = show.clone();
        move || {
            let logs = list(&dir);
            let refs: Vec<&str> = logs.iter().map(String::as_str).collect();
            names.splice(0, names.n_items(), &refs);
            picker.set_selected(default_index(&logs));
            show(&picker);
        }
    };
    reload();
    picker.connect_selected_notify(show);
    refresh.connect_clicked(move |_| reload());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_first_and_skips_gui() {
        let logs = session_logs(vec![
            "latest.log".into(),
            "session-20260101-000000-1-run.log".into(),
            "session-20260103-000000-3-gui.log".into(),
            "session-20260102-000000-2-install.log".into(),
        ]);
        assert_eq!(
            logs,
            [
                "session-20260103-000000-3-gui.log",
                "session-20260102-000000-2-install.log",
                "session-20260101-000000-1-run.log",
            ]
        );
        assert_eq!(default_index(&logs), 1);
        assert_eq!(default_index(&[]), 0);
    }
}
