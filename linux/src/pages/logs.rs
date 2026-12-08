//! The kernel's log, coloured by level, newest at the bottom.

use adw::prelude::*;

use crate::app::App;
use crate::ui::{self, hbox, label};

const LINES: &[(&str, &str, &str)] = &[
    ("09:12:04", "INF", "mihomo 1.19.12 已启动，配置 Nexitally（48 个节点，16 条规则）"),
    ("09:12:04", "INF", "混合端口监听 127.0.0.1:7890"),
    ("09:12:05", "INF", "规则集 geosite:cn 已加载：112,384 条，用时 41 ms"),
    ("09:12:05", "INF", "DNS 就绪：Fake-IP 198.18.0.1/16，国内走阿里 DoH，其余走 Cloudflare DoH"),
    ("09:14:31", "WRN", "香港 05 测速超时（5000 ms），自动选择已跳过"),
    ("09:20:17", "INF", "[TCP] chatgpt.com:443 → AI 服务 › 美国 02，规则集 geosite:openai"),
    ("09:20:18", "INF", "[UDP] chatgpt.com:443 被拦截，规则 2：协议 UDP 且端口 443"),
    ("09:21:02", "INF", "[TCP] api.github.com:443 → 节点选择 › 香港 03"),
    ("09:23:40", "ERR", "德国 01 连接失败：TLS 握手超时"),
    ("09:23:40", "INF", "故障转移：香港 01 可用，继续使用"),
    ("09:31:55", "INF", "订阅 Nexitally 已更新：节点 48 → 48，已用 212 GB / 500 GB"),
    ("09:40:12", "DBG", "DNS 缓存命中 www.bilibili.com → 国内 › 直连"),
];

fn rank(level: &str) -> u32 {
    match level {
        "DBG" => 0,
        "INF" => 1,
        "WRN" => 2,
        _ => 3,
    }
}

pub fn build(_app: &App) -> adw::ToolbarView {
    let list = gtk::ListBox::new();
    list.add_css_class("plain");
    list.add_css_class("log");
    list.set_selection_mode(gtk::SelectionMode::None);
    for (time, level, text) in LINES {
        // Only levels that ask for attention are spelled out; an ordinary
        // line needs no badge, which keeps the warnings easy to spot.
        let (word, class) = match *level {
            "ERR" => ("错误", "error"),
            "WRN" => ("警告", "warning"),
            "DBG" => ("调试", "faint"),
            _ => ("", ""),
        };
        let lv = label(word, &["log-level"]);
        if !class.is_empty() {
            lv.add_css_class(class);
        }
        let t = label(time, &["log-time"]);
        let msg = label(text, &["log-text"]);
        if *level == "DBG" {
            msg.add_css_class("quiet");
        }
        msg.set_wrap(true);
        msg.set_hexpand(true);
        msg.set_selectable(true);
        for l in [&t, &lv, &msg] {
            l.set_valign(gtk::Align::BaselineFill);
        }
        let line = hbox(16);
        line.append(&t);
        line.append(&lv);
        line.append(&msg);
        let row = gtk::ListBoxRow::builder().child(&line).activatable(false).build();
        row.set_widget_name(level);
        list.append(&row);
    }
    let (view, header, title) = ui::page("日志", "实时 · 信息及以上", &ui::clamp(&list, 900));
    let levels = gtk::DropDown::from_strings(&["全部级别", "信息及以上", "警告及以上", "只看错误"]);
    levels.set_selected(1);
    let names = ["全部级别", "信息及以上", "警告及以上", "只看错误"];
    let filter = move |d: &gtk::DropDown| {
        let min = d.selected();
        let mut i = 0;
        while let Some(row) = list.row_at_index(i) {
            row.set_visible(rank(&row.widget_name()) >= min);
            i += 1;
        }
        title.set_subtitle(&format!("实时 · {}", names[min as usize]));
    };
    filter(&levels);
    levels.connect_selected_notify(filter);
    header.pack_end(&levels);
    let pause =
        gtk::ToggleButton::builder().icon_name("media-playback-pause-symbolic").tooltip_text("暂停滚动").build();
    header.pack_end(&pause);
    view
}
