//! The first page answers three questions, in this order of size:
//! where is my traffic going out right now, how fast, and where did
//! today's traffic go. The settings behind it sit in one quiet table.

use adw::prelude::*;

use crate::app::App;
use crate::model::{Mode, State};
use crate::ui::{self, hbox, label, vbox};
use crate::{chart, widgets, window};

pub fn build(app: &App) -> adw::ToolbarView {
    let body = vbox(44);
    body.append(&hero(app));
    body.append(&shares(app));
    body.append(&facts(app));
    let (view, _, _) = ui::page("概览", "", &ui::clamp(&body, 820));
    view
}

/// Exit node, big; the curve under it; the two rates as its legend.
fn hero(app: &App) -> gtk::Box {
    let via = label("", &["via"]);
    let exit = label("", &["exit"]);
    exit.set_ellipsize(gtk::pango::EllipsizeMode::End);
    let meta = label("", &["meta"]);
    let left = vbox(2);
    left.set_hexpand(true);
    left.append(&via);
    left.append(&exit);
    left.append(&meta);
    meta.set_margin_top(4);

    let rate = |class: &str, name: &str| {
        let key = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        key.add_css_class("rate-key");
        key.add_css_class(class);
        key.set_valign(gtk::Align::Center);
        let value = label("", &["rate"]);
        value.set_xalign(1.0);
        value.set_width_chars(9);
        let row = hbox(8);
        row.append(&key);
        row.append(&label(name, &["quiet", "small"]));
        row.append(&value);
        (row, value)
    };
    let (down_row, down) = rate("down", "下载");
    let (up_row, up) = rate("up", "上传");
    let right = vbox(4);
    right.set_valign(gtk::Align::End);
    right.append(&down_row);
    right.append(&up_row);

    let top = hbox(24);
    top.append(&left);
    top.append(&right);

    let a = app.clone();
    let curve = chart::build(move |d, u| a.update(|s| (s.down, s.up) = (d, u)));
    curve.set_margin_top(18);

    app.watch(move |s| {
        let (v, t, m) = headline(s);
        via.set_text(&v);
        exit.set_text(&t);
        meta.set_text(&m);
        let fmt = |b: f64| {
            let (n, u) = chart::rate(if s.on { b } else { 0.0 });
            format!("{n} {u}")
        };
        down.set_text(&fmt(s.down));
        up.set_text(&fmt(s.up));
    });

    let b = vbox(0);
    b.add_css_class("hero");
    b.append(&top);
    b.append(&curve);
    b
}

fn headline(s: &State) -> (String, String, String) {
    if !s.on {
        return ("anyclash 已关闭".into(), "未连接".into(), "打开左下角的开关即可连接".into());
    }
    let node = |g: &str| s.resolve(g);
    match s.mode {
        Mode::Direct => ("全部直连，不经过代理".into(), "直连".into(), format!("已连接 2 小时 14 分 · {}", s.kernel)),
        mode => {
            let n = node("节点选择");
            let via = if mode == Mode::Global {
                "全局 · 所有流量经过".to_owned()
            } else {
                "按规则分流 · 默认出口".to_owned()
            };
            let name = n.map(|n| ui::node_title(&n.name).to_owned()).unwrap_or_default();
            let detail = n
                .map(|n| match n.delay {
                    Some(ms) => format!("{} · {ms} ms · 已连接 2 小时 14 分", n.protocol),
                    None => format!("{} · 测速超时", n.protocol),
                })
                .unwrap_or_default();
            (via, name, detail)
        }
    }
}

/// Today's traffic by group: one stacked bar, then a row per group.
fn shares(app: &App) -> gtk::Box {
    let (parts, blocked): (Vec<(String, f64)>, u32) = app.read(|s| {
        let mut v: Vec<(String, f64)> =
            s.groups.iter().filter(|g| g.today > 0.0).map(|g| (g.name.clone(), g.today)).collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        (v, s.blocked_today)
    });
    let total: f64 = parts.iter().map(|p| p.1).sum();
    let hue = |name: &str, i: usize| if name == "国内" { 4 } else { i.min(3) };

    let title = label("今天的流量", &["section-title"]);
    title.set_hexpand(true);
    let aside =
        label(&format!("共 {} · 拦截 {} 次", bytes(total), crate::model::group_digits(blocked)), &["section-aside"]);
    let head = hbox(12);
    head.append(&title);
    head.append(&aside);

    let mut colour = 0;
    let mut hues = Vec::new();
    for (name, _) in &parts {
        hues.push(hue(name, colour));
        if name != "国内" {
            colour += 1;
        }
    }
    let bar = widgets::share_bar(parts.iter().zip(&hues).map(|((_, v), h)| (*v, *h)).collect());
    bar.set_margin_top(14);
    bar.set_margin_bottom(6);

    let list = gtk::ListBox::new();
    list.add_css_class("plain");
    list.set_selection_mode(gtk::SelectionMode::None);
    for ((name, v), h) in parts.iter().zip(&hues) {
        let n = label(name, &["name"]);
        n.set_width_chars(7);
        let node = label("", &["quiet"]);
        node.set_hexpand(true);
        node.set_ellipsize(gtk::pango::EllipsizeMode::End);
        let amount = label(&bytes(*v), &["amount"]);
        amount.set_xalign(1.0);
        let pct = label(&format!("{:.0}%", v / total * 100.0), &["faint", "tnum"]);
        pct.set_xalign(1.0);
        pct.set_width_chars(4);
        let row_box = hbox(12);
        row_box.add_css_class("share-row");
        row_box.append(&widgets::swatch(*h));
        row_box.append(&n);
        row_box.append(&node);
        row_box.append(&amount);
        row_box.append(&pct);
        let row = gtk::ListBoxRow::builder().child(&row_box).activatable(true).build();
        row.set_widget_name(&format!("group:{name}"));
        row.set_tooltip_text(Some("换节点"));
        let g = name.clone();
        app.watch(move |s| node.set_text(&window::pick_text(s, &g)));
        list.append(&row);
    }
    let a = app.clone();
    list.connect_row_activated(move |_, row| a.go(&row.widget_name()));

    let b = vbox(0);
    b.append(&head);
    b.append(&bar);
    b.append(&list);
    b
}

/// Settings you rarely touch, read as sentences, each with its one action.
fn facts(app: &App) -> gtk::Grid {
    let grid = gtk::Grid::builder().column_spacing(28).row_spacing(14).build();
    grid.add_css_class("facts");

    let row = |i: i32, key: &str, value: &gtk::Label, action: &gtk::Widget| {
        let k = label(key, &["key"]);
        value.add_css_class("value");
        value.set_hexpand(true);
        value.set_xalign(0.0);
        value.set_ellipsize(gtk::pango::EllipsizeMode::End);
        action.set_valign(gtk::Align::Center);
        grid.attach(&k, 0, i, 1, 1);
        grid.attach(value, 1, i, 1, 1);
        grid.attach(action, 2, i, 1, 1);
    };

    // How traffic is taken over, with the switches in a popover.
    let access = label("", &[]);
    let pop = vbox(0);
    let toggles = adw::PreferencesGroup::new();
    type Toggle = (&'static str, &'static str, fn(&State) -> bool, fn(&mut State, bool));
    let rows: [Toggle; 3] = [
        ("系统代理", "认系统代理的应用 · 127.0.0.1:7890", |s| s.system_proxy, |s, v| s.system_proxy = v),
        ("虚拟网卡", "接管所有应用，包括游戏和命令行", |s| s.tun, |s, v| s.tun = v),
        ("局域网共享", "让同一网络的手机、电视也能用", |s| s.lan, |s, v| s.lan = v),
    ];
    for (title, subtitle, get, set) in rows {
        let r = adw::SwitchRow::builder().title(title).subtitle(subtitle).build();
        let a = app.clone();
        r.connect_active_notify(move |r| {
            let on = r.is_active();
            if a.read(get) != on {
                a.update(|s| set(s, on));
            }
        });
        let w = r.clone();
        app.watch(move |s| w.set_active(get(s)));
        toggles.add(&r);
    }
    pop.append(&toggles);
    pop.set_margin_top(6);
    pop.set_margin_bottom(6);
    pop.set_margin_start(6);
    pop.set_margin_end(6);
    pop.set_width_request(380);
    let change = gtk::MenuButton::builder()
        .child(&label("更改", &[]))
        .css_classes(["flat"])
        .popover(&gtk::Popover::builder().child(&pop).build())
        .direction(gtk::ArrowType::Up)
        .build();
    let a = access.clone();
    app.watch(move |s| {
        let mut ways = Vec::new();
        if s.system_proxy {
            ways.push("系统代理 127.0.0.1:7890");
        }
        if s.tun {
            ways.push("虚拟网卡");
        }
        if s.lan {
            ways.push("局域网共享");
        }
        a.set_text(&if ways.is_empty() {
            "只开了端口 7890，需要应用自己设置代理".to_owned()
        } else {
            ways.join("，")
        });
    });
    row(0, "接管", &access, change.upcast_ref());

    let profile = app.read(|s| {
        s.profiles
            .iter()
            .find(|p| p.active)
            .map(|p| format!("{} · 已用 {:.0} / {:.0} GB · {}更新", p.name, p.used_gb, p.total_gb, p.updated))
            .unwrap_or_default()
    });
    let update = gtk::Button::builder().label("更新").css_classes(["flat"]).build();
    row(1, "订阅", &label(&profile, &[]), update.upcast_ref());

    let kernel = app.read(|s| format!("{} · 已是最新", s.kernel));
    let switch = gtk::Button::builder().label("切换").css_classes(["flat"]).action_name("win.kernels").build();
    row(2, "内核", &label(&kernel, &[]), switch.upcast_ref());
    grid
}

fn bytes(b: f64) -> String {
    match b {
        b if b >= 1e9 => format!("{:.2} GB", b / 1e9),
        b if b >= 1e6 => format!("{:.0} MB", b / 1e6),
        b => format!("{:.0} KB", b / 1e3),
    }
}
