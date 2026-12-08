//! Screenshots for docs and design review, driven by environment
//! variables so they need no extra tooling:
//!
//!   ANYCLASH_SHOT=out.png     write the window to this file and quit
//!   ANYCLASH_PAGE=rules       page to open first (a navigation tag)
//!   ANYCLASH_OPEN=rule:12     dialog to open: rule:<n>, import, prefs:<page>, raw
//!   ANYCLASH_TEST=github.com  text for the rules page's "where does it go" box
//!   ANYCLASH_SCHEME=dark      force dark or light

use adw::prelude::*;
use gtk::{glib, graphene};

use crate::app::App;
use crate::dialogs;

fn find(w: &gtk::Widget, name: &str) -> Option<gtk::Widget> {
    if w.widget_name() == name {
        return Some(w.clone());
    }
    let mut child = w.first_child();
    while let Some(c) = child {
        if let Some(hit) = find(&c, name) {
            return Some(hit);
        }
        child = c.next_sibling();
    }
    None
}

pub fn maybe_capture(window: &adw::ApplicationWindow, app: &App) {
    let Ok(path) = std::env::var("ANYCLASH_SHOT") else { return };
    match std::env::var("ANYCLASH_SCHEME").as_deref() {
        Ok("dark") => adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceDark),
        Ok("light") => adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceLight),
        _ => {}
    }
    if let Ok(page) = std::env::var("ANYCLASH_PAGE") {
        app.go(&page);
    }
    if let Ok(text) = std::env::var("ANYCLASH_TEST") {
        if let Some(e) = find(window.upcast_ref(), "rule-test").and_downcast::<gtk::Editable>() {
            e.set_text(&text);
        }
    }
    match std::env::var("ANYCLASH_OPEN").as_deref() {
        Ok("import") => dialogs::import(app),
        Ok("raw") => dialogs::raw(app),
        Ok(o) if o.starts_with("prefs:") => dialogs::preferences(app, Some(&o[6..])),
        Ok(o) if o.starts_with("rule:") => dialogs::rule_editor(app, o[5..].parse::<usize>().ok().map(|n| n - 1)),
        _ => {}
    }

    let window = window.clone();
    glib::timeout_add_local_once(std::time::Duration::from_millis(1600), move || {
        if let Err(e) = capture(&window, &path) {
            eprintln!("screenshot failed: {e}");
        }
        if let Some(app) = window.application() {
            app.quit();
        }
    });
}

fn capture(window: &adw::ApplicationWindow, path: &str) -> Result<(), String> {
    let (w, h) = (window.width() as f32, window.height() as f32);
    let scale = window.scale_factor() as f32;
    let paintable = gtk::WidgetPaintable::new(Some(window));
    let snapshot = gtk::Snapshot::new();
    snapshot.scale(scale, scale);
    paintable.snapshot(&snapshot, w as f64, h as f64);
    let node = snapshot.to_node().ok_or("nothing drawn")?;
    let renderer = window.renderer().ok_or("no renderer")?;
    let texture = renderer.render_texture(&node, Some(&graphene::Rect::new(0.0, 0.0, w * scale, h * scale)));
    texture.save_to_png(path).map_err(|e| e.to_string())
}
