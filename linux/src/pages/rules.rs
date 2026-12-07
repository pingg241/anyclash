//! Rules as sentences instead of YAML. The question people actually have,
//! "where does this site go?", gets its own box at the top.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;

use crate::app::App;
use crate::dialogs;
use crate::model::{group_digits, Cond, State};
use crate::ui::{self, label, vbox};

/// Pango markup: connective words quiet, the values plain.
pub fn sentence(c: &Cond) -> String {
    let q = |s: &str| format!("<span alpha=\"62%\">{s}</span>");
    let v = |s: &str| glib::markup_escape_text(s).to_string();
    match c {
        Cond::Domain(x) => format!("{} {}", q("域名是"), v(x)),
        Cond::Suffix(x) => format!("{} {} {}", q("域名以"), v(x), q("结尾")),
        Cond::Keyword(x) => format!("{} {}", q("域名包含"), v(x)),
        Cond::RuleSet(x, _) => format!("{} {}", q("在规则集"), v(x)),
        Cond::GeoIp(x) => format!("{} {}", q("IP 归属地是"), v(if x == "CN" { "中国" } else { x })),
        Cond::IpCidr(x) => format!("{} {}", q("IP 在网段"), v(x)),
        Cond::Process(x) => format!("{} {} {}", q("由"), v(x), q("发出")),
        Cond::Network(x) => format!("{} {}", q("协议"), v(x)),
        Cond::Port(x) => format!("{} {}", q("端口"), v(x)),
        Cond::All(cs) => cs.iter().map(sentence).collect::<Vec<_>>().join(&format!(" {} ", q("且"))),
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

pub fn build(app: &App) -> adw::ToolbarView {
    let body = vbox(32);

    // Where does this go?
    let tester = ui::group("这个网址走哪里？", None);
    let entry = adw::EntryRow::builder().title("输入网址或域名").build();
    entry.set_widget_name("rule-test");
    entry.add_prefix(&ui::icon("system-search-symbolic"));
    tester.add(&entry);
    let verdict = adw::ActionRow::builder().visible(false).build();
    let arrow = ui::icon("mail-forward-symbolic");
    arrow.add_css_class("accent");
    verdict.add_prefix(&arrow);
    verdict.add_css_class("verdict");
    tester.add(&verdict);
    body.append(&tester);

    // The list.
    let list_group = ui::group("规则", Some("从上往下逐条比对，命中第一条就停下。拖动左边的把手调整顺序。"));
    let add = adw::ButtonContent::builder().icon_name("list-add-symbolic").label("添加").build();
    let add = gtk::Button::builder()
        .child(&add)
        .css_classes(["flat"])
        .valign(gtk::Align::Center)
        .action_name("win.new-rule")
        .build();
    list_group.set_header_suffix(Some(&add));
    body.append(&list_group);

    let rows: Rc<RefCell<Vec<adw::ActionRow>>> = Rc::default();
    let rendered = Rc::new(std::cell::Cell::new(u32::MAX));
    {
        let (a, rows, rendered, list_group) = (app.clone(), rows.clone(), rendered.clone(), list_group.clone());
        app.watch(move |s| {
            if rendered.get() == s.rules_rev {
                return;
            }
            rendered.set(s.rules_rev);
            for r in rows.borrow_mut().drain(..) {
                list_group.remove(&r);
            }
            for i in 0..s.rules.len() {
                let row = rule_row(&a, s, i);
                list_group.add(&row);
                rows.borrow_mut().push(row);
            }
        });
    }

    // Rule sets.
    let sets = ui::group("规则集", Some("从远程下载，每天自动更新一次"));
    app.read(|s| {
        for r in &s.rule_sets {
            let row = adw::ActionRow::builder()
                .title(r.name)
                .subtitle(format!("{} · {} 条 · {}更新", r.behavior, group_digits(r.count), r.updated))
                .build();
            let refresh = gtk::Button::builder()
                .icon_name("view-refresh-symbolic")
                .tooltip_text("立即更新")
                .valign(gtk::Align::Center)
                .css_classes(["flat"])
                .build();
            row.add_suffix(&refresh);
            sets.add(&row);
        }
    });
    body.append(&sets);

    let (a, v, rows_c) = (app.clone(), verdict.clone(), rows.clone());
    entry.connect_changed(move |e| {
        let host = host_of(&e.text());
        let hit = a.read(|s| {
            s.first_match(&host).map(|(i, r)| {
                let via = match r.target.as_str() {
                    "DIRECT" => "直连，不经过代理".to_owned(),
                    "REJECT" => "被拦截".to_owned(),
                    t => format!("交给 {} → {}", t, crate::window::pick_text(s, t)),
                };
                (i, format!("第 {} 条：{}", i + 1, sentence(&r.cond)), via)
            })
        });
        for (i, row) in rows_c.borrow().iter().enumerate() {
            if hit.as_ref().map(|h| h.0) == Some(i) {
                row.add_css_class("rule-hit");
            } else {
                row.remove_css_class("rule-hit");
            }
        }
        match hit {
            Some((_, title, via)) => {
                v.set_title(&via);
                v.set_subtitle(&title);
                v.set_visible(true);
            }
            None => v.set_visible(false),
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

fn rule_row(app: &App, s: &State, i: usize) -> adw::ActionRow {
    let rule = &s.rules[i];
    let row =
        adw::ActionRow::builder().title(sentence(&rule.cond)).use_markup(true).activatable(true).title_lines(1).build();
    if let Some(d) = detail(s, i) {
        row.set_subtitle(&glib::markup_escape_text(&d));
    }
    let handle = ui::icon("list-drag-handle-symbolic");
    handle.add_css_class("dim-label");
    if matches!(rule.cond, Cond::Final) {
        handle.set_opacity(0.0);
    }
    let index = label(&format!("{}", i + 1), &["rule-index"]);
    index.set_xalign(1.0);
    row.add_prefix(&index);
    row.add_prefix(&handle);
    row.add_suffix(&ui::target_pill(&rule.target));
    let a = app.clone();
    row.connect_activated(move |_| dialogs::rule_editor(&a, Some(i)));
    row
}
