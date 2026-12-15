//! Run radiostrap subcommands as child processes, so each gets its own session log.

use std::process::{Child, Command, Stdio};
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};

use super::Shared;
use crate::error::{IoContext, Result};

/// Start this executable with `args`.
///
/// # Errors
/// Returns an error when the executable cannot be found or started.
pub fn spawn_self(args: &[&str]) -> Result<Child> {
    let exe = std::env::current_exe().io_context("locating radiostrap executable")?;
    Command::new(&exe)
        .args(args)
        .stdin(Stdio::null())
        .spawn()
        .io_context(format!("starting {} {}", exe.display(), args.join(" ")))
}

/// Run `radiostrap args` in the background with `button` disabled; toast the outcome.
pub fn run_action(
    shared: &Rc<Shared>,
    label: &'static str,
    args: &'static [&'static str],
    button: &gtk::Button,
) {
    let mut child = match spawn_self(args) {
        Ok(child) => child,
        Err(error) => {
            shared.toast(&error.to_string());
            return;
        }
    };
    button.set_sensitive(false);
    let shared = Rc::clone(shared);
    let button = button.clone();
    glib::spawn_future_local(async move {
        let status = gio::spawn_blocking(move || child.wait()).await;
        button.set_sensitive(true);
        let message = match status {
            Ok(Ok(status)) if status.success() => format!("{label} finished"),
            Ok(Ok(status)) => {
                let code = status
                    .code()
                    .map_or_else(|| "signal".to_owned(), |code| code.to_string());
                format!("{label} failed (exit {code}); see Logs")
            }
            _ => format!("{label} failed; see Logs"),
        };
        shared.toast(&message);
    });
}

/// A button with `label` (and `suggested` styling) that runs `radiostrap args`.
pub fn action_button(
    shared: &Rc<Shared>,
    label: &'static str,
    args: &'static [&'static str],
    suggested: bool,
) -> gtk::Button {
    let button = gtk::Button::builder()
        .label(label)
        .valign(gtk::Align::Center)
        .build();
    if suggested {
        button.add_css_class("suggested-action");
    }
    let shared = Rc::clone(shared);
    button.connect_clicked(move |button| run_action(&shared, label, args, button));
    button
}
