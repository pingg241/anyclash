//! What the window shows. These types mirror the JSON the Zig core hands
//! over (`ac_state`), so swapping the demo data for the real core is a
//! change in one place.

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Rule,
    Global,
    Direct,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum GroupKind {
    Select,
    UrlTest,
    Fallback,
}

impl GroupKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Select => "手动选择",
            Self::UrlTest => "自动选最快",
            Self::Fallback => "故障转移",
        }
    }
}

#[derive(Clone)]
pub struct Node {
    pub name: String,
    pub region: &'static str,
    pub protocol: &'static str,
    pub udp: bool,
    pub ratio: f32,
    pub delay: Option<u32>,
    /// Another group used as a member, shown with its own pick.
    pub group: bool,
}

#[derive(Clone)]
pub struct Group {
    pub name: String,
    pub kind: GroupKind,
    pub now: String,
    pub nodes: Vec<Node>,
    /// Bytes this group carried today (from the core's per-connection stats).
    pub today: f64,
}

impl Group {
    pub fn current(&self) -> Option<&Node> {
        self.nodes.iter().find(|n| n.name == self.now)
    }
}

#[derive(Clone)]
pub enum Cond {
    Domain(String),
    Suffix(String),
    Keyword(String),
    RuleSet(String, u32),
    GeoIp(String),
    IpCidr(String),
    Process(String),
    All(Vec<Cond>),
    Network(String),
    Port(String),
    Final,
}

impl Cond {
    /// Enough of mihomo's matcher to answer "where does this host go".
    pub fn matches(&self, host: &str) -> bool {
        let host = host.trim().trim_end_matches('.').to_ascii_lowercase();
        match self {
            Self::Domain(v) => host == *v,
            Self::Suffix(v) => host == *v || host.ends_with(&format!(".{v}")),
            Self::Keyword(v) => host.contains(v.as_str()),
            Self::RuleSet(v, _) => demo_rule_set(v, &host),
            Self::Final => true,
            _ => false,
        }
    }
}

#[derive(Clone)]
pub struct Rule {
    pub cond: Cond,
    pub target: String,
    /// The user's own words about why the rule exists.
    pub note: Option<String>,
    /// Times matched today.
    pub hits: u32,
}

pub struct RuleSet {
    pub name: &'static str,
    pub behavior: &'static str,
    pub count: u32,
    pub updated: &'static str,
}

pub struct Profile {
    pub name: &'static str,
    pub used_gb: f64,
    pub total_gb: f64,
    pub expires: &'static str,
    pub updated: &'static str,
    pub nodes: u32,
    pub active: bool,
}

pub struct Conn {
    pub host: &'static str,
    pub process: &'static str,
    pub rule: &'static str,
    pub chain: &'static str,
    pub down: &'static str,
    pub up: &'static str,
    pub age: &'static str,
}

pub struct State {
    pub on: bool,
    pub mode: Mode,
    pub kernel: &'static str,
    /// Throughput right now, bytes per second.
    pub down: f64,
    pub up: f64,
    pub tun: bool,
    pub blocked_today: u32,
    pub system_proxy: bool,
    pub lan: bool,
    pub groups: Vec<Group>,
    pub rules: Vec<Rule>,
    /// Bumped when the rule list itself changes, so the rules page
    /// rebuilds only then and not on every traffic tick.
    pub rules_rev: u32,
    pub rule_sets: Vec<RuleSet>,
    pub profiles: Vec<Profile>,
    pub conns: Vec<Conn>,
}

impl State {
    pub fn group(&self, name: &str) -> Option<&Group> {
        self.groups.iter().find(|g| g.name == name)
    }

    /// Follows a group's pick through nested groups to the real node.
    pub fn resolve(&self, group: &str) -> Option<&Node> {
        let mut g = self.group(group)?;
        for _ in 0..8 {
            let n = g.current()?;
            if !n.group {
                return Some(n);
            }
            g = self.group(&n.name)?;
        }
        None
    }

    pub fn first_match(&self, host: &str) -> Option<(usize, &Rule)> {
        if host.trim().is_empty() {
            return None;
        }
        self.rules.iter().enumerate().find(|(_, r)| r.cond.matches(host))
    }
}

pub fn group_digits(n: u32) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn demo_rule_set(name: &str, host: &str) -> bool {
    let list: &[&str] = match name {
        "geosite:openai" => &["openai.com", "chatgpt.com", "oaistatic.com"],
        "geosite:anthropic" => &["claude.ai", "anthropic.com"],
        "geosite:netflix" => &["netflix.com", "nflxvideo.net"],
        "geosite:youtube" => &["youtube.com", "googlevideo.com", "ytimg.com"],
        "geosite:telegram" => &["telegram.org", "t.me"],
        "geosite:apple" => &["apple.com", "icloud.com", "mzstatic.com"],
        "geosite:cn" => &["baidu.com", "qq.com", "bilibili.com", "taobao.com", "zhihu.com", "163.com", "jd.com"],
        "geosite:category-ads-all" => &["doubleclick.net", "googlesyndication.com"],
        "geosite:github" => &["github.com", "githubusercontent.com", "github.io"],
        "geosite:google" => &["google.com", "gstatic.com", "googleapis.com"],
        "geosite:microsoft" => &["microsoft.com", "live.com", "office.com", "bing.com"],
        "geosite:spotify" => &["spotify.com", "scdn.co"],
        "geosite:disney" => &["disneyplus.com", "bamgrid.com"],
        "geosite:steam" => &["steampowered.com", "steamcontent.com", "steamcommunity.com"],
        _ => &[],
    };
    list.iter().any(|d| host == *d || host.ends_with(&format!(".{d}")))
}

pub fn node(name: &str, region: &'static str, protocol: &'static str, ratio: f32, delay: Option<u32>) -> Node {
    Node { name: name.into(), region, protocol, udp: protocol != "HTTP", ratio, delay, group: false }
}

pub fn member(name: &str) -> Node {
    Node { name: name.into(), region: "", protocol: "", udp: true, ratio: 1.0, delay: None, group: true }
}

fn airport() -> Vec<Node> {
    vec![
        node("香港 01", "HK", "Trojan", 1.0, Some(41)),
        node("香港 02", "HK", "Trojan", 1.0, Some(38)),
        node("香港 03", "HK", "Hysteria2", 1.0, Some(32)),
        node("香港 04 IPLC", "HK", "Shadowsocks", 2.0, Some(18)),
        node("香港 05", "HK", "VLESS", 1.0, None),
        node("日本 01", "JP", "Hysteria2", 1.0, Some(67)),
        node("日本 02", "JP", "Trojan", 1.0, Some(72)),
        node("日本 03 IPLC", "JP", "Shadowsocks", 2.0, Some(49)),
        node("新加坡 01", "SG", "VLESS", 1.0, Some(88)),
        node("新加坡 02", "SG", "Trojan", 1.0, Some(94)),
        node("台湾 01", "TW", "Hysteria2", 1.0, Some(58)),
        node("美国 01", "US", "VLESS", 1.0, Some(162)),
        node("美国 02", "US", "Hysteria2", 1.0, Some(171)),
        node("美国 03 原生", "US", "Trojan", 1.5, Some(214)),
        node("英国 01", "GB", "Trojan", 1.0, Some(238)),
        node("德国 01", "DE", "VLESS", 1.0, Some(391)),
    ]
}

pub fn demo() -> State {
    let all = airport();
    let pick = |names: &[&str]| -> Vec<Node> {
        all.iter().filter(|n| names.iter().any(|p| n.name.starts_with(p))).cloned().collect()
    };
    let mut main = vec![member("自动选择"), member("故障转移")];
    main.extend(all.iter().cloned());
    let mut direct = vec![node("DIRECT", "", "直连", 1.0, Some(4))];
    direct.push(member("节点选择"));

    let groups = vec![
        Group {
            name: "节点选择".into(), kind: GroupKind::Select, now: "香港 03".into(), nodes: main, today: 0.42e9
        },
        Group {
            name: "自动选择".into(),
            kind: GroupKind::UrlTest,
            now: "香港 04 IPLC".into(),
            nodes: all.clone(),
            today: 0.0,
        },
        Group {
            name: "故障转移".into(),
            kind: GroupKind::Fallback,
            now: "香港 01".into(),
            nodes: pick(&["香港 01", "日本 01", "新加坡 01"]),
            today: 0.0,
        },
        Group {
            name: "AI 服务".into(),
            kind: GroupKind::Select,
            now: "美国 02".into(),
            nodes: {
                let mut v = vec![member("节点选择")];
                v.extend(pick(&["美国", "日本", "新加坡", "台湾"]));
                v
            },
            today: 0.31e9,
        },
        Group {
            name: "流媒体".into(),
            kind: GroupKind::Select,
            now: "新加坡 01".into(),
            nodes: {
                let mut v = vec![member("节点选择")];
                v.extend(pick(&["香港", "台湾", "新加坡", "日本"]));
                v
            },
            today: 1.92e9,
        },
        Group {
            name: "电报".into(),
            kind: GroupKind::Select,
            now: "节点选择".into(),
            nodes: {
                let mut v = vec![member("节点选择")];
                v.extend(pick(&["新加坡", "香港"]));
                v
            },
            today: 0.06e9,
        },
        Group { name: "国内".into(), kind: GroupKind::Select, now: "DIRECT".into(), nodes: direct, today: 0.71e9 },
    ];

    let r = |cond: Cond, target: &str, note: Option<&str>| Rule {
        cond,
        target: target.into(),
        note: note.map(Into::into),
        hits: 0,
    };
    let set = |name: &str, n| Cond::RuleSet(name.into(), n);
    let hits = [1_284, 903, 212, 96, 14, 0, 388, 57, 41, 9, 73, 120, 2_210, 345, 18, 640];
    let mut rules = vec![
        r(set("geosite:category-ads-all", 64_210), "REJECT", Some("去广告")),
        r(
            Cond::All(vec![Cond::Network("UDP".into()), Cond::Port("443".into())]),
            "REJECT",
            Some("拦掉 QUIC，让浏览器改走 TCP，分流更准"),
        ),
        r(set("geosite:openai", 38), "AI 服务", None),
        r(set("geosite:anthropic", 12), "AI 服务", None),
        r(Cond::Suffix("gemini.google.com".into()), "AI 服务", None),
        r(set("geosite:netflix", 214), "流媒体", None),
        r(set("geosite:youtube", 196), "流媒体", None),
        r(set("geosite:telegram", 27), "电报", None),
        r(Cond::Process("steam".into()), "DIRECT", Some("游戏下载不走代理")),
        r(Cond::Keyword("tracker".into()), "DIRECT", Some("BT tracker")),
        r(Cond::Suffix("github.com".into()), "节点选择", None),
        r(set("geosite:apple", 1_043), "国内", None),
        r(set("geosite:cn", 112_384), "国内", None),
        r(Cond::GeoIp("CN".into()), "国内", None),
        r(Cond::IpCidr("192.168.0.0/16".into()), "DIRECT", Some("局域网")),
        r(Cond::Final, "节点选择", None),
    ];

    for (r, h) in rules.iter_mut().zip(hits) {
        r.hits = h;
    }

    let rule_sets = vec![
        RuleSet { name: "geosite:cn", behavior: "域名 · MRS 二进制", count: 112_384, updated: "2 小时前" },
        RuleSet {
            name: "geosite:category-ads-all", behavior: "域名 · MRS 二进制", count: 64_210, updated: "2 小时前"
        },
        RuleSet { name: "geosite:apple", behavior: "域名 · MRS 二进制", count: 1_043, updated: "2 小时前" },
        RuleSet { name: "geoip:cn", behavior: "IP 段 · MRS 二进制", count: 8_712, updated: "1 天前" },
    ];

    let profiles = vec![
        Profile {
            name: "Nexitally",
            used_gb: 212.0,
            total_gb: 500.0,
            expires: "2027 年 3 月 1 日",
            updated: "3 小时前",
            nodes: 48,
            active: true,
        },
        Profile {
            name: "备用 · 按量",
            used_gb: 31.4,
            total_gb: 100.0,
            expires: "",
            updated: "昨天",
            nodes: 12,
            active: false,
        },
        Profile {
            name: "自建 VPS",
            used_gb: 0.0,
            total_gb: 0.0,
            expires: "",
            updated: "本地文件",
            nodes: 3,
            active: false,
        },
    ];

    let c = |host, process, rule, chain, down, up, age| Conn { host, process, rule, chain, down, up, age };
    let conns = vec![
        c("chatgpt.com", "firefox", "规则集 geosite:openai", "AI 服务 › 美国 02", "1.2 MB", "84 KB", "4 分"),
        c(
            "rr3---sn-i3b7kn7s.googlevideo.com",
            "firefox",
            "规则集 geosite:youtube",
            "流媒体 › 新加坡 01",
            "214 MB",
            "1.9 MB",
            "12 分",
        ),
        c("api.github.com", "code", "域名以 github.com 结尾", "节点选择 › 香港 03", "38 KB", "12 KB", "8 秒"),
        c("www.bilibili.com", "firefox", "规则集 geosite:cn", "国内 › 直连", "6.4 MB", "220 KB", "2 分"),
        c(
            "149.154.167.51:443",
            "telegram-desktop",
            "规则集 geosite:telegram",
            "电报 › 节点选择 › 香港 03",
            "2.1 MB",
            "640 KB",
            "38 分",
        ),
        c("claude.ai", "firefox", "规则集 geosite:anthropic", "AI 服务 › 美国 02", "512 KB", "96 KB", "1 分"),
        c("cdn.steamcontent.com", "steam", "由 steam 发出", "直连", "1.8 GB", "3.1 MB", "21 分"),
        c("dns.google", "anyclash", "DNS", "节点选择 › 香港 03", "4 KB", "3 KB", "刚刚"),
    ];

    State {
        on: true,
        mode: Mode::Rule,
        kernel: "mihomo 1.19.12",
        down: 0.0,
        up: 0.0,
        tun: false,
        blocked_today: 1_284,
        system_proxy: true,
        lan: false,
        groups,
        rules,
        rules_rev: 0,
        rule_sets,
        profiles,
        conns,
    }
}
