//! Optional GTK4/libadwaita front end: Studio actions, settings, AI & Rojo, logs.

mod actions;
mod integrations;
mod logs;
mod settings;
mod status;

use std::process::ExitCode;
use std::rc::Rc;

use adw::prelude::*;

use crate::context::Context;
use crate::error::Result;
use crate::http::Http;

/// State every page shares.
pub(crate) struct Shared {
    /// Directories and the config loaded at startup.
    pub ctx: Context,
    /// Where pages report results.
    pub toasts: adw::ToastOverlay,
}

impl Shared {
    /// Show a short message at the bottom of the window.
    pub fn toast(&self, message: &str) {
        self.toasts.add_toast(adw::Toast::new(message));
    }
}

/// Open the main window and run until it closes.
///
/// # Errors
/// Never fails today; the `Result` keeps the command signature uniform.
pub fn run(ctx: &Context) -> Result<ExitCode> {
    if let Err(error) = crate::desktop::install_icon(&ctx.dirs) {
        log::warn!("could not install the app icon: {error}");
    }
    let app = adw::Application::builder()
        .application_id(crate::desktop::ICON_NAME)
        .build();
    let dirs = ctx.dirs.clone();
    let config = ctx.config.clone();
    app.connect_activate(move |app| {
        let ctx = Context {
            dirs: dirs.clone(),
            config: config.clone(),
            http: Http::new(),
            session_log: None,
        };
        build_window(app, ctx);
    });
    // GTK must not see radiostrap's own arguments.
    let status = app.run_with_args::<&str>(&[]);
    Ok(if status == gtk::glib::ExitCode::SUCCESS {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn build_window(app: &adw::Application, ctx: Context) {
    let toasts = adw::ToastOverlay::new();
    let shared = Rc::new(Shared {
        ctx,
        toasts: toasts.clone(),
    });
    let stack = adw::ViewStack::new();
    let pages: [(gtk::Widget, &str, &str, &str); 4] = [
        (
            status::page(&shared).upcast(),
            "status",
            "Studio",
            "media-playback-start-symbolic",
        ),
        (
            settings::page(&shared).upcast(),
            "settings",
            "Settings",
            "preferences-system-symbolic",
        ),
        (
            integrations::page(&shared).upcast(),
            "integrations",
            "AI & Rojo",
            "applications-engineering-symbolic",
        ),
        (
            logs::page(&shared).upcast(),
            "logs",
            "Logs",
            "text-x-generic-symbolic",
        ),
    ];
    for (widget, name, title, icon) in pages {
        stack.add_titled_with_icon(&widget, Some(name), title, icon);
    }
    let switcher = adw::ViewSwitcher::builder()
        .stack(&stack)
        .policy(adw::ViewSwitcherPolicy::Wide)
        .build();
    let header = adw::HeaderBar::builder().title_widget(&switcher).build();
    toasts.set_child(Some(&stack));
    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.set_content(Some(&toasts));
    adw::ApplicationWindow::builder()
        .application(app)
        .title("Radiostrap")
        .icon_name(crate::desktop::ICON_NAME)
        .default_width(760)
        .default_height(580)
        .content(&view)
        .build()
        .present();
}
