//! Studio page: installed and latest versions, runner, and the install/run actions.

use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};

use super::Shared;
use super::actions::action_button;
use crate::deploy::{self, version};
use crate::http::Http;
use crate::runner;

/// Build the page.
pub fn page(shared: &Rc<Shared>) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::new();
    let versions = adw::PreferencesGroup::builder()
        .title("Roblox Studio")
        .build();
    let installed = adw::ActionRow::builder().title("Installed").build();
    let latest = adw::ActionRow::builder().title("Latest").build();
    let refresh = gtk::Button::builder()
        .icon_name("view-refresh-symbolic")
        .tooltip_text("Check again")
        .valign(gtk::Align::Center)
        .build();
    latest.add_suffix(&refresh);
    versions.add(&installed);
    versions.add(&latest);
    versions.add(&runner_row(shared));
    page.add(&versions);
    page.add(&actions_group(shared));
    let update = {
        let shared = Rc::clone(shared);
        move || refresh_versions(&shared, &installed, &latest)
    };
    update();
    refresh.connect_clicked(move |_| update());
    page
}

fn runner_row(shared: &Shared) -> adw::ActionRow {
    let ctx = &shared.ctx;
    let (title, subtitle) = match runner::select(&ctx.config, &ctx.dirs) {
        Ok(runner) => {
            let build = runner::radiowine_info(runner.binary())
                .map_or_else(String::new, |info| format!(" (radiowine {info})"));
            (
                format!("Runner: {}{build}", runner.kind()),
                runner.binary().display().to_string(),
            )
        }
        Err(error) => ("Runner missing".to_owned(), error.to_string()),
    };
    adw::ActionRow::builder()
        .title(title)
        .subtitle(subtitle)
        .build()
}

fn actions_group(shared: &Rc<Shared>) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder()
        .title("Actions")
        .description("Each action runs as its own radiostrap process; see Logs for details.")
        .build();
    let buttons = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(12)
        .halign(gtk::Align::Start)
        .build();
    buttons.append(&action_button(shared, "Run", &["run"], true));
    buttons.append(&action_button(shared, "Install", &["install"], false));
    buttons.append(&action_button(shared, "Update", &["update"], false));
    buttons.append(&action_button(shared, "Kill", &["kill"], false));
    group.add(&buttons);
    group
}

fn refresh_versions(shared: &Shared, installed: &adw::ActionRow, latest: &adw::ActionRow) {
    let text = match deploy::installed_version(&shared.ctx) {
        Ok(Some(version)) => version.to_string(),
        Ok(None) => "not installed".to_owned(),
        Err(error) => error.to_string(),
    };
    installed.set_subtitle(&text);
    latest.set_subtitle("checking…");
    let latest = latest.clone();
    glib::spawn_future_local(async move {
        let result =
            gio::spawn_blocking(|| version::latest(&Http::new()).map(|v| v.to_string())).await;
        let text = match result {
            Ok(Ok(version)) => version,
            Ok(Err(error)) => error.to_string(),
            Err(_) => "check failed".to_owned(),
        };
        latest.set_subtitle(&text);
    });
}
