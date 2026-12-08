//! The structure, phone first. One column says what matters now: is it
//! on, where each kind of traffic leaves from, what is using the network.
//! Tapping anything opens its detail. On a phone the detail slides over
//! the column; on a wide window it sits beside it, and the column stays.
//!
//! Nothing is organised by the core's API. There is no "proxies page" or
//! "rules page" to learn: groups appear where you choose an exit, rules
//! appear where you ask why a site goes somewhere, and the full lists are
//! one row away under 配置.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;

use crate::app::{App, Ctx};
use crate::model::{group_digits, Cond, GroupKind, Mode, Node, State};
use crate::sub::{self, region_name, Src, MAIN_REGIONS};
use crate::ui::{hbox, label, node_title, vbox};
use crate::{chart, dialogs, pages, widgets, window};

/// What the detail side shows.
#[derive(Clone)]
enum View {
    Group(String),
    Groups,
    Site(String),
    Node(String),
    Page(&'static str),
}

impl View {
    fn key(&self) -> String {
        match self {
            Self::Group(g) => format!("group:{g}"),
            Self::Groups => "groups".into(),
            Self::Site(h) => format!("site:{h}"),
            Self::Node(n) => format!("node:{n}"),
            Self::Page(p) => (*p).into(),
        }
    }

    fn parse(v: &str) -> Option<Self> {
        Some(match v.split_once(':') {
            Some(("group", g)) => Self::Group(g.into()),
            Some(("site", h)) => Self::Site(h.into()),
            Some(("node", n)) => Self::Node(n.into()),
            _ => match v {
                "groups" => Self::Groups,
                "rules" => Self::Page("rules"),
                "profiles" => Self::Page("profiles"),
                "logs" => Self::Page("logs"),
                "connections" => Self::Page("connections"),
                _ => return None,
            },
        })
    }
}

/// What a row in a list does when tapped.
type Then = Box<dyn Fn(&Nav)>;

#[derive(Clone)]
struct Nav {
    app: App,
    split: adw::NavigationSplitView,
    /// Rows in the column that open a view, so the open one can be marked.
    marks: Rc<RefCell<Vec<(String, gtk::Widget)>>>,
}

impl Nav {
    fn open(&self, v: View) {
        let page = match &v {
            View::Group(g) => group_page(self, g),
            View::Groups => groups_page(self),
            View::Site(h) => site_page(self, h),
            View::Node(n) => node_page(self, n),
            View::Page(tag) => pages::build(&self.app, tag),
        };
        self.split.set_content(Some(&page));
        self.split.set_show_content(true);
        let key = v.key();
        for (k, w) in self.marks.borrow().iter() {
            if *k == key {
                w.add_css_class("here");
            } else {
                w.remove_css_class("here");
            }
        }
    }

    fn mark(&self, v: &View, w: &impl IsA<gtk::Widget>) {
        self.marks.borrow_mut().push((v.key(), w.clone().upcast()));
    }
}

pub fn build(application: &adw::Application) -> (adw::ApplicationWindow, App) {
    let app = Ctx::new(sub::state());
    let (w, h) = std::env::var("ANYCLASH_SIZE")
        .ok()
        .and_then(|s| s.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))))
        .unwrap_or((1180, 780));
    let win = adw::ApplicationWindow::builder()
        .application(application)
        .title("anyclash")
        .default_width(w)
        .default_height(h)
        .width_request(360)
        .height_request(560)
        .build();
    let toast = adw::ToastOverlay::new();
    win.set_content(Some(&toast));
    app.set_window(&win, &toast);
    window::install_actions(&app, &win);

    let split = adw::NavigationSplitView::builder()
        .min_sidebar_width(340.0)
        .max_sidebar_width(400.0)
        .sidebar_width_fraction(0.36)
        .build();
    toast.set_child(Some(&split));
    let narrow = adw::Breakpoint::new(adw::BreakpointCondition::parse("max-width: 720sp").unwrap());
    narrow.add_setter(&split, "collapsed", Some(&true.to_value()));
    win.add_breakpoint(narrow);

    // Phone width: no window buttons. On a phone the app owns the screen
    // and buttons for minimising a window mean nothing there.
    // Only one breakpoint applies at a time, so this one collapses too.
    let phone = adw::Breakpoint::new(adw::BreakpointCondition::parse("max-width: 500sp").unwrap());
    phone.add_setter(&split, "collapsed", Some(&true.to_value()));
    if let Some(settings) = gtk::Settings::default() {
        let normal = settings.gtk_decoration_layout();
        let s = settings.clone();
        phone.connect_apply(move |_| s.set_gtk_decoration_layout(Some(":")));
        phone.connect_unapply(move |_| settings.set_gtk_decoration_layout(normal.as_deref()));
    }
    win.add_breakpoint(phone);

    // A highlighted row means "this is open beside you", which is only true
    // when the detail is beside the column.
    split.connect_collapsed_notify(|s| {
        if s.is_collapsed() {
            s.add_css_class("narrow");
        } else {
            s.remove_css_class("narrow");
        }
    });
    let nav = Nav { app: app.clone(), split: split.clone(), marks: Rc::default() };
    split.set_sidebar(Some(&home(&nav)));

    // Old pages link to each other by tag; send those here too.
    let n = nav.clone();
    app.set_navigator(move |tag| {
        if let Some(v) = View::parse(tag) {
            n.open(v);
        }
    });

    // Wide: the main group sits beside the column from the start.
    // Narrow: the column alone, until something is tapped.
    let first = std::env::var("ANYCLASH_VIEW").ok().and_then(|v| View::parse(&v));
    nav.open(first.clone().unwrap_or(View::Group("节点选择".into())));
    if first.is_none() {
        split.set_show_content(false);
    }
    // Nothing is focused until you reach for it, so no field opens with a ring.
    let w = win.clone();
    glib::idle_add_local_once(move || gtk::prelude::GtkWindowExt::set_focus(&w, None::<&gtk::Widget>));
    (win, app)
}

// ── Small pieces ─────────────────────────────────────────────────────

/// Latency as three bars and a number. Good, fair and poor differ by how
/// many bars are inked, so the list reads at a glance without traffic-light
/// colours; only poor takes the signal colour.
#[derive(Clone)]
struct Meter {
    root: gtk::Box,
    text: gtk::Label,
}

impl Meter {
    fn new(delay: Option<u32>) -> Self {
        let root = hbox(8);
        root.add_css_class("meter");
        let bars = hbox(2);
        bars.set_valign(gtk::Align::Center);
        bars.set_height_request(12);
        for (i, h) in [5, 8, 12].into_iter().enumerate() {
            let bar = gtk::Box::builder().width_request(3).height_request(h).valign(gtk::Align::End).build();
            bar.add_css_class("bar");
            bar.add_css_class(["b1", "b2", "b3"][i]);
            bars.append(&bar);
        }
        let text = label("", &["ms"]);
        text.set_xalign(1.0);
        text.set_width_request(50);
        root.append(&bars);
        root.append(&text);
        let m = Self { root, text };
        m.set(delay);
        m
    }

    fn set(&self, delay: Option<u32>) {
        let (text, q) = match delay {
            Some(d) => (format!("{d} ms"), if d <= 120 { "q3" } else if d <= 300 { "q2" } else { "q1" }),
            None => ("超时".to_owned(), "q0"),
        };
        self.text.set_text(&text);
        for c in ["q0", "q1", "q2", "q3"] {
            if c == q {
                self.root.add_css_class(c);
            } else {
                self.root.remove_css_class(c);
            }
        }
    }
}

fn plain_list() -> gtk::ListBox {
    let l = gtk::ListBox::new();
    l.add_css_class("plain");
    l.set_selection_mode(gtk::SelectionMode::None);
    l
}

/// A section title with an optional link on the right.
fn heading(title: &str, more: Option<(String, Box<dyn Fn()>)>) -> gtk::Box {
    let h = hbox(8);
    h.add_css_class("sec");
    let t = label(title, &["sec-title"]);
    t.set_hexpand(true);
    h.append(&t);
    if let Some((text, f)) = more {
        let inner = hbox(4);
        inner.append(&label(&text, &[]));
        inner.append(&gtk::Image::from_icon_name("go-next-symbolic"));
        let b = gtk::Button::builder().child(&inner).css_classes(["flat", "sec-more"]).valign(gtk::Align::Center).build();
        b.connect_clicked(move |_| f());
        h.append(&b);
    }
    h
}

fn chevron() -> gtk::Image {
    let i = gtk::Image::from_icon_name("go-next-symbolic");
    i.add_css_class("faint");
    i
}

/// What a group's pick reads as in one line.
fn pick_line(s: &State, g: &str) -> (String, Option<u32>, bool) {
    let Some(grp) = s.group(g) else { return (String::new(), None, false) };
    let exit = s.resolve(g);
    let delay = exit.filter(|n| n.name != "DIRECT" && n.name != "REJECT").map(|n| n.delay);
    (window::pick_text(s, g), delay.flatten(), delay.is_some() && grp.current().is_some())
}

/// One group as a row: name, what it uses, how fast that is.
fn group_row(nav: &Nav, name: &str) -> gtk::ListBoxRow {
    let line = hbox(10);
    let n = label(name, &["name"]);
    let pick = label("", &["pick"]);
    pick.set_hexpand(true);
    pick.set_xalign(1.0);
    pick.set_ellipsize(gtk::pango::EllipsizeMode::Start);
    let speed = Meter::new(None);
    line.append(&n);
    line.append(&pick);
    line.append(&speed.root);
    let row = gtk::ListBoxRow::builder().child(&line).build();
    row.add_css_class("hrow");
    let name = name.to_owned();
    nav.mark(&View::Group(name.clone()), &row);
    nav.app.watch(move |s| {
        let (text, delay, timed) = pick_line(s, &name);
        pick.set_text(&text);
        speed.root.set_visible(timed);
        speed.set(delay);
    });
    row
}

fn nav_row(title: &str, sub: &str) -> gtk::ListBoxRow {
    let line = hbox(10);
    let text = vbox(1);
    text.set_hexpand(true);
    text.append(&label(title, &["name"]));
    if !sub.is_empty() {
        let s = label(sub, &["sub"]);
        s.set_ellipsize(gtk::pango::EllipsizeMode::End);
        text.append(&s);
    }
    line.append(&text);
    line.append(&chevron());
    let row = gtk::ListBoxRow::builder().child(&line).build();
    row.add_css_class("hrow");
    row.add_css_class("two");
    row
}

/// Where a site's traffic ends up: the rule's target, then the node.
fn route_of(s: &State, host: &str, process: &str) -> (Option<usize>, String, String) {
    let Some((i, r)) = sub::rule_for(s, host, process) else { return (None, "直连".into(), "直连".into()) };
    let target = r.target.clone();
    let exit = match target.as_str() {
        "DIRECT" => "直连".into(),
        "REJECT" => "拦截".into(),
        g => window::exit_text(s, g),
    };
    (Some(i), target, exit)
}

fn rate_text(bps: f64) -> String {
    let (v, u) = chart::rate(bps);
    format!("{v} {u}")
}

// ── The column ───────────────────────────────────────────────────────

fn home(nav: &Nav) -> adw::NavigationPage {
    let body = vbox(0);
    body.add_css_class("home");

    body.append(&slab(nav));

    let search = gtk::SearchEntry::builder().placeholder_text("搜索网站、节点、分组或规则").build();
    search.add_css_class("omni");
    body.append(&search);

    let sections = vbox(0);
    let results = vbox(0);
    results.set_visible(false);
    body.append(&sections);
    body.append(&results);

    sections.append(&exits(nav));
    sections.append(&now(nav));
    sections.append(&settings(nav));

    {
        let (n, sec, res) = (nav.clone(), sections.clone(), results.clone());
        search.connect_search_changed(move |e| {
            let q = e.text().trim().to_lowercase();
            sec.set_visible(q.is_empty());
            res.set_visible(!q.is_empty());
            fill_results(&n, &res, &q);
        });
    }
    if let Ok(q) = std::env::var("ANYCLASH_QUERY") {
        search.set_text(&q);
    }

    let scroll = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).child(&body).build();
    let view = adw::ToolbarView::new();
    let header = adw::HeaderBar::new();
    header.set_show_title(false);
    let menu = gtk::gio::Menu::new();
    menu.append(Some("导入配置…"), Some("win.import"));
    menu.append(Some("编辑配置文件"), Some("win.raw"));
    menu.append(Some("首选项"), Some("win.preferences"));
    menu.append(Some("关于 anyclash"), Some("win.about"));
    header.pack_end(&gtk::MenuButton::builder().icon_name("open-menu-symbolic").menu_model(&menu).build());
    view.add_top_bar(&header);
    view.set_content(Some(&scroll));
    adw::NavigationPage::builder().title("anyclash").tag("home").child(&view).build()
}

/// The one heavy thing on the screen: whether it is on, where the main
/// group leaves from and how that exit is doing, and the mode. Tapping the
/// exit opens the main group.
fn slab(nav: &Nav) -> gtk::Box {
    let app = &nav.app;
    let slab = vbox(0);
    slab.add_css_class("slab");

    let top = hbox(10);
    let live = gtk::Box::builder().width_request(8).height_request(8).valign(gtk::Align::Center).build();
    live.add_css_class("live");
    let state = label("", &["slab-state"]);
    state.set_hexpand(true);
    state.set_ellipsize(gtk::pango::EllipsizeMode::End);
    let switch = gtk::Switch::builder().valign(gtk::Align::Center).tooltip_text("开关代理").build();
    top.append(&live);
    top.append(&state);
    top.append(&switch);
    slab.append(&top);

    let exit = vbox(4);
    let name = label("", &["slab-exit"]);
    name.set_ellipsize(gtk::pango::EllipsizeMode::End);
    let meta = label("", &["slab-meta"]);
    meta.set_ellipsize(gtk::pango::EllipsizeMode::End);
    exit.append(&name);
    exit.append(&meta);
    let open = gtk::Button::builder().child(&exit).css_classes(["flat", "slab-open"]).build();
    let n = nav.clone();
    open.connect_clicked(move |_| n.open(View::Group("节点选择".into())));
    slab.append(&open);

    let nums = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).homogeneous(true).build();
    nums.add_css_class("slab-nums");
    let stat = |cap: &str| {
        let v = vbox(0);
        let value = label("", &["num"]);
        value.set_ellipsize(gtk::pango::EllipsizeMode::End);
        v.append(&value);
        v.append(&label(cap, &["cap"]));
        nums.append(&v);
        value
    };
    let (delay, down, up) = (stat("延迟"), stat("下载"), stat("上传"));
    slab.append(&nums);

    let modes = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).homogeneous(true).build();
    modes.add_css_class("slab-modes");
    let mut first: Option<gtk::ToggleButton> = None;
    for (text, mode) in [("规则", Mode::Rule), ("全局", Mode::Global), ("直连", Mode::Direct)] {
        let b = gtk::ToggleButton::with_label(text);
        b.set_group(first.as_ref());
        first.get_or_insert(b.clone());
        let a = app.clone();
        b.connect_toggled(move |b| {
            if b.is_active() && a.read(|s| s.mode) != mode {
                a.update(|s| s.mode = mode);
            }
        });
        let w = b.clone();
        app.watch(move |s| w.set_active(s.mode == mode));
        modes.append(&b);
    }
    slab.append(&modes);

    let a = app.clone();
    switch.connect_state_set(move |_, on| {
        if a.read(|s| s.on) != on {
            a.update(|s| s.on = on);
        }
        glib::Propagation::Proceed
    });
    let sl = slab.clone();
    app.watch(move |s| {
        switch.set_active(s.on);
        if s.on {
            sl.remove_css_class("off");
        } else {
            sl.add_css_class("off");
        }
        state.set_text(if s.on { "已连接" } else { "未连接 · 流量直接走本机网络" });
        let exit = s.resolve("节点选择");
        name.set_text(exit.map(|e| node_title(&e.name)).unwrap_or("直连"));
        let mut parts = vec!["节点选择".to_owned()];
        if let Some(e) = exit.filter(|e| e.name != "DIRECT" && e.name != "REJECT") {
            parts.push(e.protocol.to_owned());
            if e.ratio != 1.0 {
                parts.push(format!("{} 倍流量", e.ratio));
            }
        }
        meta.set_text(&parts.join(" · "));
        let d = exit.and_then(|e| e.delay);
        delay.set_text(&if s.on { d.map(|d| format!("{d} ms")).unwrap_or("超时".into()) } else { "—".into() });
        down.set_text(&if s.on { rate_text(s.down) } else { "—".into() });
        up.set_text(&if s.on { rate_text(s.up) } else { "—".into() });
    });
    slab
}

/// The groups you choose an exit for, busiest first. Region groups and
/// automatic ones look after themselves and wait behind 全部.
fn exits(nav: &Nav) -> gtk::Box {
    let b = vbox(0);
    let (names, total) = nav.app.read(|s| {
        let mut v: Vec<_> = s.groups.iter().filter(|g| g.kind == GroupKind::Select && g.today > 0.0).collect();
        // The main group first, then by today's traffic.
        v.sort_by(|a, b| (b.name == "节点选择").cmp(&(a.name == "节点选择")).then(b.today.total_cmp(&a.today)));
        (v.iter().take(6).map(|g| g.name.clone()).collect::<Vec<_>>(), s.groups.len())
    });
    let n = nav.clone();
    b.append(&heading("出口", Some((format!("全部 {total} 个分组"), Box::new(move || n.open(View::Groups))))));
    let list = plain_list();
    for name in &names {
        list.append(&group_row(nav, name));
    }
    let n = nav.clone();
    list.connect_row_activated(move |_, row| n.open(View::Group(names[row.index() as usize].clone())));
    b.append(&list);
    b
}

/// What is using the network now: a share of traffic by exit, then the
/// busiest few sites. The full connection list is one row further.
fn now(nav: &Nav) -> gtk::Box {
    let b = vbox(0);
    let srcs = sub::sources();
    let n = nav.clone();
    b.append(&heading(
        "正在用网",
        Some((format!("{} 个连接", sub::OPEN_CONNECTIONS), Box::new(move || n.open(View::Page("connections"))))),
    ));

    let mut shares: Vec<(String, f64)> = Vec::new();
    nav.app.read(|s| {
        for x in &srcs {
            let exit = route_of(s, x.host, x.process).2;
            match shares.iter_mut().find(|(e, _)| *e == exit) {
                Some(e) => e.1 += x.rate,
                None => shares.push((exit, x.rate)),
            }
        }
    });
    shares.sort_by(|a, b| b.1.total_cmp(&a.1));
    let total: f64 = shares.iter().map(|s| s.1).sum();
    if shares.len() > 3 {
        let rest: f64 = shares[3..].iter().map(|s| s.1).sum();
        shares.truncate(3);
        shares.push(("其他".into(), rest));
    }
    let hue = |i: usize, name: &str| {
        if name == "直连" || name == "其他" {
            4
        } else {
            [0, 1, 2][i.min(2)]
        }
    };
    let parts: Vec<(f64, usize)> = shares.iter().enumerate().map(|(i, (e, v))| (*v, hue(i, e))).collect();
    let bar = widgets::share_bar(parts);
    bar.add_css_class("share");
    b.append(&bar);
    let legend = gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .column_spacing(14)
        .row_spacing(2)
        .max_children_per_line(4)
        .build();
    legend.add_css_class("legend");
    for (i, (e, v)) in shares.iter().enumerate() {
        let item = hbox(6);
        item.append(&widgets::swatch(hue(i, e)));
        item.append(&label(&format!("{e} {:.0}%", v / total * 100.0), &["small", "tnum"]));
        legend.append(&item);
    }
    b.append(&legend);

    let list = plain_list();
    let shown: Vec<&Src> = srcs.iter().take(4).collect();
    nav.app.read(|s| {
        for x in &shown {
            let (_, target, exit) = route_of(s, x.host, x.process);
            let line = hbox(10);
            let text = vbox(1);
            text.set_hexpand(true);
            let h = label(x.host, &["name"]);
            h.set_ellipsize(gtk::pango::EllipsizeMode::End);
            text.append(&h);
            let via = if target == "DIRECT" || exit == "直连" {
                format!("{} · {target} › 直连", x.app)
            } else {
                format!("{} · {target} › {exit}", x.app)
            };
            let v = label(&via, &["sub"]);
            v.set_ellipsize(gtk::pango::EllipsizeMode::End);
            text.append(&v);
            line.append(&text);
            line.append(&label(&rate_text(x.rate), &["rate-small"]));
            let row = gtk::ListBoxRow::builder().child(&line).build();
            row.add_css_class("hrow");
            row.add_css_class("two");
            nav.mark(&View::Site(x.host.into()), &row);
            list.append(&row);
        }
    });
    let hosts: Vec<&'static str> = shown.iter().map(|x| x.host).collect();
    let n = nav.clone();
    list.connect_row_activated(move |_, row| n.open(View::Site(hosts[row.index() as usize].into())));
    b.append(&list);
    let blocked = nav.app.read(|s| s.blocked_today);
    b.append(&label(&format!("今天拦了 {} 次广告和跟踪", group_digits(blocked)), &["foot"]));
    b
}

/// Everything you set up once and rarely touch.
fn settings(nav: &Nav) -> gtk::Box {
    let b = vbox(0);
    b.append(&heading("配置", None));
    let list = plain_list();
    let (profile, rules, sets, kernel) = nav.app.read(|s| {
        let p = s.profiles.iter().find(|p| p.active).unwrap();
        let sub = format!("{} 个节点 · 剩 {:.0} GB · {}到期", p.nodes, p.total_gb - p.used_gb, p.expires);
        (format!("订阅 · {}", p.name), sub, (s.rules.len(), s.rule_sets.len()), s.kernel)
    });
    let rows: Vec<(gtk::ListBoxRow, Then)> = vec![
        (nav_row(&profile, &rules), Box::new(|n| n.open(View::Page("profiles")))),
        (nav_row("规则", &format!("{} 条 · {} 个规则集", sets.0, sets.1)), Box::new(|n| n.open(View::Page("rules")))),
        (nav_row("日志", ""), Box::new(|n| n.open(View::Page("logs")))),
        (nav_row("内核", kernel), Box::new(|n| dialogs::preferences(&n.app, Some("kernel")))),
        (nav_row("DNS、TUN 和其他设置", ""), Box::new(|n| dialogs::preferences(&n.app, None))),
    ];
    let keys = ["profiles", "rules", "logs", "", ""];
    let mut acts = Vec::new();
    for ((row, f), k) in rows.into_iter().zip(keys) {
        if let Some(v) = View::parse(k) {
            nav.mark(&v, &row);
        }
        list.append(&row);
        acts.push(f);
    }
    let n = nav.clone();
    list.connect_row_activated(move |_, row| acts[row.index() as usize](&n));
    b.append(&list);
    b
}

// ── Search ───────────────────────────────────────────────────────────

fn fill_results(nav: &Nav, into: &gtk::Box, q: &str) {
    while let Some(c) = into.first_child() {
        into.remove(&c);
    }
    if q.is_empty() {
        return;
    }
    type Hit = (String, String, View);
    let mut sections: Vec<(String, Vec<Hit>)> = Vec::new();
    let mut rule_hits: Vec<(String, String, usize)> = Vec::new();
    nav.app.read(|s| {
        let mut sites: Vec<Hit> = Vec::new();
        for x in sub::sources() {
            if x.host.contains(q) || x.app.to_lowercase().contains(q) {
                let (_, t, e) = route_of(s, x.host, x.process);
                sites.push((x.host.into(), format!("正在访问 · {t} › {e}"), View::Site(x.host.into())));
            }
        }
        if q.contains('.') && !sites.iter().any(|h| h.0 == q) {
            let (_, t, e) = route_of(s, q, "");
            sites.push((format!("{q} 会走哪"), format!("还没访问过 · {} › {e}", node_title(&t)), View::Site(q.into())));
        }
        if !sites.is_empty() {
            sections.push(("网站".into(), sites));
        }

        let mut nodes: Vec<&Node> = Vec::new();
        if let Some(all) = s.group("自动选择") {
            nodes = all.nodes.iter().filter(|n| n.name.to_lowercase().contains(q)).collect();
        }
        if !nodes.is_empty() {
            let count = nodes.len();
            nodes.sort_by_key(|n| n.delay.unwrap_or(u32::MAX));
            let hits = nodes
                .iter()
                .take(5)
                .map(|n| {
                    let using: Vec<&str> =
                        s.groups.iter().filter(|g| g.now == n.name).map(|g| g.name.as_str()).collect();
                    let d = n.delay.map(|d| format!("{d} ms")).unwrap_or("超时".into());
                    let sub = if using.is_empty() { d } else { format!("{d} · {} 在用", using.join("、")) };
                    (n.name.clone(), sub, View::Node(n.name.clone()))
                })
                .collect();
            let title =
                if count > 5 { format!("节点 · 最快的 5 个，共 {count} 个") } else { "节点".into() };
            sections.push((title, hits));
        }

        let groups: Vec<Hit> = s
            .groups
            .iter()
            .filter(|g| g.name.to_lowercase().contains(q))
            .map(|g| (g.name.clone(), format!("现在用 {}", window::pick_text(s, &g.name)), View::Group(g.name.clone())))
            .collect();
        if !groups.is_empty() {
            sections.push(("分组".into(), groups));
        }

        for (i, r) in s.rules.iter().enumerate() {
            let text = plain(&r.cond);
            if text.to_lowercase().contains(q) || r.target.to_lowercase().contains(q) {
                rule_hits.push((format!("第 {} 条 · {text}", i + 1), format!("交给 {}", node_title(&r.target)), i));
            }
        }
    });

    if sections.is_empty() && rule_hits.is_empty() {
        into.append(&label(&format!("没有找到“{q}”"), &["foot"]));
        return;
    }
    for (title, hits) in sections {
        into.append(&heading(&title, None));
        let list = plain_list();
        let views: Vec<View> = hits.iter().map(|h| h.2.clone()).collect();
        for (t, sub, _) in hits {
            list.append(&two_line(&t, &sub));
        }
        let n = nav.clone();
        list.connect_row_activated(move |_, row| n.open(views[row.index() as usize].clone()));
        into.append(&list);
    }
    if !rule_hits.is_empty() {
        into.append(&heading("规则", None));
        let list = plain_list();
        let idx: Vec<usize> = rule_hits.iter().take(4).map(|r| r.2).collect();
        for (t, sub, _) in rule_hits.iter().take(4) {
            list.append(&two_line(t, sub));
        }
        let a = nav.app.clone();
        list.connect_row_activated(move |_, row| dialogs::rule_editor(&a, Some(idx[row.index() as usize])));
        into.append(&list);
    }
}

fn two_line(title: &str, sub: &str) -> gtk::ListBoxRow {
    let text = vbox(1);
    let t = label(title, &["name"]);
    t.set_ellipsize(gtk::pango::EllipsizeMode::End);
    text.append(&t);
    let s = label(sub, &["sub"]);
    s.set_ellipsize(gtk::pango::EllipsizeMode::End);
    text.append(&s);
    let row = gtk::ListBoxRow::builder().child(&text).build();
    row.add_css_class("hrow");
    row.add_css_class("two");
    row
}

fn plain(cond: &Cond) -> String {
    let markup = pages::rules::sentence(cond);
    gtk::pango::parse_markup(&markup, '\0').map(|(_, t, _)| t.to_string()).unwrap_or(markup)
}

// ── Detail pages ─────────────────────────────────────────────────────

fn detail(title: &str, subtitle: &str, body: &impl IsA<gtk::Widget>, end: Option<gtk::Widget>) -> adw::NavigationPage {
    let clamp = adw::Clamp::builder().maximum_size(680).tightening_threshold(520).child(body).build();
    let scroll = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).child(&clamp).build();
    let header = adw::HeaderBar::new();
    header.set_title_widget(Some(&adw::WindowTitle::new(title, subtitle)));
    if let Some(e) = end {
        header.pack_end(&e);
    }
    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.set_content(Some(&scroll));
    adw::NavigationPage::builder().title(title).child(&view).build()
}

/// Region filter on a group page: a main region's code, or everything else.
fn region_key(code: &str) -> &'static str {
    MAIN_REGIONS.iter().find(|r| **r == code).copied().unwrap_or("OTHER")
}

fn region_label(key: &str) -> &'static str {
    if key == "OTHER" {
        "其他地区"
    } else {
        region_name(key)
    }
}

#[derive(Default)]
struct Filter {
    query: String,
    region: Option<&'static str>,
}

enum Act {
    None,
    Pick(String),
    Region(&'static str),
}

/// Nodes you used in this group lately, newest first.
fn recent(s: &State, g: &str) -> Vec<String> {
    let Some(grp) = s.group(g) else { return Vec::new() };
    let mut out = vec![grp.now.clone()];
    for n in ["日本 03 IPLC", "美国 12", "香港 12"] {
        if out.len() < 3 && n != grp.now && grp.nodes.iter().any(|x| x.name == n) {
            out.push(n.into());
        }
    }
    out
}

/// A group, built to stay usable with hundreds of members: the current
/// pick on top, then what you used lately, then each region's fastest
/// three. A region chip or the search box narrows it to a full list.
fn group_page(nav: &Nav, name: &str) -> adw::NavigationPage {
    let app = &nav.app;
    let (kind, count, members) = app.read(|s| {
        let g = s.group(name).unwrap();
        (g.kind, g.nodes.iter().filter(|n| !n.group).count(), g.nodes.iter().filter(|n| n.group).count())
    });
    let body = vbox(0);
    body.add_css_class("detail");

    // What it uses now.
    let now_box = vbox(2);
    now_box.add_css_class("slab");
    now_box.add_css_class("small");
    let now_name = label("", &["now-name"]);
    now_name.set_ellipsize(gtk::pango::EllipsizeMode::End);
    let now_meta = label("", &["now-meta"]);
    now_meta.set_wrap(true);
    now_box.append(&label("现在用", &["slab-state"]));
    now_box.append(&now_name);
    now_box.append(&now_meta);
    body.append(&now_box);
    let refresh_now = {
        let (a, g, nn, nm) = (app.clone(), name.to_owned(), now_name.clone(), now_meta.clone());
        move || {
            a.read(|s| {
                let grp = s.group(&g).unwrap();
                let cur = grp.current();
                let exit = s.resolve(&g);
                nn.set_text(node_title(&grp.now));
                let mut parts = Vec::new();
                if cur.map(|c| c.group).unwrap_or(false) {
                    parts.push(format!("跟随这个分组，它现在用 {}", exit.map(|e| node_title(&e.name)).unwrap_or("")));
                }
                if let Some(e) = exit.filter(|e| e.name != "DIRECT" && e.name != "REJECT") {
                    parts.push(e.protocol.to_owned());
                    if e.ratio != 1.0 {
                        parts.push(format!("{} 倍流量", e.ratio));
                    }
                    parts.push(e.delay.map(|d| format!("{d} ms")).unwrap_or("超时".into()));
                }
                if grp.kind != GroupKind::Select {
                    parts.push(format!("{}，每 5 分钟重测一次", grp.kind.label()));
                }
                nm.set_text(&parts.join(" · "));
            })
        }
    };
    refresh_now();

    if count > 0 {
        let find = gtk::SearchEntry::builder().placeholder_text(format!("在 {count} 个节点里找")).build();
        find.add_css_class("find");
        body.append(&find);

        // Regions as chips, counted, in the order the subscription uses.
        let mut regions: Vec<(&'static str, usize)> = Vec::new();
        app.read(|s| {
            for n in s.group(name).unwrap().nodes.iter().filter(|n| !n.group) {
                let k = region_key(n.region);
                match regions.iter_mut().find(|r| r.0 == k) {
                    Some(r) => r.1 += 1,
                    None => regions.push((k, 1)),
                }
            }
        });
        regions.sort_by_key(|r| if r.0 == "OTHER" { 99 } else { sub::region_rank(r.0) });
        let chips = hbox(6);
        chips.add_css_class("chips");
        let all = gtk::ToggleButton::with_label("全部");
        chips.append(&all);
        let mut buttons: Vec<(&'static str, gtk::ToggleButton)> = Vec::new();
        if members > 0 {
            let b = gtk::ToggleButton::with_label(&format!("分组 {members}"));
            b.set_group(Some(&all));
            chips.append(&b);
            buttons.push(("GROUPS", b));
        }
        for (k, n) in &regions {
            let b = gtk::ToggleButton::with_label(&format!("{} {n}", region_label(k)));
            b.set_group(Some(&all));
            chips.append(&b);
            buttons.push((k, b));
        }
        all.set_active(true);
        let strip = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::External)
            .vscrollbar_policy(gtk::PolicyType::Never)
            .child(&chips)
            .build();
        strip.add_css_class("chip-strip");
        if regions.len() > 1 {
            body.append(&strip);
        }

        let list = plain_list();
        list.add_css_class("nodes");
        body.append(&list);
        let filter: Rc<RefCell<Filter>> = Rc::default();
        let acts: Rc<RefCell<Vec<Act>>> = Rc::default();
        let render = {
            let (a, g, l, f, ac) = (app.clone(), name.to_owned(), list.clone(), filter.clone(), acts.clone());
            Rc::new(move || {
                while let Some(c) = l.first_child() {
                    l.remove(&c);
                }
                *ac.borrow_mut() = a.read(|s| render_nodes(s, &g, &f.borrow(), &l));
            })
        };
        render();

        let (f, r) = (filter.clone(), render.clone());
        all.connect_toggled(move |b| {
            if b.is_active() {
                f.borrow_mut().region = None;
                r();
            }
        });
        for (k, b) in &buttons {
            let (f, r, k) = (filter.clone(), render.clone(), *k);
            b.connect_toggled(move |b| {
                if b.is_active() {
                    f.borrow_mut().region = Some(k);
                    r();
                }
            });
        }
        let (f, r) = (filter.clone(), render.clone());
        find.connect_search_changed(move |e| {
            f.borrow_mut().query = e.text().trim().to_lowercase();
            r();
        });

        let (a, g, ac, r, bt) = (app.clone(), name.to_owned(), acts.clone(), render.clone(), buttons.clone());
        let picked = kind == GroupKind::Select;
        list.connect_row_activated(move |_, row| {
            let act = match ac.borrow().get(row.index() as usize) {
                Some(Act::Pick(n)) if picked => Some(Act::Pick(n.clone())),
                Some(Act::Region(k)) => Some(Act::Region(k)),
                _ => None,
            };
            match act {
                Some(Act::Pick(n)) => {
                    a.update(|s| {
                        if let Some(x) = s.groups.iter_mut().find(|x| x.name == g) {
                            x.now = n.clone();
                        }
                    });
                    a.toast(&format!("{g} 改用 {}", node_title(&n)));
                    refresh_now();
                    r();
                }
                Some(Act::Region(k)) => {
                    if let Some((_, b)) = bt.iter().find(|(x, _)| *x == k) {
                        b.set_active(true);
                    }
                }
                _ => {}
            }
        });

        // Screenshot hooks.
        if let Ok(k) = std::env::var("ANYCLASH_REGION") {
            if let Some((_, b)) = buttons.iter().find(|(x, _)| *x == k) {
                b.set_active(true);
            }
        }
        if let Ok(q) = std::env::var("ANYCLASH_FIND") {
            find.set_text(&q);
        }
    } else {
        // Groups that only choose between other groups and direct.
        let list = plain_list();
        list.add_css_class("nodes");
        let acts = app.read(|s| render_nodes(s, name, &Filter::default(), &list));
        body.append(&list);
        let (a, g) = (app.clone(), name.to_owned());
        list.connect_row_activated(move |l, row| {
            if let Some(Act::Pick(n)) = acts.get(row.index() as usize) {
                let n = n.clone();
                a.update(|s| {
                    if let Some(x) = s.groups.iter_mut().find(|x| x.name == g) {
                        x.now = n.clone();
                    }
                });
                a.toast(&format!("{g} 改用 {}", node_title(&n)));
                refresh_now();
                while let Some(c) = l.first_child() {
                    l.remove(&c);
                }
                a.read(|s| render_nodes(s, &g, &Filter::default(), l));
            }
        });
    }

    let used_by = app.read(|s| s.rules.iter().filter(|r| r.target == name).count());
    if used_by > 0 {
        let n = label(&format!("{used_by} 条规则把流量交给 {name}。"), &["foot"]);
        body.append(&n);
    }

    let mut sub_parts = vec![kind.label().to_owned()];
    if count > 0 {
        sub_parts.push(format!("{count} 个节点"));
    }
    if members > 0 {
        sub_parts.push(format!("{members} 个分组"));
    }
    let test = gtk::Button::builder().icon_name("view-refresh-symbolic").tooltip_text("全部测速").build();
    let a = app.clone();
    test.connect_clicked(move |_| a.toast("正在测速…"));
    detail(name, &sub_parts.join(" · "), &body, Some(test.upcast()))
}

/// Fills `list` for the filter and returns what each row does.
fn render_nodes(s: &State, g: &str, f: &Filter, list: &gtk::ListBox) -> Vec<Act> {
    let grp = s.group(g).unwrap();
    let mut acts = Vec::new();
    let delay = |n: &Node| if n.group { s.resolve(&n.name).and_then(|x| x.delay) } else { n.delay };
    let head = |list: &gtk::ListBox, acts: &mut Vec<Act>, title: &str, aside: &str| {
        let h = hbox(8);
        let t = label(title, &["ghead"]);
        t.set_hexpand(true);
        h.append(&t);
        if !aside.is_empty() {
            h.append(&label(aside, &["ghead-aside"]));
        }
        let row = gtk::ListBoxRow::builder().child(&h).activatable(false).selectable(false).build();
        row.add_css_class("head");
        list.append(&row);
        acts.push(Act::None);
    };
    let add = |list: &gtk::ListBox, acts: &mut Vec<Act>, n: &Node| {
        list.append(&node_row(s, n, n.name == grp.now, delay(n)));
        acts.push(Act::Pick(n.name.clone()));
    };
    let by_delay = |v: &mut Vec<&Node>| v.sort_by_key(|n| delay(n).unwrap_or(u32::MAX));
    let nodes: Vec<&Node> = grp.nodes.iter().filter(|n| !n.group && n.name != "DIRECT" && n.name != "REJECT").collect();
    let others: Vec<&Node> = grp.nodes.iter().filter(|n| n.group || n.name == "DIRECT" || n.name == "REJECT").collect();

    if !f.query.is_empty() {
        let mut hits: Vec<&Node> = grp.nodes.iter().filter(|n| n.name.to_lowercase().contains(&f.query)).collect();
        by_delay(&mut hits);
        head(list, &mut acts, &format!("找到 {} 个", hits.len()), "按延迟");
        for n in hits {
            add(list, &mut acts, n);
        }
        return acts;
    }
    if f.region == Some("GROUPS") {
        head(list, &mut acts, &format!("分组和直连 · {} 个", others.len()), "跟着它们的选择走");
        for n in &others {
            add(list, &mut acts, n);
        }
        return acts;
    }
    if let Some(k) = f.region {
        let mut v: Vec<&Node> = nodes.iter().copied().filter(|n| region_key(n.region) == k).collect();
        by_delay(&mut v);
        head(list, &mut acts, &format!("{} · {} 个", region_label(k), v.len()), "按延迟");
        for n in v {
            add(list, &mut acts, n);
        }
        return acts;
    }

    if !nodes.is_empty() {
        head(list, &mut acts, "最近用过", "");
        for name in recent(s, g) {
            if let Some(n) = grp.nodes.iter().find(|n| n.name == name) {
                add(list, &mut acts, n);
            }
        }
    }
    if !others.is_empty() {
        head(list, &mut acts, if nodes.is_empty() { "可选" } else { "跟随其他分组" }, "");
        let show = if nodes.is_empty() || others.len() <= 3 { others.len() } else { 2 };
        for n in &others[..show] {
            add(list, &mut acts, n);
        }
        if show < others.len() {
            let more = label(&format!("看全部 {} 个分组", others.len()), &["more"]);
            let row = gtk::ListBoxRow::builder().child(&more).build();
            row.add_css_class("more");
            list.append(&row);
            acts.push(Act::Region("GROUPS"));
        }
    }
    let mut keys: Vec<&'static str> = Vec::new();
    for n in &nodes {
        let k = region_key(n.region);
        if !keys.contains(&k) {
            keys.push(k);
        }
    }
    keys.sort_by_key(|k| if *k == "OTHER" { 99 } else { sub::region_rank(k) });
    for k in keys {
        let mut v: Vec<&Node> = nodes.iter().copied().filter(|n| region_key(n.region) == k).collect();
        by_delay(&mut v);
        let best = v.first().and_then(|n| n.delay).map(|d| format!("最快 {d} ms")).unwrap_or_default();
        head(list, &mut acts, &format!("{} · {} 个", region_label(k), v.len()), &best);
        for n in v.iter().take(3) {
            add(list, &mut acts, n);
        }
        if v.len() > 3 {
            let more = label(&format!("看{}全部 {} 个", region_label(k), v.len()), &["more"]);
            let row = gtk::ListBoxRow::builder().child(&more).build();
            row.add_css_class("more");
            list.append(&row);
            acts.push(Act::Region(k));
        }
    }
    acts
}

fn node_row(s: &State, n: &Node, current: bool, delay: Option<u32>) -> gtk::ListBoxRow {
    let line = hbox(10);
    // The pick is marked by a short bar of signal colour at the edge.
    let mark = gtk::Box::builder().width_request(4).height_request(20).valign(gtk::Align::Center).build();
    mark.add_css_class("mark");
    line.append(&mark);
    let text = vbox(0);
    text.set_hexpand(true);
    text.set_valign(gtk::Align::Center);
    let name = label(node_title(&n.name), &["name"]);
    name.set_ellipsize(gtk::pango::EllipsizeMode::End);
    text.append(&name);
    line.append(&text);
    if n.group {
        let via = label(&window::exit_text(s, &n.name), &["pick"]);
        via.set_ellipsize(gtk::pango::EllipsizeMode::Start);
        line.append(&via);
    }
    if n.ratio != 1.0 {
        line.append(&label(&format!("×{}", n.ratio), &["tag"]));
    }
    if !n.group && !n.udp && n.name != "DIRECT" && n.name != "REJECT" {
        line.append(&label("无 UDP", &["tag"]));
    }
    if n.name != "DIRECT" && n.name != "REJECT" {
        line.append(&Meter::new(delay).root);
    }
    let row = gtk::ListBoxRow::builder().child(&line).build();
    row.add_css_class("node");
    if current {
        row.add_css_class("current");
    }
    row
}

/// Every group, sorted by what you do with it.
fn groups_page(nav: &Nav) -> adw::NavigationPage {
    let body = vbox(0);
    body.add_css_class("detail");
    let (mut hand, mut auto): (Vec<(String, f64)>, Vec<String>) = (Vec::new(), Vec::new());
    nav.app.read(|s| {
        for g in &s.groups {
            match g.kind {
                GroupKind::Select if !g.name.ends_with("地区") => hand.push((g.name.clone(), g.today)),
                _ => auto.push(g.name.clone()),
            }
        }
    });
    hand.sort_by(|a, b| b.1.total_cmp(&a.1));
    let total = hand.len() + auto.len();
    let lists: [(&str, &str, Vec<String>); 2] = [
        ("你来选的", "按今天的流量排", hand.into_iter().map(|h| h.0).collect()),
        ("自动的", "按地区或可用性自己挑节点", auto),
    ];
    for (title, note, names) in lists {
        let h = heading(title, None);
        h.append(&label(note, &["ghead-aside"]));
        body.append(&h);
        let list = plain_list();
        for n in &names {
            list.append(&group_row(nav, n));
        }
        let n = nav.clone();
        list.connect_row_activated(move |_, row| n.open(View::Group(names[row.index() as usize].clone())));
        body.append(&list);
    }
    detail("分组", &format!("{total} 个"), &body, None)
}

/// Why a site goes where it goes, and the two things you might change.
fn site_page(nav: &Nav, host: &str) -> adw::NavigationPage {
    let app = &nav.app;
    let srcs = sub::sources();
    let live = srcs.iter().find(|x| x.host == host);
    let body = vbox(0);
    body.add_css_class("detail");
    let (rule, target, exit, cond, kind, exit_meta) = app.read(|s| {
        let (rule, target, exit) = route_of(s, host, live.map(|x| x.process).unwrap_or(""));
        let cond = rule.map(|i| plain(&s.rules[i].cond)).unwrap_or_default();
        let kind = s.group(&target).map(|g| g.kind);
        let meta = s
            .group(&target)
            .and_then(|_| s.resolve(&target))
            .filter(|n| n.name != "DIRECT" && n.name != "REJECT")
            .map(|n| format!("{} · {}", n.protocol, n.delay.map(|d| format!("{d} ms")).unwrap_or("超时".into())))
            .unwrap_or_default();
        (rule, target, exit, cond, kind, meta)
    });

    let meta = match live {
        Some(x) => format!("{} · {} 个连接 · ↓ {}", x.app, x.conns, rate_text(x.rate)),
        None => "还没访问过，这是它会走的路".into(),
    };
    body.append(&label(&meta, &["now-meta", "lead"]));

    body.append(&heading("怎么走的", None));
    let mut stops = Vec::new();
    if let Some(i) = rule {
        stops.push((format!("命中第 {} 条规则", i + 1), cond, false));
    }
    match target.as_str() {
        "REJECT" => stops.push(("拦截".into(), "连接直接被拒绝".into(), true)),
        "DIRECT" => stops.push(("直连".into(), "不经过代理".into(), true)),
        t => {
            stops.push((format!("交给 {t}"), kind.map(|k| k.label()).unwrap_or("").into(), false));
            stops.push((if exit == "直连" { "直连出去".into() } else { format!("从 {exit} 出去") }, exit_meta, true));
        }
    }
    body.append(&path(&stops));

    body.append(&heading("想换个走法", None));
    let list = plain_list();
    let mut acts: Vec<Then> = Vec::new();
    if kind == Some(GroupKind::Select) {
        let others: Vec<&str> = srcs
            .iter()
            .filter(|x| x.host != host && app.read(|s| route_of(s, x.host, x.process).1) == target)
            .map(|x| x.host)
            .collect();
        let sub = if others.is_empty() {
            format!("{target} 里的网站会一起换")
        } else {
            format!("会一起换的还有 {}", others.join("、"))
        };
        list.append(&nav_row(&format!("换 {target} 的节点"), &sub));
        let t = target.clone();
        acts.push(Box::new(move |n| n.open(View::Group(t.clone()))));
    }
    list.append(&nav_row(&format!("只让 {host} 改走别处"), "加一条只管它的规则，放在前面"));
    acts.push(Box::new(|n| dialogs::rule_editor(&n.app, None)));
    if let Some(i) = rule {
        list.append(&nav_row(&format!("改第 {} 条规则", i + 1), "这条规则管的所有网站都会变"));
        acts.push(Box::new(move |n| dialogs::rule_editor(&n.app, Some(i))));
    }
    if let Some(x) = live {
        list.append(&nav_row(&format!("断开它的 {} 个连接", x.conns), ""));
        acts.push(Box::new(|n| n.app.toast("已断开")));
    }
    let n = nav.clone();
    list.connect_row_activated(move |_, row| acts[row.index() as usize](&n));
    body.append(&list);

    detail(host, live.map(|x| x.app).unwrap_or("预测"), &body, None)
}

/// The path as a vertical line of stops.
fn path(stops: &[(String, String, bool)]) -> gtk::Box {
    let b = vbox(0);
    b.add_css_class("vpath");
    for (i, (main, sub, strong)) in stops.iter().enumerate() {
        let row = hbox(12);
        let rail = vbox(0);
        rail.set_width_request(10);
        let dot = gtk::Box::builder().halign(gtk::Align::Center).build();
        dot.add_css_class("vdot");
        if *strong {
            dot.add_css_class("strong");
        }
        rail.append(&dot);
        if i + 1 < stops.len() {
            let line = gtk::Box::builder().vexpand(true).halign(gtk::Align::Center).build();
            line.add_css_class("vline");
            rail.append(&line);
        }
        let text = vbox(1);
        text.set_hexpand(true);
        text.set_margin_bottom(if i + 1 < stops.len() { 14 } else { 0 });
        let m = label(main, &["vmain"]);
        if *strong {
            m.add_css_class("strong");
        }
        m.set_wrap(true);
        text.append(&m);
        if !sub.is_empty() {
            let s = label(sub, &["sub"]);
            s.set_wrap(true);
            text.append(&s);
        }
        row.append(&rail);
        row.append(&text);
        b.append(&row);
    }
    b
}

/// One node: how it behaves, and the groups you can put it in.
fn node_page(nav: &Nav, name: &str) -> adw::NavigationPage {
    let app = &nav.app;
    let body = vbox(0);
    body.add_css_class("detail");
    let Some(node) = app.read(|s| s.groups.iter().flat_map(|g| g.nodes.iter()).find(|n| n.name == name).cloned())
    else {
        return detail(name, "", &body, None);
    };
    let top = hbox(16);
    let text = vbox(2);
    text.set_hexpand(true);
    text.append(&label(&node.delay.map(|d| format!("{d} ms")).unwrap_or("超时".into()), &["now-name"]));
    let mut facts = vec![node.protocol.to_owned()];
    if node.ratio != 1.0 {
        facts.push(format!("{} 倍流量", node.ratio));
    }
    facts.push(if node.udp { "支持 UDP".into() } else { "不支持 UDP".into() });
    let f = label(&facts.join(" · "), &["now-meta"]);
    f.set_wrap(true);
    text.append(&f);
    top.append(&text);
    let spark = widgets::sparkline(
        (0..14).map(|i| node.delay.unwrap_or(500) as f64 * (1.0 + ((i * 5 % 7) as f64 - 3.0) / 18.0)).collect(),
    );
    spark.set_content_width(110);
    top.append(&spark);
    top.add_css_class("now");
    body.append(&top);

    body.append(&heading("在这些分组里用它", None));
    let list = plain_list();
    let groups: Vec<(String, String, bool)> = app.read(|s| {
        s.groups
            .iter()
            .filter(|g| g.kind == GroupKind::Select && g.nodes.iter().any(|n| n.name == name))
            .map(|g| (g.name.clone(), window::pick_text(s, &g.name), g.now == name))
            .collect()
    });
    for (g, pick, on) in &groups {
        let line = hbox(10);
        let t = vbox(1);
        t.set_hexpand(true);
        t.append(&label(g, &["name"]));
        let p = label(&format!("现在用 {pick}"), &["sub"]);
        p.set_ellipsize(gtk::pango::EllipsizeMode::End);
        t.append(&p);
        line.append(&t);
        let b = gtk::Button::builder()
            .label(if *on { "正在用" } else { "用它" })
            .sensitive(!*on)
            .valign(gtk::Align::Center)
            .css_classes(["pill-small"])
            .build();
        let (a, gname, nname, p2) = (app.clone(), g.clone(), name.to_owned(), p.clone());
        b.connect_clicked(move |b| {
            a.update(|s| {
                if let Some(x) = s.groups.iter_mut().find(|x| x.name == gname) {
                    x.now = nname.clone();
                }
            });
            b.set_label("正在用");
            b.set_sensitive(false);
            p2.set_text(&format!("现在用 {nname}"));
            a.toast(&format!("{gname} 改用 {nname}"));
        });
        line.append(&b);
        let row = gtk::ListBoxRow::builder().child(&line).activatable(false).build();
        row.add_css_class("hrow");
        row.add_css_class("two");
        list.append(&row);
    }
    body.append(&list);
    detail(name, region_name(node.region), &body, None)
}

// ── Tray ─────────────────────────────────────────────────────────────

/// What the tray icon opens: on/off, mode, and a short list per group of
/// the nodes you'd actually switch to, so 225 nodes never show here.
pub fn tray(application: &adw::Application) -> (adw::ApplicationWindow, App) {
    let app = Ctx::new(sub::state());
    let win = adw::ApplicationWindow::builder()
        .application(application)
        .title("anyclash")
        .default_width(360)
        .default_height(600)
        .resizable(false)
        .build();
    let toast = adw::ToastOverlay::new();
    win.set_content(Some(&toast));
    app.set_window(&win, &toast);

    let b = vbox(12);
    b.add_css_class("tray");
    let top = hbox(10);
    let text = vbox(1);
    text.set_hexpand(true);
    let state = label("", &["power-state"]);
    let speed = label("", &["power-meta"]);
    text.append(&state);
    text.append(&speed);
    let switch = gtk::Switch::builder().valign(gtk::Align::Center).build();
    top.append(&text);
    top.append(&switch);
    b.append(&top);
    app.watch(move |s| {
        switch.set_active(s.on);
        state.set_text(if s.on { "已连接" } else { "未连接" });
        speed.set_text(&format!("↓ {}   ↑ {}", rate_text(s.down), rate_text(s.up)));
    });
    let (modes, buttons) = widgets::segmented(&["规则", "全局", "直连"]);
    for (bt, mode) in buttons.iter().zip([Mode::Rule, Mode::Global, Mode::Direct]) {
        let w = bt.clone();
        app.watch(move |s| w.set_active(s.mode == mode));
    }
    b.append(&modes);

    let expand = std::env::var("ANYCLASH_EXPAND").unwrap_or_default();
    let list = plain_list();
    app.read(|s| {
        let mut gs: Vec<_> = s.groups.iter().filter(|g| g.kind == GroupKind::Select && g.today > 0.0).collect();
        gs.sort_by(|a, b| (b.name == "节点选择").cmp(&(a.name == "节点选择")).then(b.today.total_cmp(&a.today)));
        // Groups that pick between real nodes; the direct-or-proxy ones
        // rarely change and stay in the window.
        for g in gs.into_iter().filter(|g| g.nodes.iter().any(|n| !n.region.is_empty())).take(4) {
            let col = vbox(2);
            col.set_valign(gtk::Align::Center);
            let line = hbox(8);
            line.append(&label(&g.name, &["name"]));
            let (text, delay, timed) = pick_line(s, &g.name);
            let p = label(&text, &["pick"]);
            p.set_hexpand(true);
            p.set_xalign(1.0);
            p.set_ellipsize(gtk::pango::EllipsizeMode::Start);
            line.append(&p);
            if timed {
                line.append(&Meter::new(delay).root);
            }
            col.append(&line);
            if g.name == expand {
                // Recent picks and each main region's fastest: the short list.
                let quick = plain_list();
                quick.add_css_class("nodes");
                let mut names = recent(s, &g.name);
                for code in MAIN_REGIONS {
                    if let Some(n) = g
                        .nodes
                        .iter()
                        .filter(|n| n.region == code && n.delay.is_some())
                        .min_by_key(|n| n.delay)
                        .filter(|n| !names.contains(&n.name))
                    {
                        names.push(n.name.clone());
                    }
                }
                for n in names.iter().filter_map(|x| g.nodes.iter().find(|n| n.name == *x)) {
                    quick.append(&node_row(s, n, n.name == g.now, n.delay));
                }
                col.append(&quick);
                let total = g.nodes.iter().filter(|n| !n.group).count();
                col.append(&label(&format!("全部 {total} 个在主窗口里"), &["more", "tray-more"]));
            }
            let row = gtk::ListBoxRow::builder().child(&col).build();
            row.add_css_class("hrow");
            row.add_css_class("two");
            list.append(&row);
        }
    });
    b.append(&list);
    let spacer = gtk::Box::builder().vexpand(true).build();
    b.append(&spacer);
    let foot = hbox(8);
    foot.append(
        &gtk::Button::builder()
            .label("打开 anyclash")
            .css_classes(["flat"])
            .hexpand(true)
            .halign(gtk::Align::Start)
            .build(),
    );
    foot.append(&gtk::Button::builder().label("退出").css_classes(["flat"]).build());
    b.append(&foot);
    toast.set_child(Some(&b));
    (win, app)
}
