//! anyclash for Linux. GTK4 and libadwaita, so it looks and behaves like
//! the rest of a GNOME desktop: system font, dark style and window
//! controls all follow the desktop settings.

mod app;
mod chart;
mod concept;
mod dialogs;
mod flow;
mod model;
mod pages;
mod shot;
mod ui;
mod widgets;
mod window;

use adw::prelude::*;

const APP_ID: &str = "io.github.pingg241.anyclash";

fn main() -> gtk::glib::ExitCode {
    let application = adw::Application::builder().application_id(APP_ID).build();
    application.connect_startup(|_| ui::load_css());
    application.connect_activate(|application| {
        // ANYCLASH_CONCEPT=map|tray opens the restructured design.
        let (window, app) = match std::env::var("ANYCLASH_CONCEPT").as_deref() {
            Ok("tray") => concept::tray(application),
            Ok(_) => concept::build(application),
            Err(_) => window::build(application),
        };
        window.present();
        shot::maybe_capture(&window, &app);
    });
    application.run_with_args::<&str>(&[])
}
