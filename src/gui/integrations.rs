//! AI & Rojo page: the MCP server command for AI clients and Rojo's Studio plugin.

use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};

use super::Shared;
use super::actions::action_button;
use crate::commands::mcp;
use crate::rojo;

/// Build the page.
pub fn page(shared: &Rc<Shared>) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::new();
    page.add(&mcp_group(shared));
    page.add(&rojo_group(shared));
    page
}

fn mcp_group(shared: &Rc<Shared>) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder()
        .title("AI clients (MCP)")
        .description("Enable MCP in Studio: Assistant → ⋯ → Manage MCP Servers.")
        .build();
    let wrapper = match mcp::ensure_wrapper(&shared.ctx) {
        Ok(path) => path.display().to_string(),
        Err(error) => error.to_string(),
    };
    let row = adw::ActionRow::builder()
        .title("Server command")
        .subtitle(wrapper)
        .subtitle_selectable(true)
        .build();
    group.add(&row);
    let copy = gtk::Button::builder()
        .label("Copy client config")
        .valign(gtk::Align::Center)
        .build();
    let shared = Rc::clone(shared);
    copy.connect_clicked(move |button| match mcp::client_config_json() {
        Ok(json) => {
            button.clipboard().set_text(&json);
            shared.toast("MCP client config copied");
        }
        Err(error) => shared.toast(&error.to_string()),
    });
    let config_row = adw::ActionRow::builder()
        .title("Client config (mcpServers JSON)")
        .build();
    config_row.add_suffix(&copy);
    group.add(&config_row);
    group
}

fn rojo_group(shared: &Rc<Shared>) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder()
        .title("Rojo")
        .description("`radiostrap run` keeps the plugin in step with the rojo CLI.")
        .build();
    let cli = adw::ActionRow::builder()
        .title("rojo CLI")
        .subtitle("checking…")
        .build();
    let plugin = adw::ActionRow::builder()
        .title("Studio plugin")
        .subtitle(
            rojo::installed_version(&shared.ctx.dirs).unwrap_or_else(|| "not installed".to_owned()),
        )
        .build();
    plugin.add_suffix(&action_button(
        shared,
        "Install plugin",
        &["rojo-plugin"],
        false,
    ));
    group.add(&cli);
    group.add(&plugin);
    glib::spawn_future_local(async move {
        let version = gio::spawn_blocking(rojo::cli_version).await.ok().flatten();
        cli.set_subtitle(&version.unwrap_or_else(|| "not on PATH".to_owned()));
    });
    group
}
