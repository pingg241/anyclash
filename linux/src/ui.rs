//! Small builders shared by every page.

use adw::prelude::*;

const SCHEME_LIGHT: &str = "@define-color accent_color #3e50c6;";
const SCHEME_DARK: &str = "@define-color accent_color #a9b3ff;";

pub fn load_css() {
    let display = gtk::gdk::Display::default().expect("a display");
    let base = gtk::CssProvider::new();
    base.load_from_string(include_str!("style.css"));
    gtk::style_context_add_provider_for_display(&display, &base, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);

    // The accent's text shade has to differ between light and dark.
    let scheme = gtk::CssProvider::new();
    gtk::style_context_add_provider_for_display(&display, &scheme, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    let style = adw::StyleManager::default();
    let apply =
        move |s: &adw::StyleManager| scheme.load_from_string(if s.is_dark() { SCHEME_DARK } else { SCHEME_LIGHT });
    apply(&style);
    style.connect_dark_notify(apply);
}

pub fn label(text: &str, classes: &[&str]) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.set_xalign(0.0);
    for c in classes {
        l.add_css_class(c);
    }
    l
}

pub fn vbox(spacing: i32) -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Vertical, spacing)
}

pub fn hbox(spacing: i32) -> gtk::Box {
    gtk::Box::new(gtk::Orientation::Horizontal, spacing)
}

/// Latency in the colour that tells you whether to care.
pub fn delay_label(delay: Option<u32>) -> gtk::Label {
    let l = gtk::Label::new(None);
    l.add_css_class("delay");
    l.set_valign(gtk::Align::Center);
    set_delay(&l, delay);
    l
}

pub fn set_delay(l: &gtk::Label, delay: Option<u32>) {
    for c in ["success", "warning", "error", "none"] {
        l.remove_css_class(c);
    }
    match delay {
        Some(ms) => {
            l.set_text(&format!("{ms} ms"));
            l.add_css_class(match ms {
                0..=120 => "success",
                121..=300 => "warning",
                _ => "error",
            });
        }
        None => {
            l.set_text("超时");
            l.add_css_class("none");
        }
    }
}

/// Where a rule sends traffic, coloured by kind of destination.
pub fn target_pill(target: &str) -> gtk::Label {
    let (text, class) = match target {
        "DIRECT" => ("直连", Some("direct")),
        "REJECT" => ("拦截", Some("reject")),
        t => (t, None),
    };
    let l = gtk::Label::new(Some(text));
    l.add_css_class("target");
    if let Some(c) = class {
        l.add_css_class(c);
    }
    l.set_valign(gtk::Align::Center);
    l
}

pub fn node_title(name: &str) -> &str {
    match name {
        "DIRECT" => "直连",
        "REJECT" => "拦截",
        n => n,
    }
}

pub fn clamp(child: &impl IsA<gtk::Widget>, width: i32) -> gtk::ScrolledWindow {
    let clamp = adw::Clamp::builder().maximum_size(width).tightening_threshold(width * 3 / 4).child(child).build();
    clamp.set_margin_top(24);
    clamp.set_margin_bottom(32);
    clamp.set_margin_start(12);
    clamp.set_margin_end(12);
    gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).child(&clamp).build()
}

/// A content page: its own header bar over `content`.
pub fn page(
    title: &str,
    subtitle: &str,
    content: &impl IsA<gtk::Widget>,
) -> (adw::ToolbarView, adw::HeaderBar, adw::WindowTitle) {
    let header = adw::HeaderBar::new();
    let window_title = adw::WindowTitle::new(title, subtitle);
    header.set_title_widget(Some(&window_title));
    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.set_content(Some(content));
    (view, header, window_title)
}

pub fn group(title: &str, description: Option<&str>) -> adw::PreferencesGroup {
    let g = adw::PreferencesGroup::builder().title(title).build();
    if let Some(d) = description {
        g.set_description(Some(d));
    }
    g
}

pub fn icon(name: &str) -> gtk::Image {
    gtk::Image::from_icon_name(name)
}

pub fn go_next() -> gtk::Image {
    let i = icon("go-next-symbolic");
    i.add_css_class("dim-label");
    i
}
