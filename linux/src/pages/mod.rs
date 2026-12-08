//! One module per page. `build` turns a navigation tag into its page.

mod connections;
mod group;
mod logs;
mod overview;
pub mod profiles;
pub mod rules;

use adw::prelude::*;

use crate::app::App;

pub fn build(app: &App, tag: &str) -> adw::NavigationPage {
    let (title, child) = build_content(app, tag);
    adw::NavigationPage::builder().title(title).tag(tag).child(&child).build()
}

/// A page's title and content, for showing it inside something else.
pub fn build_content<'a>(app: &App, tag: &'a str) -> (&'a str, gtk::Widget) {
    match tag {
        "rules" => ("规则", rules::build(app).upcast()),
        "connections" => ("连接", connections::build(app).upcast()),
        "logs" => ("日志", logs::build(app).upcast()),
        "profiles" => ("订阅", profiles::build(app).upcast()),
        t if t.starts_with("group:") => (&t["group:".len()..], group::build(app, &t["group:".len()..]).upcast()),
        _ => ("概览", overview::build(app).upcast()),
    }
}
