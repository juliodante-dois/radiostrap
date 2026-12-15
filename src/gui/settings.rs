//! Settings page: the common `config.toml` choices, saved in place keeping comments.

use std::cell::RefCell;
use std::fs;
use std::path::Path;
use std::rc::Rc;

use adw::prelude::*;

use super::Shared;
use crate::config::Config;
use crate::config_edit::{self, Change};
use crate::error::{IoContext, Result};

/// A setting shown as a drop-down.
struct Choice {
    table: &'static str,
    key: &'static str,
    title: &'static str,
    options: &'static [&'static str],
}

const CHOICES: [Choice; 5] = [
    Choice {
        table: "runner",
        key: "kind",
        title: "Runner",
        options: &["auto", "wine", "umu"],
    },
    Choice {
        table: "studio",
        key: "renderer",
        title: "Renderer",
        options: &["vulkan", "dxvk", "opengl"],
    },
    Choice {
        table: "studio",
        key: "display",
        title: "Display",
        options: &["xwayland", "wayland", "x11"],
    },
    Choice {
        table: "studio",
        key: "theme",
        title: "Theme",
        options: &["auto", "light", "dark"],
    },
    Choice {
        table: "studio",
        key: "file_dialog",
        title: "Native file dialogs (radiowine)",
        options: &["auto", "always", "never"],
    },
];

/// Current value of `[table] key` as a string (`""` when absent).
fn current(config: &Config, table: &str, key: &str) -> String {
    serde_json::to_value(config)
        .ok()
        .and_then(|value| value.get(table)?.get(key)?.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// Build the page.
pub fn page(shared: &Rc<Shared>) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::new();
    let group = adw::PreferencesGroup::builder()
        .title("Launch")
        .description("Applies on the next launch.")
        .build();
    let config = &shared.ctx.config;
    let combos: Vec<(&Choice, adw::ComboRow)> = CHOICES
        .iter()
        .map(|choice| {
            let value = current(config, choice.table, choice.key);
            let selected = choice.options.iter().position(|o| *o == value).unwrap_or(0);
            let row = adw::ComboRow::builder()
                .title(choice.title)
                .model(&gtk::StringList::new(choice.options))
                .selected(u32::try_from(selected).unwrap_or(0))
                .build();
            group.add(&row);
            (choice, row)
        })
        .collect();
    let desktop = adw::EntryRow::builder()
        .title("Virtual desktop (e.g. 1920x1080, empty = off)")
        .text(config.studio.virtual_desktop.as_str())
        .build();
    group.add(&desktop);
    let save = gtk::Button::builder()
        .label("Save")
        .valign(gtk::Align::Center)
        .css_classes(["suggested-action"])
        .build();
    group.set_header_suffix(Some(&save));
    page.add(&group);
    let baseline = Rc::new(RefCell::new(config.clone()));
    let shared = Rc::clone(shared);
    save.connect_clicked(move |_| {
        let changes = collect_changes(&baseline.borrow(), &combos, &desktop.text());
        match save_changes(&shared.ctx.dirs.config_file(), &changes) {
            Ok(saved) => {
                *baseline.borrow_mut() = saved;
                shared.toast("Saved; applies on next launch");
            }
            Err(error) => shared.toast(&error.to_string()),
        }
    });
    page
}

fn collect_changes(
    baseline: &Config,
    combos: &[(&Choice, adw::ComboRow)],
    desktop: &str,
) -> Vec<Change> {
    let mut changes: Vec<Change> = combos
        .iter()
        .filter_map(|(choice, row)| {
            let index = usize::try_from(row.selected()).ok()?;
            let value = (*choice.options.get(index)?).to_owned();
            (value != current(baseline, choice.table, choice.key)).then_some(Change {
                table: choice.table,
                key: choice.key,
                value,
            })
        })
        .collect();
    if desktop != baseline.studio.virtual_desktop {
        changes.push(Change {
            table: "studio",
            key: "virtual_desktop",
            value: desktop.to_owned(),
        });
    }
    changes
}

/// Write `changes` into the config file (atomically) and return the new config.
fn save_changes(path: &Path, changes: &[Change]) -> Result<Config> {
    Config::ensure_file(path)?;
    let text = fs::read_to_string(path).io_context(format!("reading {}", path.display()))?;
    let updated = config_edit::apply(&text, changes, path)?;
    let temporary = path.with_extension("toml.tmp");
    fs::write(&temporary, &updated).io_context(format!("writing {}", temporary.display()))?;
    fs::rename(&temporary, path).io_context(format!("replacing {}", path.display()))?;
    Config::parse(&updated, path)
}
