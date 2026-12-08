//! Rules as sentences instead of YAML. The question people actually have,
//! "where does this site go?", is the page's first line, and the answer is
//! drawn as the path the traffic takes.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;

use crate::app::App;
use crate::model::{group_digits, Cond, State};
use crate::ui::{self, hbox, label, vbox};
use crate::{dialogs, widgets, window};

/// Pango markup: connective words quiet, the values plain.
pub fn sentence(c: &Cond) -> String {
    let q = |s: &str| format!("<span alpha=\"55%\">{s}</span>");
    let v = |s: &str| glib::markup_escape_text(s).to_string();
    match c {
        Cond::Domain(x) => format!("{} {}", q("域名是"), v(x)),
        Cond::Suffix(x) => format!("{} {} {}", q("域名以"), v(x), q("结尾")),
        Cond::Keyword(x) => format!("{} {}", q("域名包含"), v(x)),
        Cond::RuleSet(x, _) => format!("{} {}", q("在规则集"), v(x)),
        Cond::GeoIp(x) => format!("{} {}", q("IP 归属地是"), v(if x == "CN" { "中国" } else { x })),
        Cond::IpCidr(x) => format!("{} {}", q("IP 在网段"), v(x)),
        Cond::Process(x) => format!("{} {} {}", q("由"), v(x), q("发出")),
        Cond::Network(x) => format!("{} {}", q("协议是"), v(x)),
        Cond::Port(x) => format!("{} {}", q("端口是"), v(x)),
        Cond::All(cs) => cs.iter().map(sentence).collect::<Vec<_>>().join(&format!(" {} ", q("并且"))),
        Cond::Final => "其余所有流量".to_owned(),
    }
}

fn detail(s: &State, i: usize) -> Option<String> {
    let r = &s.rules[i];
    let extra = match &r.cond {
        Cond::RuleSet(_, n) => Some(format!("{} 条", group_digits(*n))),
        Cond::Final => Some("兜底，始终在最后".to_owned()),
        _ => None,
    };
    match (extra, &r.note) {
        (Some(e), Some(n)) => Some(format!("{e} · {n}")),
        (e, n) => e.or_else(|| n.clone()),
    }
}

/// "https://www.Example.com/a?b" → "www.example.com"
fn host_of(text: &str) -> String {
    let t = text.trim();
    let t = t.split("://").nth(1).unwrap_or(t);
    let t = t.split(['/', '?', '#']).next().unwrap_or("");
    let t = t.rsplit('@').next().unwrap_or(t);
    let t = t.split(':').next().unwrap_or(t);
    t.to_ascii_lowercase()
}

// Column widths shared by the heading and the rows.
const NUM_W: i32 = 24;
const TARGET_W: i32 = 110;
const HITS_W: i32 = 72;

fn target_text(t: &str) -> &str {
    match t {
        "DIRECT" => "直连",
        "REJECT" => "拦截",
        t => t,
    }
}

pub fn build(app: &App) -> adw::ToolbarView {
    let body = vbox(36);

    // Where does this go?
    let ask = vbox(0);
    let entry = gtk::Entry::builder()
        .placeholder_text("这个网址走哪里？输入网址或域名试试")
        .primary_icon_name("system-search-symbolic")
        .build();
    entry.add_css_class("ask");
    entry.set_widget_name("rule-test");
    ask.append(&entry);
    let route = widgets::Route::new();
    let route_revealer =
        gtk::Revealer::builder().child(&route.widget).transition_type(gtk::RevealerTransitionType::SlideDown).build();
    ask.append(&route_revealer);
    body.append(&ask);

    // The list.
    let section = vbox(0);
    let head = hbox(8);
    let title = label("规则", &["section-title"]);
    let aside = label("从上往下比对，命中第一条就停", &["section-aside"]);
    aside.set_hexpand(true);
    aside.set_xalign(0.0);
    let add = adw::ButtonContent::builder().icon_name("list-add-symbolic").label("添加规则").build();
    let add = gtk::Button::builder().child(&add).css_classes(["flat"]).action_name("win.new-rule").build();
    head.append(&title);
    head.append(&aside);
    head.append(&add);
    head.set_margin_bottom(10);
    section.append(&head);

    let columns = hbox(14);
    columns.add_css_class("listhead");
    let c_num = label("#", &[]);
    c_num.set_width_request(NUM_W);
    c_num.set_xalign(1.0);
    let c_cond = label("条件", &[]);
    c_cond.set_hexpand(true);
    c_cond.set_xalign(0.0);
    c_cond.set_margin_start(16 + 14);
    let c_target = label("交给", &[]);
    c_target.set_width_request(TARGET_W);
    c_target.set_xalign(0.0);
    let c_hits = label("今天命中", &[]);
    c_hits.set_width_request(HITS_W);
    c_hits.set_xalign(1.0);
    columns.append(&c_num);
    columns.append(&c_cond);
    columns.append(&c_target);
    columns.append(&c_hits);
    section.append(&columns);

    let list = gtk::ListBox::new();
    list.add_css_class("plain");
    list.add_css_class("rules");
    list.set_selection_mode(gtk::SelectionMode::None);
    section.append(&list);
    body.append(&section);

    let rows: Rc<RefCell<Vec<gtk::ListBoxRow>>> = Rc::default();
    {
        let (rows, list) = (rows.clone(), list.clone());
        let rendered = std::cell::Cell::new(u32::MAX);
        app.watch(move |s| {
            if rendered.get() == s.rules_rev {
                return;
            }
            rendered.set(s.rules_rev);
            for r in rows.borrow_mut().drain(..) {
                list.remove(&r);
            }
            for i in 0..s.rules.len() {
                let row = rule_row(s, i);
                list.append(&row);
                rows.borrow_mut().push(row);
            }
        });
    }
    let a = app.clone();
    list.connect_row_activated(move |_, row| dialogs::rule_editor(&a, Some(row.index() as usize)));

    body.append(&rule_sets(app));

    let (a, rows_c, rev) = (app.clone(), rows.clone(), route_revealer.clone());
    entry.connect_changed(move |e| {
        let host = host_of(&e.text());
        let hit = a.read(|s| {
            s.first_match(&host).map(|(i, r)| {
                let mut stops = vec![
                    ("网址".to_owned(), host.clone(), false),
                    (format!("命中第 {} 条", i + 1), plain(&r.cond), false),
                ];
                match r.target.as_str() {
                    "DIRECT" => stops.push(("交给".into(), "直连，不经过代理".into(), true)),
                    "REJECT" => stops.push(("交给".into(), "拦截，连接被拒绝".into(), true)),
                    t => {
                        stops.push(("交给".into(), t.to_owned(), false));
                        let exit = window::exit_text(s, t);
                        let ms = s.resolve(t).and_then(|n| n.delay).map(|d| format!(" · {d} ms")).unwrap_or_default();
                        stops.push(("出口".into(), format!("{exit}{ms}"), true));
                    }
                }
                (i, stops)
            })
        });
        for (i, row) in rows_c.borrow().iter().enumerate() {
            if hit.as_ref().map(|h| h.0) == Some(i) {
                row.add_css_class("hit");
            } else {
                row.remove_css_class("hit");
            }
        }
        match hit {
            Some((_, stops)) if !host.is_empty() => {
                route.set(&stops);
                rev.set_reveal_child(true);
            }
            _ => rev.set_reveal_child(false),
        }
    });

    let (view, header, title) = ui::page("规则", "", &ui::clamp(&body, 860));
    app.watch(move |s| title.set_subtitle(&format!("{} 条规则 · {} 个规则集", s.rules.len(), s.rule_sets.len())));

    let menu = gtk::gio::Menu::new();
    menu.append(Some("以 YAML 查看和编辑"), Some("win.raw"));
    menu.append(Some("从剪贴板导入规则"), Some("win.raw"));
    let more =
        gtk::MenuButton::builder().icon_name("view-more-symbolic").menu_model(&menu).tooltip_text("更多").build();
    header.pack_end(&more);
    view
}

/// The condition without markup, for the route.
fn plain(c: &Cond) -> String {
    let markup = sentence(c);
    gtk::pango::parse_markup(&markup, '\0').map(|(_, t, _)| t.to_string()).unwrap_or(markup)
}

fn rule_row(s: &State, i: usize) -> gtk::ListBoxRow {
    let rule = &s.rules[i];
    let line = hbox(14);

    let num = label(&format!("{}", i + 1), &["num"]);
    num.set_width_request(NUM_W);
    num.set_xalign(1.0);
    line.append(&num);

    let handle = ui::icon("list-drag-handle-symbolic");
    handle.add_css_class("handle");
    if matches!(rule.cond, Cond::Final) {
        handle.set_visible(false);
    }
    let handle_slot = gtk::Box::builder().width_request(16).build();
    handle_slot.append(&handle);
    line.append(&handle_slot);

    let text = vbox(2);
    text.set_hexpand(true);
    text.set_valign(gtk::Align::Center);
    let cond = label("", &["cond"]);
    cond.set_markup(&sentence(&rule.cond));
    cond.set_ellipsize(gtk::pango::EllipsizeMode::End);
    text.append(&cond);
    if let Some(d) = detail(s, i) {
        let note = label(&d, &["note"]);
        note.set_ellipsize(gtk::pango::EllipsizeMode::End);
        text.append(&note);
    }
    line.append(&text);

    let target = label(target_text(&rule.target), &["target"]);
    match rule.target.as_str() {
        "DIRECT" => target.add_css_class("direct"),
        "REJECT" => target.add_css_class("reject"),
        _ => {}
    }
    target.set_width_request(TARGET_W);
    target.set_max_width_chars(1);
    target.set_xalign(0.0);
    target.set_ellipsize(gtk::pango::EllipsizeMode::End);
    line.append(&target);

    let hits = label(if rule.hits == 0 { "—" } else { "" }, &["hits"]);
    if rule.hits > 0 {
        hits.set_text(&group_digits(rule.hits));
    }
    hits.set_width_request(HITS_W);
    hits.set_xalign(1.0);
    line.append(&hits);

    let row = gtk::ListBoxRow::builder().child(&line).build();
    row.add_css_class("rule");
    row
}

fn rule_sets(app: &App) -> gtk::Box {
    let section = vbox(0);
    let head = hbox(8);
    head.set_margin_bottom(10);
    let title = label("规则集", &["section-title"]);
    let aside = label("从远程下载，每天自动更新", &["section-aside"]);
    aside.set_hexpand(true);
    aside.set_xalign(0.0);
    head.append(&title);
    head.append(&aside);
    section.append(&head);

    let list = gtk::ListBox::new();
    list.add_css_class("plain");
    list.set_selection_mode(gtk::SelectionMode::None);
    app.read(|s| {
        for r in &s.rule_sets {
            let line = hbox(14);
            let name = label(r.name, &["set-name"]);
            name.set_hexpand(true);
            let kind = label(r.behavior, &["quiet", "small"]);
            kind.set_width_chars(8);
            let count = label(&format!("{} 条", group_digits(r.count)), &["quiet", "small", "tnum"]);
            count.set_width_chars(10);
            count.set_xalign(1.0);
            let when = label(&format!("{}更新", r.updated), &["faint", "small"]);
            when.set_width_chars(10);
            when.set_xalign(1.0);
            let refresh = gtk::Button::builder()
                .icon_name("view-refresh-symbolic")
                .tooltip_text("立即更新")
                .css_classes(["flat", "circular"])
                .build();
            line.append(&name);
            line.append(&kind);
            line.append(&count);
            line.append(&when);
            line.append(&refresh);
            let row = gtk::ListBoxRow::builder().child(&line).activatable(false).build();
            row.add_css_class("set");
            list.append(&row);
        }
    });
    section.append(&list);
    section
}
