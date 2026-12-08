//! A subscription the size people actually have: 225 nodes in 18 regions
//! and 26 groups, the way ACL4SSR-style templates lay them out. The
//! structure has to hold up against this, not against a dozen nodes.

use crate::model::{self, member, node, Cond, Group, GroupKind, Node, Rule, State};

/// Regions in the order a subscription usually lists them, with how many
/// nodes each has and a typical latency from mainland China.
const REGIONS: [(&str, &str, u32, u32); 18] = [
    ("HK", "香港", 46, 30),
    ("JP", "日本", 38, 58),
    ("TW", "台湾", 22, 52),
    ("SG", "新加坡", 30, 82),
    ("US", "美国", 41, 160),
    ("KR", "韩国", 12, 68),
    ("GB", "英国", 6, 228),
    ("DE", "德国", 5, 246),
    ("FR", "法国", 3, 252),
    ("NL", "荷兰", 3, 240),
    ("CA", "加拿大", 3, 190),
    ("AU", "澳大利亚", 3, 170),
    ("MY", "马来西亚", 3, 96),
    ("TH", "泰国", 2, 104),
    ("IN", "印度", 2, 150),
    ("TR", "土耳其", 2, 260),
    ("AR", "阿根廷", 2, 320),
    ("RU", "俄罗斯", 2, 210),
];

/// Regions with their own group; the rest share 其他地区.
pub const MAIN_REGIONS: [&str; 6] = ["HK", "JP", "TW", "SG", "US", "KR"];

pub fn region_name(code: &str) -> &'static str {
    REGIONS.iter().find(|r| r.0 == code).map(|r| r.1).unwrap_or("其他")
}

/// Region order for display.
pub fn region_rank(code: &str) -> usize {
    REGIONS.iter().position(|r| r.0 == code).unwrap_or(REGIONS.len())
}

fn hash(i: u32) -> u32 {
    let mut x = i.wrapping_mul(2_654_435_761);
    x ^= x >> 13;
    x = x.wrapping_mul(0x5bd1_e995);
    x ^ (x >> 15)
}

fn nodes() -> Vec<Node> {
    const PROTOCOLS: [&str; 5] = ["Hysteria2", "Trojan", "VLESS", "Shadowsocks", "TUIC"];
    let mut out = Vec::new();
    let mut k = 0;
    for (code, name, count, base) in REGIONS {
        for i in 1..=count {
            k += 1;
            let h = hash(k);
            let (suffix, ratio, speed) = match () {
                _ if i % 7 == 3 => (" IPLC", 2.0, 0.55),
                _ if code == "US" && i % 9 == 4 => (" 原生", 1.5, 1.05),
                _ if code == "JP" && i % 10 == 6 => (" 家宽", 1.5, 1.1),
                _ if i % 11 == 8 => (" 低倍率", 0.5, 1.3),
                _ => ("", 1.0, 1.0),
            };
            let delay = if h.is_multiple_of(17) {
                None
            } else {
                Some(((base as f64 * speed) * (0.85 + (h % 100) as f64 / 160.0)).round() as u32)
            };
            let protocol = if suffix == " IPLC" { "Shadowsocks" } else { PROTOCOLS[(h / 7) as usize % 5] };
            let mut n = node(&format!("{name} {i:02}{suffix}"), code, protocol, ratio, delay);
            n.udp = protocol != "Trojan" || !h.is_multiple_of(3);
            out.push(n);
        }
    }
    out
}

fn fastest(nodes: &[Node]) -> String {
    nodes.iter().filter(|n| n.delay.is_some()).min_by_key(|n| n.delay).map(|n| n.name.clone()).unwrap_or_default()
}

pub fn state() -> State {
    let all = nodes();
    let of = |codes: &[&str]| -> Vec<Node> { all.iter().filter(|n| codes.contains(&n.region)).cloned().collect() };
    let others: Vec<&str> = REGIONS.iter().map(|r| r.0).filter(|c| !MAIN_REGIONS.contains(c)).collect();
    let region_groups = ["香港节点", "日本节点", "台湾节点", "新加坡节点", "美国节点", "韩国节点", "其他地区"];
    let with = |front: &[&str], nodes: Vec<Node>| -> Vec<Node> {
        let mut v: Vec<Node> = front
            .iter()
            .map(|f| match *f {
                "DIRECT" => node("DIRECT", "", "直连", 1.0, Some(4)),
                "REJECT" => node("REJECT", "", "拦截", 1.0, None),
                g => member(g),
            })
            .collect();
        v.extend(nodes);
        v
    };
    let g = |name: &str, kind, now: &str, nodes: Vec<Node>, today: f64| Group {
        name: name.into(),
        kind,
        now: now.into(),
        nodes,
        today,
    };
    let mut everything = vec!["自动选择", "故障转移"];
    everything.extend(region_groups);
    let mut proxy_first = vec!["节点选择"];
    proxy_first.extend(region_groups);

    // YouTube sits on an ordinary Singapore node that answers.
    let sg = of(&["SG"]).into_iter().filter(|n| n.ratio == 1.0 && n.delay.is_some()).nth(3).unwrap().name;
    let mut groups = vec![
        g("节点选择", GroupKind::Select, "香港 10 IPLC", with(&everything, all.clone()), 0.46e9),
        g("YouTube", GroupKind::Select, &sg, with(&proxy_first, all.clone()), 1.92e9),
        g(
            "AI 服务",
            GroupKind::Select,
            "美国 12",
            with(&["美国节点", "日本节点", "新加坡节点", "台湾节点"], of(&["US", "JP", "SG", "TW"])),
            0.31e9,
        ),
        g("Netflix", GroupKind::Select, "新加坡节点", with(&proxy_first, of(&["HK", "TW", "SG", "JP", "US"])), 0.88e9),
        g("Disney+", GroupKind::Select, "节点选择", with(&proxy_first, of(&["HK", "TW", "SG", "JP", "US"])), 0.0),
        g("Spotify", GroupKind::Select, "节点选择", with(&proxy_first, all.clone()), 0.04e9),
        g("电报", GroupKind::Select, "节点选择", with(&proxy_first, of(&["SG", "HK"])), 0.06e9),
        g("GitHub", GroupKind::Select, "节点选择", with(&proxy_first, all.clone()), 0.12e9),
        g("谷歌", GroupKind::Select, "节点选择", with(&proxy_first, all.clone()), 0.09e9),
        g("微软", GroupKind::Select, "DIRECT", with(&["DIRECT", "节点选择"], Vec::new()), 0.21e9),
        g("苹果", GroupKind::Select, "DIRECT", with(&["DIRECT", "节点选择", "美国节点"], Vec::new()), 0.35e9),
        g(
            "游戏平台",
            GroupKind::Select,
            "DIRECT",
            with(&["DIRECT", "节点选择", "香港节点", "日本节点"], Vec::new()),
            2.6e9,
        ),
        g("哔哩哔哩港澳台", GroupKind::Select, "DIRECT", with(&["DIRECT", "香港节点", "台湾节点"], Vec::new()), 0.0),
        g("国外媒体", GroupKind::Select, "节点选择", with(&proxy_first, all.clone()), 0.02e9),
        g("国内", GroupKind::Select, "DIRECT", with(&["DIRECT", "节点选择"], Vec::new()), 0.71e9),
        g("广告拦截", GroupKind::Select, "REJECT", with(&["REJECT", "DIRECT"], Vec::new()), 0.0),
        g("漏网之鱼", GroupKind::Select, "节点选择", with(&["节点选择", "DIRECT"], Vec::new()), 0.18e9),
        g("自动选择", GroupKind::UrlTest, &fastest(&all), all.clone(), 0.0),
        g("故障转移", GroupKind::Fallback, "香港 01", of(&["HK"]).into_iter().take(4).collect(), 0.0),
    ];
    for (code, name) in MAIN_REGIONS.iter().zip(region_groups) {
        let n = of(&[code]);
        groups.push(g(name, GroupKind::UrlTest, &fastest(&n), n, 0.0));
    }
    groups.push(g("其他地区", GroupKind::Select, "英国 01", of(&others), 0.0));

    let r = |cond: Cond, target: &str, note: Option<&str>, hits: u32| Rule {
        cond,
        target: target.into(),
        note: note.map(Into::into),
        hits,
    };
    let set = |name: &str, n| Cond::RuleSet(name.into(), n);
    let rules = vec![
        r(set("geosite:category-ads-all", 64_210), "广告拦截", Some("去广告"), 1_284),
        r(
            Cond::All(vec![Cond::Network("UDP".into()), Cond::Port("443".into())]),
            "REJECT",
            Some("拦掉 QUIC，让浏览器改走 TCP，分流更准"),
            903,
        ),
        r(set("geosite:openai", 38), "AI 服务", None, 212),
        r(set("geosite:anthropic", 12), "AI 服务", None, 96),
        r(Cond::Suffix("gemini.google.com".into()), "AI 服务", None, 14),
        r(set("geosite:youtube", 196), "YouTube", None, 2_210),
        r(set("geosite:netflix", 214), "Netflix", None, 388),
        r(set("geosite:disney", 88), "Disney+", None, 0),
        r(set("geosite:spotify", 41), "Spotify", None, 57),
        r(set("geosite:telegram", 27), "电报", None, 41),
        r(set("geosite:github", 64), "GitHub", None, 73),
        r(set("geosite:google", 1_220), "谷歌", None, 120),
        r(Cond::Process("steam".into()), "游戏平台", Some("游戏下载不走代理"), 640),
        r(set("geosite:steam", 51), "游戏平台", None, 18),
        r(set("geosite:microsoft", 2_310), "微软", None, 345),
        r(set("geosite:apple", 1_043), "苹果", None, 512),
        r(Cond::Keyword("tracker".into()), "DIRECT", Some("BT tracker"), 9),
        r(set("geosite:cn", 112_384), "国内", None, 4_410),
        r(Cond::GeoIp("CN".into()), "国内", None, 1_022),
        r(Cond::IpCidr("192.168.0.0/16".into()), "DIRECT", Some("局域网"), 77),
        r(Cond::Final, "漏网之鱼", None, 160),
    ];

    let mut s = model::demo();
    s.groups = groups;
    s.rules = rules;
    s.profiles[0].nodes = all.len() as u32;
    s.down = sources().iter().map(|x| x.rate).sum();
    s.up = s.down * 0.11;
    s
}

/// What is using the network right now, grouped by site or app. The core
/// gives connections; the UI adds them up by host.
pub struct Src {
    pub host: &'static str,
    pub app: &'static str,
    pub process: &'static str,
    pub rate: f64,
    pub conns: u32,
}

pub fn sources() -> Vec<Src> {
    let s = |host, app, process, rate, conns| Src { host, app, process, rate, conns };
    vec![
        s("googlevideo.com", "Firefox", "firefox", 1.45e6, 6),
        s("cdn.steamcontent.com", "Steam", "steam", 0.62e6, 4),
        s("bilibili.com", "Firefox", "firefox", 0.38e6, 3),
        s("chatgpt.com", "Firefox", "firefox", 0.14e6, 2),
        s("api.telegram.org", "Telegram", "telegram-desktop", 0.064e6, 1),
        s("claude.ai", "Firefox", "firefox", 0.052e6, 1),
        s("api.github.com", "VS Code", "code", 0.036e6, 1),
        s("mail.google.com", "Thunderbird", "thunderbird", 0.011e6, 2),
        s("login.live.com", "Edge", "msedge", 0.004e6, 1),
    ]
}

/// The rule a connection from `process` to `host` hits.
pub fn rule_for<'a>(s: &'a State, host: &str, process: &str) -> Option<(usize, &'a Rule)> {
    s.rules.iter().enumerate().find(|(_, r)| match &r.cond {
        Cond::Process(p) => p == process,
        c => c.matches(host),
    })
}

/// Total connections open now, of which `sources` are the busiest.
pub const OPEN_CONNECTIONS: u32 = 31;
