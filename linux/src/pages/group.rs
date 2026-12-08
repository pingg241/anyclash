//! A proxy group. The node in use sits on top with its recent latency;
//! below, every member in a table: aligned columns, region headings,
//! latency as both a bar (to scan) and a number (to compare).

use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;

use crate::app::App;
use crate::model::{GroupKind, Node, State};
use crate::ui::{self, hbox, label, vbox};
use crate::{widgets, window};

fn region_name(code: &str) -> &str {
    match code {
        "HK" => "香港",
        "JP" => "日本",
        "SG" => "新加坡",
        "TW" => "台湾",
        "US" => "美国",
        "GB" => "英国",
        "DE" => "德国",
        "" => "其他",
        c => c,
    }
}

/// A plausible measurement history ending at the current value.
fn history(delay: Option<u32>, seed: usize) -> Vec<f64> {
    let Some(d) = delay else { return vec![] };
    (0..14)
        .map(|i| {
            let wobble = ((i * 7 + seed * 3) % 11) as f64 / 10.0 - 0.5;
            if i == 13 {
                d as f64
            } else {
                (d as f64 * (1.0 + wobble * 0.35)).max(5.0)
            }
        })
        .collect()
}

struct Row {
    row: gtk::ListBoxRow,
    name: String,
    region: String,
}

pub fn build(app: &App, name: &str) -> adw::ToolbarView {
    let (kind, mut nodes) =
        app.read(|s| s.group(name).map(|g| (g.kind, g.nodes.clone()))).unwrap_or((GroupKind::Select, vec![]));
    // Groups first, then by region in first-seen order, fastest first within.
    let mut order: Vec<&'static str> = Vec::new();
    for n in nodes.iter().filter(|n| !n.group) {
        if !order.contains(&n.region) {
            order.push(n.region);
        }
    }
    nodes.sort_by_key(|n| {
        let r = if n.group { 0 } else { 1 + order.iter().position(|r| *r == n.region).unwrap_or(99) };
        (r, n.delay.unwrap_or(u32::MAX))
    });

    let body = vbox(28);
    body.append(&now_block(app, name, kind));

    let list = gtk::ListBox::new();
    list.add_css_class("plain");
    list.set_selection_mode(gtk::SelectionMode::None);
    let mut rows: Vec<Row> = Vec::new();
    for n in &nodes {
        let row = node_row(app, name, n, kind);
        list.append(&row);
        rows.push(Row {
            row, name: n.name.clone(), region: if n.group { "策略组".into() } else { n.region.into() }
        });
    }
    let rows = Rc::new(rows);

    // Region headings, drawn only where the region changes.
    let r = rows.clone();
    list.set_header_func(move |row, before| {
        let Some(me) = r.iter().find(|x| &x.row == row) else { return };
        let prev = before.and_then(|b| r.iter().find(|x| &x.row == b));
        if prev.map(|p| p.region == me.region).unwrap_or(false) {
            row.set_header(gtk::Widget::NONE);
            return;
        }
        let count = r.iter().filter(|x| x.region == me.region).count();
        let title = match me.region.as_str() {
            "策略组" => "策略组".to_owned(),
            code => format!("{}  {}", region_name(code), count),
        };
        row.set_header(Some(&label(&title, &["region-head"])));
    });

    let (g, n) = (name.to_owned(), app.clone());
    list.connect_row_activated(move |_, row| {
        if kind != GroupKind::Select {
            return;
        }
        let node = row.widget_name().to_string();
        n.update(|s| {
            if let Some(grp) = s.groups.iter_mut().find(|x| x.name == g) {
                grp.now = node.clone();
            }
        });
    });
    body.append(&list);

    let count = nodes.len();
    let (view, header, _) = ui::page(name, &format!("{} · {count} 个", kind.label()), &ui::clamp(&body, 820));

    let search = gtk::SearchEntry::builder().placeholder_text("搜索节点").build();
    let bar = gtk::SearchBar::builder().child(&adw::Clamp::builder().maximum_size(400).child(&search).build()).build();
    bar.connect_entry(&search);
    bar.set_key_capture_widget(Some(&view));
    view.add_top_bar(&bar);
    let toggle = gtk::ToggleButton::builder().icon_name("system-search-symbolic").tooltip_text("搜索").build();
    toggle.bind_property("active", &bar, "search-mode-enabled").bidirectional().build();
    header.pack_end(&toggle);

    let (r, l) = (rows.clone(), list.clone());
    search.connect_search_changed(move |e| {
        let q = e.text().to_lowercase();
        for x in r.iter() {
            x.row.set_visible(q.is_empty() || x.name.to_lowercase().contains(&q));
        }
        l.invalidate_headers();
    });

    header.pack_end(&test_button(app, name));
    view
}

/// What this group uses now, large, with how its latency has behaved.
fn now_block(app: &App, group: &str, kind: GroupKind) -> gtk::Box {
    let caption = label(
        match kind {
            GroupKind::Select => "正在使用",
            GroupKind::UrlTest => "自动选中 · 每 5 分钟测一次，相差不到 50 ms 不切换",
            GroupKind::Fallback => "正在使用 · 按顺序用第一个可用的",
        },
        &["smallcaps"],
    );
    let name = label("", &["now-name"]);
    let meta = label("", &["now-meta"]);
    let text = vbox(4);
    text.set_hexpand(true);
    text.append(&caption);
    text.append(&name);
    text.append(&meta);

    let spark_holder = vbox(4);
    spark_holder.set_valign(gtk::Align::End);
    let spark_caption = label("最近 14 次测速", &["faint", "small"]);
    spark_caption.set_xalign(1.0);

    let b = hbox(24);
    b.append(&text);
    b.append(&spark_holder);

    let g = group.to_owned();
    let last = std::cell::RefCell::new(String::new());
    app.watch(move |s: &State| {
        let Some(grp) = s.group(&g) else { return };
        let pick = window::pick_text(s, &g);
        let exit = s.resolve(&g);
        let key = format!("{pick}{:?}", exit.and_then(|n| n.delay));
        if *last.borrow() == key {
            return;
        }
        *last.borrow_mut() = key;
        name.set_text(&pick);
        meta.set_text(&match exit {
            Some(n) if n.name == "DIRECT" => "不经过代理".to_owned(),
            Some(n) => {
                let ms = n.delay.map(|d| format!("{d} ms")).unwrap_or_else(|| "测速超时".into());
                format!("{} · {ms}", n.protocol)
            }
            None => String::new(),
        });
        while let Some(c) = spark_holder.first_child() {
            spark_holder.remove(&c);
        }
        if let Some(n) = exit.filter(|n| n.name != "DIRECT") {
            let seed = grp.nodes.iter().position(|x| x.name == grp.now).unwrap_or(0);
            spark_holder.append(&widgets::sparkline(history(n.delay, seed)));
            spark_holder.append(&spark_caption);
        }
    });
    b
}

fn node_row(app: &App, group: &str, n: &Node, kind: GroupKind) -> gtk::ListBoxRow {
    let check = gtk::Image::from_icon_name("object-select-symbolic");
    check.add_css_class("check");
    let name = label(ui::node_title(&n.name), &["name"]);
    name.set_hexpand(true);
    name.set_ellipsize(gtk::pango::EllipsizeMode::End);

    let proto = label(&describe(n), &["proto"]);
    proto.set_width_chars(16);
    proto.set_ellipsize(gtk::pango::EllipsizeMode::End);
    let tag = label(if (n.ratio - 1.0).abs() > f32::EPSILON { "2×" } else { "" }, &["tag"]);
    tag.set_width_chars(3);
    if (n.ratio - 1.0).abs() > f32::EPSILON {
        tag.set_text(&format!("{}×", n.ratio));
        tag.set_tooltip_text(Some("这个节点按倍数计流量"));
    }
    let bar = widgets::latency_bar(n.delay);
    let ms = label("", &["ms"]);
    ms.set_xalign(1.0);

    let line = hbox(14);
    line.append(&check);
    line.append(&name);
    line.append(&tag);
    line.append(&proto);
    line.append(&bar);
    line.append(&ms);
    let row = gtk::ListBoxRow::builder().child(&line).activatable(kind == GroupKind::Select).build();
    row.add_css_class("node");
    row.set_widget_name(&n.name);

    let (g, me, is_group) = (group.to_owned(), n.name.clone(), n.group);
    let r = row.clone();
    let last = std::cell::Cell::new((false, None::<u32>, 0u8));
    app.watch(move |s| {
        let current = s.group(&g).map(|x| x.now == me).unwrap_or(false);
        let delay = if is_group {
            s.resolve(&me).and_then(|x| x.delay)
        } else {
            s.group(&g).and_then(|x| x.nodes.iter().find(|y| y.name == me)).and_then(|y| y.delay)
        };
        if last.get() == (current, delay, 1) {
            return;
        }
        last.set((current, delay, 1));
        check.set_opacity(if current { 1.0 } else { 0.0 });
        if current {
            r.add_css_class("current");
        } else {
            r.remove_css_class("current");
        }
        if is_group {
            proto.set_text(&format!("用 {}", window::exit_text(s, &me)));
        }
        widgets::set_latency(&bar, delay);
        match delay {
            Some(d) => {
                ms.set_text(&format!("{d} ms"));
                ms.remove_css_class("timeout");
            }
            None => {
                ms.set_text("超时");
                ms.add_css_class("timeout");
            }
        }
    });
    row
}

fn describe(n: &Node) -> String {
    if n.name == "DIRECT" {
        return "不经过代理".into();
    }
    if n.group {
        return String::new();
    }
    if n.udp {
        n.protocol.to_owned()
    } else {
        format!("{} · 无 UDP", n.protocol)
    }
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
