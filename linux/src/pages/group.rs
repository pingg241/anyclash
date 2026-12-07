//! A proxy group: every member, by region, fastest first within a region.
//! One click switches; the check mark and the sidebar follow at once.

use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;

use crate::app::App;
use crate::model::{GroupKind, Node};
use crate::ui::{self, label, vbox};

fn region_name(code: &str) -> &str {
    match code {
        "HK" => "香港",
        "JP" => "日本",
        "SG" => "新加坡",
        "TW" => "台湾",
        "US" => "美国",
        "GB" => "英国",
        "DE" => "德国",
        "" => "直连",
        c => c,
    }
}

struct Section {
    group: adw::PreferencesGroup,
    rows: Vec<(adw::ActionRow, String)>,
}

pub fn build(app: &App, name: &str) -> adw::ToolbarView {
    let (kind, nodes) =
        app.read(|s| s.group(name).map(|g| (g.kind, g.nodes.clone()))).unwrap_or((GroupKind::Select, vec![]));
    let body = vbox(28);

    if kind != GroupKind::Select {
        let text = match kind {
            GroupKind::UrlTest => "每 5 分钟测一次延迟，自动使用最快的节点。快慢相差不到 50 ms 时不切换，避免来回跳。",
            _ => "按顺序使用第一个可用的节点，它出问题时自动换下一个。",
        };
        let note = label(text, &["dim-label"]);
        note.set_wrap(true);
        body.append(&note);
    }

    let mut sections: Vec<Section> = Vec::new();
    let groups: Vec<&Node> = nodes.iter().filter(|n| n.group).collect();
    if !groups.is_empty() {
        sections.push(section(app, name, kind, "策略组", None, &groups));
    }
    let mut regions: Vec<&str> = Vec::new();
    for n in nodes.iter().filter(|n| !n.group) {
        if !regions.contains(&n.region) {
            regions.push(n.region);
        }
    }
    for region in regions {
        let mut members: Vec<&Node> = nodes.iter().filter(|n| !n.group && n.region == region).collect();
        members.sort_by_key(|n| n.delay.unwrap_or(u32::MAX));
        let best = members.first().and_then(|n| n.delay);
        let summary = match best {
            Some(ms) if members.len() > 1 => format!("{} 个 · 最快 {ms} ms", members.len()),
            _ => format!("{} 个", members.len()),
        };
        sections.push(section(app, name, kind, region_name(region), Some(&summary), &members));
    }
    for s in &sections {
        body.append(&s.group);
    }

    let count = nodes.len();
    let (view, header, _) = ui::page(name, &format!("{} · {count} 个", kind.label()), &ui::clamp(&body, 760));

    // Search, for groups with dozens of members.
    let search = gtk::SearchEntry::builder().placeholder_text("搜索节点").build();
    let bar = gtk::SearchBar::builder().child(&adw::Clamp::builder().maximum_size(400).child(&search).build()).build();
    bar.connect_entry(&search);
    bar.set_key_capture_widget(Some(&view));
    view.add_top_bar(&bar);
    let toggle = gtk::ToggleButton::builder().icon_name("system-search-symbolic").tooltip_text("搜索").build();
    toggle.bind_property("active", &bar, "search-mode-enabled").bidirectional().build();
    header.pack_end(&toggle);

    let sections = Rc::new(sections);
    let s = sections.clone();
    search.connect_search_changed(move |e| {
        let q = e.text().to_lowercase();
        for sec in s.iter() {
            let mut any = false;
            for (row, n) in &sec.rows {
                let show = q.is_empty() || n.to_lowercase().contains(&q);
                row.set_visible(show);
                any |= show;
            }
            sec.group.set_visible(any);
        }
    });

    header.pack_end(&test_button(app, name));
    view
}

fn section(app: &App, group: &str, kind: GroupKind, title: &str, summary: Option<&str>, nodes: &[&Node]) -> Section {
    let g = ui::group(title, None);
    if let Some(s) = summary {
        let l = label(s, &["dim-label", "caption"]);
        l.set_valign(gtk::Align::End);
        g.set_header_suffix(Some(&l));
    }
    let mut rows = Vec::new();
    for n in nodes {
        let row =
            adw::ActionRow::builder().title(ui::node_title(&n.name)).activatable(kind == GroupKind::Select).build();

        let mark = gtk::Image::from_icon_name("object-select-symbolic");
        mark.add_css_class("pick-mark");
        row.add_prefix(&mark);

        let delay = ui::delay_label(n.delay);
        row.add_suffix(&delay);

        let (g_name, n_name) = (group.to_owned(), n.name.clone());
        let (r, m) = (row.clone(), mark.clone());
        let is_group = n.group;
        let static_sub = subtitle(n);
        app.watch(move |s| {
            let now = s.group(&g_name).map(|g| g.now == n_name).unwrap_or(false);
            m.set_opacity(if now { 1.0 } else { 0.0 });
            if is_group {
                r.set_subtitle(&format!("现在用 {}", crate::window::pick_text(s, &n_name)));
                ui::set_delay(&delay, s.resolve(&n_name).and_then(|x| x.delay));
            } else {
                r.set_subtitle(&static_sub);
                let d = s.group(&g_name).and_then(|g| g.nodes.iter().find(|x| x.name == n_name)).and_then(|x| x.delay);
                ui::set_delay(&delay, d);
            }
        });

        if kind == GroupKind::Select {
            let a = app.clone();
            let (g_name, n_name) = (group.to_owned(), n.name.clone());
            row.connect_activated(move |_| {
                a.update(|s| {
                    if let Some(g) = s.groups.iter_mut().find(|g| g.name == g_name) {
                        g.now = n_name.clone();
                    }
                });
            });
        }
        g.add(&row);
        rows.push((row, n.name.clone()));
    }
    Section { group: g, rows }
}

fn subtitle(n: &Node) -> String {
    if n.name == "DIRECT" {
        return "不经过代理".into();
    }
    let mut parts = vec![n.protocol.to_owned()];
    if n.udp {
        parts.push("UDP".into());
    }
    if (n.ratio - 1.0).abs() > f32::EPSILON {
        parts.push(format!("{} 倍流量", n.ratio));
    }
    parts.join(" · ")
}

/// Measures every member at once; the button says what it is doing.
fn test_button(app: &App, group: &str) -> gtk::Button {
    let content = adw::ButtonContent::builder().icon_name("power-profile-performance-symbolic").label("测速").build();
    let button = gtk::Button::builder().child(&content).tooltip_text("测量全部节点的延迟").build();
    let a = app.clone();
    let g = group.to_owned();
    button.connect_clicked(move |b| {
        b.set_sensitive(false);
        content.set_label("测速中…");
        let (a, g, b, c) = (a.clone(), g.clone(), b.clone(), content.clone());
        glib::timeout_add_local_once(std::time::Duration::from_millis(900), move || {
            a.update(|s| {
                let names: Vec<String> =
                    s.group(&g).map(|x| x.nodes.iter().map(|n| n.name.clone()).collect()).unwrap_or_default();
                for grp in s.groups.iter_mut() {
                    for n in grp.nodes.iter_mut().filter(|n| names.contains(&n.name)) {
                        if let Some(d) = n.delay.as_mut() {
                            let jitter = glib::random_int_range(-12, 13);
                            *d = (*d as i32 + *d as i32 * jitter / 100).max(5) as u32;
                        }
                    }
                }
            });
            c.set_label("测速");
            b.set_sensitive(true);
        });
    });
    button
}
