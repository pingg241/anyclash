//! First thing you see: is it working, how fast, and through what.
//! Everything here is one click from changing it.

use adw::prelude::*;

use crate::app::App;
use crate::model::{GroupKind, Mode};
use crate::ui::{self, hbox, label, vbox};
use crate::{chart, window};

pub fn build(app: &App) -> adw::ToolbarView {
    let body = vbox(32);
    body.append(&hero(app));
    body.append(&exits(app));
    body.append(&access(app));
    body.append(&subscription(app));
    let (view, _, _) = ui::page("概览", "", &ui::clamp(&body, 760));
    view
}

fn metric(name: &str) -> (gtk::Box, gtk::Label, gtk::Label) {
    let value = label("", &["metric"]);
    let unit = label("", &["metric-unit"]);
    let line = hbox(4);
    line.set_baseline_position(gtk::BaselinePosition::Center);
    value.set_valign(gtk::Align::Baseline);
    unit.set_valign(gtk::Align::Baseline);
    line.append(&value);
    line.append(&unit);
    let b = vbox(2);
    b.append(&label(name, &["metric-name"]));
    b.append(&line);
    (b, value, unit)
}

fn hero(app: &App) -> gtk::Box {
    let dot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    dot.add_css_class("status-dot");
    dot.set_valign(gtk::Align::Center);
    let status = label("", &["status-title"]);
    let title = hbox(12);
    title.append(&dot);
    title.append(&status);
    let meta = label("", &["dim-label"]);
    meta.set_wrap(true);

    let left = vbox(6);
    left.set_hexpand(true);
    left.append(&title);
    left.append(&meta);

    let (down, dv, du) = metric("下载");
    let (up, uv, uu) = metric("上传");
    let right = hbox(32);
    right.set_valign(gtk::Align::End);
    right.append(&down);
    right.append(&up);

    let top = hbox(24);
    top.append(&left);
    top.append(&right);

    let a = app.clone();
    let curve = chart::build(move |d, u| a.update(|s| (s.down, s.up) = (d, u)));

    app.watch(move |s| {
        status.set_text(if s.on { "已连接" } else { "未连接" });
        if s.on {
            dot.remove_css_class("off");
        } else {
            dot.add_css_class("off");
        }
        let mode = match s.mode {
            Mode::Rule => "按规则分流".to_owned(),
            Mode::Global => format!("全局，都走 {}", window::pick_text(s, "节点选择")),
            Mode::Direct => "全部直连".to_owned(),
        };
        meta.set_text(&if s.on {
            format!("{mode} · 已运行 2 小时 14 分 · {}", s.kernel)
        } else {
            "流量不经过 anyclash。打开左下角的开关即可连接。".to_owned()
        });
        let (v, u) = chart::rate(if s.on { s.down } else { 0.0 });
        dv.set_text(&v);
        du.set_text(u);
        let (v, u) = chart::rate(if s.on { s.up } else { 0.0 });
        uv.set_text(&v);
        uu.set_text(u);
    });

    let b = vbox(20);
    b.append(&top);
    b.append(&curve);
    b
}

/// The groups rules send traffic to, each with what it uses right now.
fn exits(app: &App) -> adw::PreferencesGroup {
    let g = ui::group("出口", Some("规则把流量交给这些组。点一下就能换节点。"));
    let names: Vec<(String, &'static str)> = app.read(|s| {
        s.groups
            .iter()
            .filter(|g| g.kind == GroupKind::Select && g.name != "国内")
            .map(|g| (g.name.clone(), g.icon))
            .collect()
    });
    for (name, icon) in names {
        let row = adw::ActionRow::builder().title(&name).activatable(true).build();
        row.add_prefix(&ui::icon(icon));
        let delay = ui::delay_label(None);
        row.add_suffix(&delay);
        row.add_suffix(&ui::go_next());
        let (n, r) = (name.clone(), row.clone());
        app.watch(move |s| {
            r.set_subtitle(&window::pick_text(s, &n));
            ui::set_delay(&delay, s.resolve(&n).and_then(|x| x.delay));
        });
        let a = app.clone();
        row.connect_activated(move |_| a.go(&format!("group:{name}")));
        g.add(&row);
    }
    g
}

fn access(app: &App) -> adw::PreferencesGroup {
    use crate::model::State;
    type Toggle = (&'static str, &'static str, fn(&State) -> bool, fn(&mut State, bool));
    let g = ui::group("接管方式", None);
    let rows: [Toggle; 3] = [
        ("系统代理", "浏览器等认系统代理的应用 · 127.0.0.1:7890", |s| s.system_proxy, |s, v| s.system_proxy = v),
        ("虚拟网卡", "接管所有应用，包括游戏和命令行工具", |s| s.tun, |s, v| s.tun = v),
        ("局域网共享", "同一网络里的手机、电视也能用这台电脑上网", |s| s.lan, |s, v| s.lan = v),
    ];
    for (title, subtitle, get, set) in rows {
        let row = adw::SwitchRow::builder().title(title).subtitle(subtitle).build();
        let a = app.clone();
        row.connect_active_notify(move |r| {
            let on = r.is_active();
            if a.read(get) != on {
                a.update(|s| set(s, on));
            }
        });
        let r = row.clone();
        app.watch(move |s| r.set_active(get(s)));
        g.add(&row);
    }
    g
}

fn subscription(app: &App) -> adw::PreferencesGroup {
    let g = ui::group("订阅", None);
    let manage = gtk::Button::builder().label("管理").css_classes(["flat"]).valign(gtk::Align::Center).build();
    let a = app.clone();
    manage.connect_clicked(move |_| a.go("profiles"));
    g.set_header_suffix(Some(&manage));

    app.read(|s| {
        for p in s.profiles.iter().filter(|p| p.active) {
            let row = adw::ActionRow::builder()
                .title(p.name)
                .subtitle(format!("{} 个节点 · {}更新 · {}到期", p.nodes, p.updated, p.expires))
                .build();
            row.add_prefix(&ui::icon("folder-download-symbolic"));
            row.add_suffix(&crate::pages::profiles::quota(p));
            let refresh = gtk::Button::builder()
                .icon_name("view-refresh-symbolic")
                .tooltip_text("立即更新")
                .valign(gtk::Align::Center)
                .css_classes(["flat"])
                .build();
            row.add_suffix(&refresh);
            g.add(&row);
        }
    });
    g
}
