//! Subscriptions and local configs. Exactly one is in use.

use adw::prelude::*;

use crate::app::App;
use crate::model::Profile;
use crate::ui::{self, label, vbox};

/// "212 / 500 GB" over a thin bar; nothing for configs without a quota.
pub fn quota(p: &Profile) -> gtk::Widget {
    if p.total_gb <= 0.0 {
        return gtk::Box::new(gtk::Orientation::Vertical, 0).upcast();
    }
    let text = label(&format!("{:.0} / {:.0} GB", p.used_gb, p.total_gb), &["caption", "tnum", "dim-label"]);
    text.set_xalign(1.0);
    let bar =
        gtk::LevelBar::builder().min_value(0.0).max_value(1.0).value(p.used_gb / p.total_gb).width_request(120).build();
    bar.remove_offset_value(Some(gtk::LEVEL_BAR_OFFSET_LOW));
    bar.remove_offset_value(Some(gtk::LEVEL_BAR_OFFSET_HIGH));
    bar.remove_offset_value(Some(gtk::LEVEL_BAR_OFFSET_FULL));
    let b = vbox(6);
    b.set_valign(gtk::Align::Center);
    b.append(&text);
    b.append(&bar);
    b.upcast()
}

pub fn build(app: &App) -> adw::ToolbarView {
    let body = vbox(32);
    let list = ui::group("配置", Some("选中的那个正在使用。切换后立即生效，不用重启。"));
    let mut first: Option<gtk::CheckButton> = None;
    app.read(|s| {
        for p in &s.profiles {
            let sub = if p.total_gb > 0.0 {
                format!("{} 个节点 · {}更新 · {}到期", p.nodes, p.updated, p.expires)
            } else {
                format!("{} 个节点 · {}", p.nodes, p.updated)
            };
            let row = adw::ActionRow::builder().title(p.name).subtitle(sub).activatable(true).build();
            let radio = gtk::CheckButton::builder().active(p.active).valign(gtk::Align::Center).build();
            if let Some(f) = &first {
                radio.set_group(Some(f));
            } else {
                first = Some(radio.clone());
            }
            row.add_prefix(&radio);
            row.set_activatable_widget(Some(&radio));
            row.add_suffix(&quota(p));
            let refresh = gtk::Button::builder()
                .icon_name("view-refresh-symbolic")
                .tooltip_text("立即更新")
                .valign(gtk::Align::Center)
                .css_classes(["flat"])
                .build();
            row.add_suffix(&refresh);
            let edit = gtk::Button::builder()
                .icon_name("document-edit-symbolic")
                .tooltip_text("编辑")
                .valign(gtk::Align::Center)
                .css_classes(["flat"])
                .build();
            row.add_suffix(&edit);
            list.add(&row);
        }
    });
    body.append(&list);

    let update = ui::group("自动更新", None);
    let every = adw::ComboRow::builder()
        .title("更新间隔")
        .model(&gtk::StringList::new(&["每 6 小时", "每 12 小时", "每天", "从不"]))
        .selected(1)
        .build();
    update.add(&every);
    update.add(&adw::SwitchRow::builder().title("更新时经过代理").subtitle("订阅地址打不开时打开").build());
    body.append(&update);

    let hint = label("也可以把配置文件直接拖进窗口。", &["dim-label", "caption"]);
    hint.set_xalign(0.5);
    body.append(&hint);

    let (view, header, _) = ui::page("订阅", "", &ui::clamp(&body, 760));
    let add = adw::ButtonContent::builder().icon_name("list-add-symbolic").label("导入").build();
    let add = gtk::Button::builder().child(&add).action_name("win.import").build();
    add.add_css_class("suggested-action");
    header.pack_end(&add);
    view
}
