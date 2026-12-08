//! Small builders shared by every page.

use adw::prelude::*;

// The palette. Warm paper and ink rather than white and grey, and one
// signal colour that only marks what is live or wrong. The slab, the block
// that says what is in effect, is always the inverse of the page.
const SCHEME_LIGHT: &str = "
@define-color paper #edeae3;
@define-color paper_deep #e2ded5;
@define-color ink #161615;
@define-color signal #e2461b;
@define-color slab_bg #161615;
@define-color slab_fg #edeae3;
@define-color window_bg_color @paper;
@define-color window_fg_color @ink;
@define-color view_bg_color @paper;
@define-color view_fg_color @ink;
@define-color headerbar_bg_color @paper;
@define-color headerbar_fg_color @ink;
@define-color headerbar_backdrop_color @paper;
@define-color sidebar_bg_color @paper;
@define-color sidebar_fg_color @ink;
@define-color card_bg_color #f6f4ef;
@define-color popover_bg_color #f6f4ef;
@define-color dialog_bg_color @paper;
@define-color accent_bg_color @signal;
@define-color accent_fg_color #ffffff;
@define-color accent_color #b8360f;
@define-color error_color #b8360f;
";
const SCHEME_DARK: &str = "
@define-color paper #121211;
@define-color paper_deep #201f1d;
@define-color ink #ebe7df;
@define-color signal #ff6a3d;
@define-color slab_bg #ebe7df;
@define-color slab_fg #121211;
@define-color window_bg_color @paper;
@define-color window_fg_color @ink;
@define-color view_bg_color @paper;
@define-color view_fg_color @ink;
@define-color headerbar_bg_color @paper;
@define-color headerbar_fg_color @ink;
@define-color headerbar_backdrop_color @paper;
@define-color sidebar_bg_color @paper;
@define-color sidebar_fg_color @ink;
@define-color card_bg_color #1b1a18;
@define-color popover_bg_color #1b1a18;
@define-color dialog_bg_color #1b1a18;
@define-color accent_bg_color @signal;
@define-color accent_fg_color #121211;
@define-color accent_color #ff7f57;
@define-color error_color #ff7f57;
";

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
