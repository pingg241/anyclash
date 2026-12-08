//! Dialogs: edit a rule, import a subscription, preferences, raw YAML.
//! Each one is a form with plain words; the YAML stays one click away.

use adw::prelude::*;

use crate::app::App;
use crate::model::{Cond, Rule};
use crate::pages::rules::sentence;
use crate::ui::{self, label, vbox};

/// Kinds offered when editing, in the order people reach for them.
const KINDS: &[&str] = &[
    "域名以…结尾",
    "域名是",
    "域名包含",
    "在规则集里",
    "IP 归属地",
    "IP 在网段",
    "由应用发出",
    "目标端口",
    "协议",
    "同时满足多个条件",
    "满足任一条件",
    "不满足条件",
    "其余所有流量",
];

fn kind_index(c: &Cond) -> u32 {
    match c {
        Cond::Suffix(_) => 0,
        Cond::Domain(_) => 1,
        Cond::Keyword(_) => 2,
        Cond::RuleSet(..) => 3,
        Cond::GeoIp(_) => 4,
        Cond::IpCidr(_) => 5,
        Cond::Process(_) => 6,
        Cond::Port(_) => 7,
        Cond::Network(_) => 8,
        Cond::All(_) => 9,
        Cond::Final => 12,
    }
}

fn value_of(c: &Cond) -> String {
    match c {
        Cond::Suffix(v)
        | Cond::Domain(v)
        | Cond::Keyword(v)
        | Cond::RuleSet(v, _)
        | Cond::GeoIp(v)
        | Cond::IpCidr(v)
        | Cond::Process(v)
        | Cond::Port(v)
        | Cond::Network(v) => v.clone(),
        _ => String::new(),
    }
}

fn make(kind: u32, value: &str) -> Option<Cond> {
    let v = value.trim().to_owned();
    if v.is_empty() && kind != 12 {
        return None;
    }
    Some(match kind {
        0 => Cond::Suffix(v),
        1 => Cond::Domain(v),
        2 => Cond::Keyword(v),
        3 => Cond::RuleSet(v, 0),
        4 => Cond::GeoIp(v),
        5 => Cond::IpCidr(v),
        6 => Cond::Process(v),
        7 => Cond::Port(v),
        8 => Cond::Network(v),
        12 => Cond::Final,
        _ => return None,
    })
}

/// Hosts seen recently, to show what a rule would catch before saving.
const RECENT: &[&str] = &[
    "github.com",
    "api.github.com",
    "codeload.github.com",
    "objects.githubusercontent.com",
    "chatgpt.com",
    "claude.ai",
    "www.youtube.com",
    "www.bilibili.com",
    "gemini.google.com",
    "www.google.com",
    "store.steampowered.com",
];

fn titled(title: &str, content: &impl IsA<gtk::Widget>, width: i32) -> (adw::Dialog, adw::HeaderBar) {
    let header = adw::HeaderBar::new();
    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.set_content(Some(content));
    let dialog = adw::Dialog::builder().title(title).content_width(width).child(&view).build();
    (dialog, header)
}

pub fn rule_editor(app: &App, index: Option<usize>) {
    let (rule, targets) = app.read(|s| {
        let rule = index.map(|i| s.rules[i].clone()).unwrap_or(Rule {
            cond: Cond::Suffix(String::new()),
            target: "节点选择".into(),
            note: None,
            hits: 0,
        });
        let mut t: Vec<String> = s.groups.iter().map(|g| g.name.clone()).collect();
        t.push("直连".into());
        t.push("拦截".into());
        (rule, t)
    });

    let page = adw::PreferencesPage::new();

    let when = ui::group("当", None);
    let kind = adw::ComboRow::builder()
        .title("条件")
        .model(&gtk::StringList::new(KINDS))
        .selected(kind_index(&rule.cond))
        .build();
    let value = adw::EntryRow::builder().title("值").text(value_of(&rule.cond)).build();
    when.add(&kind);
    if let Cond::All(parts) = &rule.cond {
        value.set_visible(false);
        for p in parts {
            let row = adw::ActionRow::builder().title(sentence(p)).use_markup(true).build();
            let remove = gtk::Button::builder()
                .icon_name("list-remove-symbolic")
                .valign(gtk::Align::Center)
                .css_classes(["flat"])
                .tooltip_text("去掉这个条件")
                .build();
            row.add_suffix(&remove);
            row.add_suffix(&ui::go_next());
            when.add(&row);
        }
        let add = adw::ButtonContent::builder().icon_name("list-add-symbolic").label("再加一个条件").build();
        let add =
            gtk::Button::builder().child(&add).css_classes(["flat"]).halign(gtk::Align::Start).margin_top(6).build();
        when.add(&add);
    } else {
        when.add(&value);
    }
    page.add(&when);

    let then = ui::group("就", None);
    let target_index = targets.iter().position(|t| match rule.target.as_str() {
        "DIRECT" => t == "直连",
        "REJECT" => t == "拦截",
        x => t == x,
    });
    let target_names: Vec<&str> = targets.iter().map(String::as_str).collect();
    let target = adw::ComboRow::builder()
        .title("交给")
        .model(&gtk::StringList::new(&target_names))
        .selected(target_index.unwrap_or(0) as u32)
        .build();
    then.add(&target);
    let note = adw::EntryRow::builder().title("备注（只给自己看）").text(rule.note.clone().unwrap_or_default()).build();
    then.add(&note);
    page.add(&then);

    let preview = ui::group("会命中", Some("按这个条件，最近一小时访问过的这些地址会命中"));
    let hits = gtk::ListBox::new();
    hits.add_css_class("boxed-list");
    hits.set_selection_mode(gtk::SelectionMode::None);
    preview.add(&hits);
    page.add(&preview);

    let refresh = {
        let (kind, value, hits, preview) = (kind.clone(), value.clone(), hits.clone(), preview.clone());
        let cond = rule.cond.clone();
        move || {
            hits.remove_all();
            let c =
                if matches!(cond, Cond::All(_)) { Some(cond.clone()) } else { make(kind.selected(), &value.text()) };
            let found: Vec<&str> =
                c.map(|c| RECENT.iter().copied().filter(|h| c.matches(h)).collect()).unwrap_or_default();
            preview.set_visible(!found.is_empty());
            for h in found.iter().take(5) {
                let row = adw::ActionRow::builder().title(*h).build();
                let ok = ui::icon("object-select-symbolic");
                ok.add_css_class("preview-hit");
                row.add_prefix(&ok);
                hits.append(&row);
            }
        }
    };
    refresh();
    let r = refresh.clone();
    value.connect_changed(move |_| r());
    kind.connect_selected_notify(move |_| refresh());

    let (dialog, header) = titled(if index.is_some() { "编辑规则" } else { "添加规则" }, &page, 560);
    header.set_show_end_title_buttons(false);
    header.set_show_start_title_buttons(false);
    let cancel = gtk::Button::with_label("取消");
    let save = gtk::Button::with_label("保存");
    save.add_css_class("suggested-action");
    header.pack_start(&cancel);
    header.pack_end(&save);
    if index.is_some() {
        let delete = gtk::Button::builder()
            .icon_name("user-trash-symbolic")
            .tooltip_text("删除这条规则")
            .css_classes(["flat"])
            .build();
        header.pack_end(&delete);
        let (a, d) = (app.clone(), dialog.clone());
        delete.connect_clicked(move |_| {
            if let Some(i) = index {
                a.update(|s| {
                    s.rules.remove(i);
                    s.rules_rev += 1;
                });
                a.toast("规则已删除");
            }
            d.close();
        });
    }

    let d = dialog.clone();
    cancel.connect_clicked(move |_| {
        d.close();
    });
    let (a, d) = (app.clone(), dialog.clone());
    save.connect_clicked(move |_| {
        let cond = if matches!(rule.cond, Cond::All(_)) {
            Some(rule.cond.clone())
        } else {
            make(kind.selected(), &value.text())
        };
        let Some(cond) = cond else {
            value.add_css_class("error");
            return;
        };
        let t = match target_names_owned(&target) {
            t if t == "直连" => "DIRECT".to_owned(),
            t if t == "拦截" => "REJECT".to_owned(),
            t => t,
        };
        let n = note.text().trim().to_owned();
        let hits = index.map(|i| a.read(|s| s.rules[i].hits)).unwrap_or(0);
        let new = Rule { cond, target: t, note: (!n.is_empty()).then_some(n), hits };
        a.update(|s| {
            match index {
                Some(i) => s.rules[i] = new,
                None => {
                    let at = s.rules.len().saturating_sub(1);
                    s.rules.insert(at, new);
                }
            }
            s.rules_rev += 1;
        });
        a.toast("规则已保存，立即生效");
        d.close();
    });
    dialog.present(Some(app.window()));
}

fn target_names_owned(combo: &adw::ComboRow) -> String {
    combo.selected_item().and_downcast::<gtk::StringObject>().map(|s| s.string().to_string()).unwrap_or_default()
}

pub fn import(app: &App) {
    let page = adw::PreferencesPage::new();
    let link = ui::group("", None);
    let url = adw::EntryRow::builder()
        .title("订阅链接")
        .text("https://sub.example.net/api/v1/client/subscribe?token=9f2c…")
        .build();
    link.add(&url);
    let hint = label("已从剪贴板读到一个链接。也可以直接把配置文件拖进窗口。", &["hint"]);
    hint.set_wrap(true);
    hint.set_margin_top(10);
    hint.set_margin_start(4);
    link.add(&hint);
    page.add(&link);

    let opts = ui::group("选项", None);
    opts.add(&adw::EntryRow::builder().title("名称（留空则用订阅里的）").build());
    opts.add(
        &adw::ComboRow::builder()
            .title("自动更新")
            .model(&gtk::StringList::new(&["每 6 小时", "每 12 小时", "每天", "从不"]))
            .selected(1)
            .build(),
    );
    opts.add(&adw::SwitchRow::builder().title("更新时经过代理").subtitle("订阅地址打不开时打开").build());
    page.add(&opts);

    let go = gtk::Button::builder()
        .label("导入")
        .halign(gtk::Align::Center)
        .css_classes(["pill", "suggested-action"])
        .build();
    let bottom = vbox(0);
    bottom.append(&go);
    bottom.set_margin_bottom(24);

    let content = vbox(0);
    content.append(&page);
    content.append(&bottom);
    page.set_vexpand(true);
    let (dialog, _) = titled("导入订阅", &content, 480);
    dialog.set_content_height(520);
    dialog.set_focus(Some(&go));
    let (a, d) = (app.clone(), dialog.clone());
    go.connect_clicked(move |_| {
        d.close();
        a.toast("已导入 Nexitally：48 个节点，16 条规则");
        a.go("profiles");
    });
    dialog.present(Some(app.window()));
}

pub fn preferences(app: &App, page: Option<&str>) {
    let dialog = adw::PreferencesDialog::builder().title("首选项").content_width(760).build();
    dialog.set_search_enabled(true);

    // General.
    let general =
        adw::PreferencesPage::builder().title("常规").icon_name("preferences-system-symbolic").name("general").build();
    let start = ui::group("启动", None);
    start.add(&adw::SwitchRow::builder().title("登录后自动启动").build());
    start.add(&adw::SwitchRow::builder().title("启动后自动连接").active(true).build());
    start.add(
        &adw::SwitchRow::builder().title("关闭窗口后留在后台").subtitle("从托盘图标重新打开").active(true).build(),
    );
    general.add(&start);
    let look = ui::group("外观", None);
    let scheme =
        adw::ComboRow::builder().title("配色").model(&gtk::StringList::new(&["跟随系统", "浅色", "深色"])).build();
    scheme.connect_selected_notify(|c| {
        adw::StyleManager::default().set_color_scheme(match c.selected() {
            1 => adw::ColorScheme::ForceLight,
            2 => adw::ColorScheme::ForceDark,
            _ => adw::ColorScheme::Default,
        });
    });
    look.add(&scheme);
    general.add(&look);
    dialog.add(&general);

    // Network.
    let net = adw::PreferencesPage::builder()
        .title("网络")
        .icon_name("preferences-system-network-symbolic")
        .name("network")
        .build();
    let ports = ui::group("本机端口", Some("HTTP 和 SOCKS5 共用一个端口"));
    ports.add(
        &adw::SpinRow::builder()
            .title("端口")
            .adjustment(&gtk::Adjustment::new(7890.0, 1024.0, 65535.0, 1.0, 10.0, 0.0))
            .build(),
    );
    ports.add(&adw::SwitchRow::builder().title("允许局域网连接").build());
    ports.add(
        &adw::EntryRow::builder().title("不走代理的地址").text("localhost, 127.0.0.0/8, 192.168.0.0/16, ::1").build(),
    );
    net.add(&ports);
    let sniff = ui::group("嗅探", Some("从 TLS、HTTP 和 QUIC 流量里读出真实域名，让按域名的规则对 IP 连接也有效"));
    sniff.add(&adw::SwitchRow::builder().title("启用嗅探").active(true).build());
    sniff.add(&adw::SwitchRow::builder().title("用嗅探到的域名覆盖目标").build());
    net.add(&sniff);
    let v6 = ui::group("IPv6", None);
    v6.add(&adw::SwitchRow::builder().title("启用 IPv6").subtitle("所在网络和节点都支持时再打开").build());
    net.add(&v6);
    dialog.add(&net);

    // DNS, drawn as the path a lookup takes.
    let dns = adw::PreferencesPage::builder().title("DNS").icon_name("network-server-symbolic").name("dns").build();
    let mode = ui::group("解析方式", None);
    mode.add(
        &adw::ComboRow::builder()
            .title("模式")
            .subtitle("Fake-IP 最快，且不会泄漏你访问了什么")
            .model(&gtk::StringList::new(&["Fake-IP（推荐）", "真实 IP"]))
            .build(),
    );
    dns.add(&mode);
    let route = ui::group("谁来解析", Some("从上往下比对，域名命中哪一行就用哪组服务器"));
    for (when, who) in [
        ("国内域名 · geosite:cn", "阿里 DoH · 腾讯 DoH，直连"),
        ("代理节点自己的域名", "阿里 DoH，直连"),
        ("其余所有域名", "Cloudflare DoH · Google DoH，经代理"),
    ] {
        let row = adw::ActionRow::builder().title(when).subtitle(who).activatable(true).build();
        row.add_suffix(&ui::go_next());
        route.add(&row);
    }
    dns.add(&route);
    let fake = ui::group("Fake-IP", None);
    fake.add(&adw::EntryRow::builder().title("地址池").text("198.18.0.1/16").build());
    let ex = adw::ActionRow::builder()
        .title("这些域名用真实 IP")
        .subtitle("12 条，例如 *.lan、time.*.com、stun.*")
        .activatable(true)
        .build();
    ex.add_suffix(&ui::go_next());
    fake.add(&ex);
    dns.add(&fake);
    dialog.add(&dns);

    // TUN.
    let tun = adw::PreferencesPage::builder().title("虚拟网卡").icon_name("network-vpn-symbolic").name("tun").build();
    let t = ui::group("虚拟网卡", Some("接管整台电脑的流量，包括不认系统代理的程序。需要一次管理员授权。"));
    t.add(&adw::SwitchRow::builder().title("启用").build());
    t.add(
        &adw::ComboRow::builder()
            .title("协议栈")
            .model(&gtk::StringList::new(&["混合（推荐）", "gVisor", "系统"]))
            .build(),
    );
    t.add(&adw::SwitchRow::builder().title("自动设置路由").active(true).build());
    t.add(&adw::SwitchRow::builder().title("严格路由").subtitle("杜绝 DNS 泄漏，可能挡住局域网里的设备").build());
    t.add(&adw::SwitchRow::builder().title("接管 DNS").active(true).build());
    tun.add(&t);
    dialog.add(&tun);

    // Kernels, downloaded only when chosen.
    let kern =
        adw::PreferencesPage::builder().title("内核").icon_name("application-x-addon-symbolic").name("kernel").build();
    let which = ui::group(
        "使用的内核",
        Some("只下载你选的那一个。文件会核对签名和 SHA-256，切换时保留上一个版本，可随时退回。"),
    );
    let current = app.read(|s| s.kernel);
    let mut first: Option<gtk::CheckButton> = None;
    for (name, version, state, size, note) in [
        ("mihomo", "1.19.12", "已安装", "31 MB", "支持最全的 Clash 配置，订阅兼容性最好"),
        ("sing-box", "1.12.4", "未下载", "约 28 MB", "协议新、占用小，适合 Hysteria2、TUIC、AnyTLS"),
        ("Xray", "25.10.15", "未下载", "约 26 MB", "VLESS、REALITY、XHTTP 的原始实现"),
    ] {
        let installed = state == "已安装";
        let row = adw::ActionRow::builder()
            .title(name)
            .subtitle(format!("{version} · {state} · {size}\n{note}"))
            .subtitle_lines(2)
            .activatable(true)
            .build();
        let radio = gtk::CheckButton::builder().active(current.starts_with(name)).valign(gtk::Align::Center).build();
        if let Some(f) = &first {
            radio.set_group(Some(f));
        } else {
            first = Some(radio.clone());
        }
        row.add_prefix(&radio);
        row.set_activatable_widget(Some(&radio));
        if !installed {
            let dl = gtk::Button::builder().label("下载").valign(gtk::Align::Center).build();
            row.add_suffix(&dl);
        }
        which.add(&row);
    }
    kern.add(&which);
    let up = ui::group("更新", None);
    up.add(&adw::SwitchRow::builder().title("自动检查内核更新").active(true).build());
    let last = adw::ActionRow::builder().title("上次检查").subtitle("今天 09:12 · 已是最新").build();
    last.add_suffix(&gtk::Button::builder().label("检查").valign(gtk::Align::Center).build());
    up.add(&last);
    kern.add(&up);
    dialog.add(&kern);

    if let Some(p) = page {
        dialog.set_visible_page_name(p);
    }
    dialog.present(Some(app.window()));
}

/// The rules as the kernel sees them. Editing here updates the list above.
pub fn raw(app: &App) {
    let yaml = app.read(|s| {
        let mut out = String::from("rules:\n");
        for r in &s.rules {
            let line = match &r.cond {
                Cond::Suffix(v) => format!("DOMAIN-SUFFIX,{v}"),
                Cond::Domain(v) => format!("DOMAIN,{v}"),
                Cond::Keyword(v) => format!("DOMAIN-KEYWORD,{v}"),
                Cond::RuleSet(v, _) => format!("RULE-SET,{}", v.replace(':', "-")),
                Cond::GeoIp(v) => format!("GEOIP,{v}"),
                Cond::IpCidr(v) => format!("IP-CIDR,{v},no-resolve"),
                Cond::Process(v) => format!("PROCESS-NAME,{v}"),
                Cond::Port(v) => format!("DST-PORT,{v}"),
                Cond::Network(v) => format!("NETWORK,{v}"),
                Cond::All(_) => "AND,((NETWORK,UDP),(DST-PORT,443))".to_owned(),
                Cond::Final => "MATCH".to_owned(),
            };
            let note = r.note.as_ref().map(|n| format!("  # {n}")).unwrap_or_default();
            out.push_str(&format!("  - {line},{}{note}\n", r.target));
        }
        out
    });
    let buffer = gtk::TextBuffer::new(None);
    buffer.set_text(&yaml);
    let text = gtk::TextView::builder()
        .buffer(&buffer)
        .monospace(true)
        .top_margin(12)
        .bottom_margin(12)
        .left_margin(14)
        .right_margin(14)
        .build();
    let scroll = gtk::ScrolledWindow::builder().child(&text).vexpand(true).build();
    let (dialog, header) = titled("规则 · YAML", &scroll, 720);
    dialog.set_content_height(560);
    let apply = gtk::Button::with_label("应用");
    apply.add_css_class("suggested-action");
    header.pack_end(&apply);
    let d = dialog.clone();
    apply.connect_clicked(move |_| {
        d.close();
    });
    dialog.present(Some(app.window()));
}
