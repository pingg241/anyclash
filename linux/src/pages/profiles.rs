//! Subscriptions and local configs. Exactly one is in use, so it gets the
//! top of the page with what people check most: how much is left, and when
//! it runs out. The others wait below, one click from being used.

use adw::prelude::*;

use crate::app::App;
use crate::model::{Profile, State};
use crate::ui::{self, hbox, label, vbox};

/// A thin bar for how much of the quota is used.
fn quota_bar(fraction: f64, height: i32) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::builder().content_height(height).hexpand(true).valign(gtk::Align::Center).build();
    area.set_draw_func(move |a, cr, w, h| {
        let (w, h) = (w as f64, h as f64);
        let r = h / 2.0;
        let pill = |width: f64| {
            cr.new_sub_path();
            cr.arc(r, r, r, std::f64::consts::FRAC_PI_2, 3.0 * std::f64::consts::FRAC_PI_2);
            cr.arc(width - r, r, r, -std::f64::consts::FRAC_PI_2, std::f64::consts::FRAC_PI_2);
            cr.close_path();
        };
        let c = a.color();
        cr.set_source_rgba(c.red() as f64, c.green() as f64, c.blue() as f64, 0.1);
        pill(w);
        let _ = cr.fill();
        // Past 90 % the bar turns amber: that is when people want to know.
        let (red, green, blue) = if fraction > 0.9 { (0.90, 0.60, 0.10) } else { (0.30, 0.37, 0.84) };
        cr.set_source_rgb(red, green, blue);
        pill((w * fraction.clamp(0.0, 1.0)).max(h));
        let _ = cr.fill();
    });
    area
}

fn gb(v: f64) -> String {
    if v < 10.0 {
        format!("{v:.1} GB")
    } else {
        format!("{v:.0} GB")
    }
}

pub fn build(app: &App) -> adw::ToolbarView {
    let body = vbox(40);
    let current = vbox(0);
    let others = vbox(0);
    body.append(&current);
    body.append(&others);

    let a = app.clone();
    let shown = std::cell::Cell::new(usize::MAX);
    app.watch(move |s| {
        let active = s.profiles.iter().position(|p| p.active).unwrap_or(0);
        if shown.get() == active {
            return;
        }
        shown.set(active);
        for b in [&current, &others] {
            while let Some(c) = b.first_child() {
                b.remove(&c);
            }
        }
        current.append(&in_use(&s.profiles[active]));
        if s.profiles.len() > 1 {
            others.append(&rest(&a, s, active));
        }
    });

    let update = ui::group("自动更新", None);
    let every = adw::ComboRow::builder()
        .title("更新间隔")
        .model(&gtk::StringList::new(&["每 6 小时", "每 12 小时", "每天", "从不"]))
        .selected(1)
        .build();
    update.add(&every);
    update.add(&adw::SwitchRow::builder().title("更新时经过代理").subtitle("订阅地址直连打不开时才需要").build());
    body.append(&update);

    let (view, header, _) = ui::page("订阅", "", &ui::clamp(&body, 820));
    let add = adw::ButtonContent::builder().icon_name("list-add-symbolic").label("导入").build();
    let add = gtk::Button::builder()
        .child(&add)
        .action_name("win.import")
        .tooltip_text("也可以直接把配置文件拖进窗口")
        .build();
    header.pack_end(&add);
    view
}

fn in_use(p: &Profile) -> gtk::Box {
    let b = vbox(4);
    b.append(&label("正在使用", &["smallcaps"]));
    let top = hbox(12);
    let name = label(p.name, &["now-name"]);
    name.set_hexpand(true);
    let refresh = adw::ButtonContent::builder().icon_name("view-refresh-symbolic").label("更新").build();
    let refresh = gtk::Button::builder().child(&refresh).css_classes(["flat"]).valign(gtk::Align::Center).build();
    let edit = gtk::Button::builder().label("编辑").css_classes(["flat"]).valign(gtk::Align::Center).build();
    top.append(&name);
    top.append(&refresh);
    top.append(&edit);
    b.append(&top);
    b.append(&label(&format!("{} 个节点 · {}更新", p.nodes, p.updated), &["now-meta"]));

    if p.total_gb > 0.0 {
        let used = p.used_gb / p.total_gb;
        let q = vbox(8);
        q.set_margin_top(22);
        let line = hbox(8);
        let left = label(&format!("已用 {}，还剩 {}", gb(p.used_gb), gb(p.total_gb - p.used_gb)), &["quota-text"]);
        left.set_hexpand(true);
        line.append(&left);
        if !p.expires.is_empty() {
            line.append(&label(&format!("{} 到期", p.expires), &["quiet", "small"]));
        }
        q.append(&line);
        q.append(&quota_bar(used, 6));
        b.append(&q);
    }
    b
}

fn rest(app: &App, s: &State, active: usize) -> gtk::Box {
    let section = vbox(0);
    let title = label("其他配置", &["section-title"]);
    title.set_margin_bottom(10);
    section.append(&title);

    let list = gtk::ListBox::new();
    list.add_css_class("plain");
    list.set_selection_mode(gtk::SelectionMode::None);
    for (i, p) in s.profiles.iter().enumerate().filter(|(i, _)| *i != active) {
        let line = hbox(14);
        let text = vbox(2);
        text.set_hexpand(true);
        text.append(&label(p.name, &["profile-name"]));
        let updated = if p.total_gb > 0.0 { format!("{}更新", p.updated) } else { p.updated.to_owned() };
        let meta = match p.expires {
            "" => format!("{} 个节点 · {updated}", p.nodes),
            e => format!("{} 个节点 · {updated} · {e}到期", p.nodes),
        };
        text.append(&label(&meta, &["quiet", "small"]));
        line.append(&text);
        if p.total_gb > 0.0 {
            let q = vbox(6);
            q.set_valign(gtk::Align::Center);
            let t = label(&format!("{} / {}", gb(p.used_gb), gb(p.total_gb)), &["quiet", "small", "tnum"]);
            t.set_xalign(1.0);
            q.append(&t);
            let bar = quota_bar(p.used_gb / p.total_gb, 4);
            bar.set_width_request(110);
            bar.set_hexpand(false);
            q.append(&bar);
            line.append(&q);
        }
        let use_it = gtk::Button::builder().label("使用").valign(gtk::Align::Center).build();
        let a = app.clone();
        use_it.connect_clicked(move |_| {
            a.update(|s| {
                for (j, p) in s.profiles.iter_mut().enumerate() {
                    p.active = j == i;
                }
            });
            a.toast("已切换，正在用新配置");
        });
        line.append(&use_it);
        let row = gtk::ListBoxRow::builder().child(&line).activatable(false).build();
        row.add_css_class("profile");
        list.append(&row);
    }
    section.append(&list);
    section
}
