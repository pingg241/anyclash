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

pub fn build(_app: &App) -> adw::ToolbarView {
    let list = gtk::ListBox::new();
    list.add_css_class("boxed-list");
    list.set_selection_mode(gtk::SelectionMode::None);
    for (time, level, text) in LINES {
        let lv = label(level, &["log-level"]);
        lv.add_css_class(match *level {
            "ERR" => "error",
            "WRN" => "warning",
            "DBG" => "dim-label",
            _ => "accent",
        });
        let t = label(time, &["log-line", "dim-label"]);
        let msg = label(text, &["log-line"]);
        msg.set_wrap(true);
        msg.set_hexpand(true);
        msg.set_selectable(true);
        let line = hbox(14);
        line.set_margin_top(8);
        line.set_margin_bottom(8);
        line.set_margin_start(12);
        line.set_margin_end(12);
        line.append(&t);
        line.append(&lv);
        line.append(&msg);
        list.append(&line);
    }
    let (view, header, _) = ui::page("日志", "实时 · 信息及以上", &ui::clamp(&list, 980));
    let levels = gtk::DropDown::from_strings(&["全部级别", "信息及以上", "警告及以上", "只看错误"]);
    levels.set_selected(1);
    header.pack_end(&levels);
    let pause =
        gtk::ToggleButton::builder().icon_name("media-playback-pause-symbolic").tooltip_text("暂停滚动").build();
    header.pack_end(&pause);
    view
}
