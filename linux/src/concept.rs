//! A different structure: one window about where traffic is going now,
//! not a page per core feature.
//!
//! - The flow map is the whole window. Groups, rules, connections and
//!   nodes are parts of it, not separate pages.
//! - Clicking anything opens an inspector beside the map, with the few
//!   things you can do to it.
//! - One search box finds sites, apps, nodes, groups and rules, and says
//!   where a site would go before you visit it.
//! - Configuration (the full rule list, subscriptions, DNS, TUN, logs) is
//!   one click away in the status bar, opened over the map as a sheet.
//! - The tray popover covers the everyday case without the window.

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;

use crate::app::{App, Ctx};
use crate::flow::{self, Sel, Src};
use crate::model::{self, group_digits, Mode, State};
use crate::ui::{hbox, label, vbox};
use crate::{chart, dialogs, pages, widgets, window};

type Select = Rc<dyn Fn(Sel)>;

pub fn build(application: &adw::Application) -> (adw::ApplicationWindow, App) {
    let app = Ctx::new(demo());
    let win = adw::ApplicationWindow::builder()
        .application(application)
        .title("anyclash")
        .default_width(1200)
        .default_height(800)
        .build();
    let toast = adw::ToastOverlay::new();
    win.set_content(Some(&toast));
    app.set_window(&win, &toast);
    install_actions(&app, &win);

    let inspector_box = vbox(0);
    let split = adw::OverlaySplitView::builder()
        .sidebar_position(gtk::PackType::End)
        .min_sidebar_width(340.0)
        .max_sidebar_width(380.0)
        .show_sidebar(false)
        .build();
    let side = gtk::ScrolledWindow::builder().child(&inspector_box).hscrollbar_policy(gtk::PolicyType::Never).build();
    side.add_css_class("inspector");
    split.set_sidebar(Some(&side));

    // The map, and what selecting something does.
    let select_cell: Rc<RefCell<Option<Select>>> = Rc::default();
    let sc = select_cell.clone();
    let f = flow::build(&app, move |sel| {
        if let Some(s) = sc.borrow().as_ref() {
            s(sel.clone());
        }
    });
    let select: Select = {
        let (a, split, ib, area, cell) =
            (app.clone(), split.clone(), inspector_box.clone(), f.area.clone(), f.sel.clone());
        let me: Rc<RefCell<Option<Select>>> = select_cell.clone();
        Rc::new(move |sel: Sel| {
            *cell.borrow_mut() = sel.clone();
            area.queue_draw();
            while let Some(c) = ib.first_child() {
                ib.remove(&c);
            }
            if sel == Sel::None {
                split.set_show_sidebar(false);
                return;
            }
            let again = me.borrow().clone().unwrap();
            ib.append(&inspector(&a, &sel, again));
            split.set_show_sidebar(true);
        })
    };
    *select_cell.borrow_mut() = Some(select.clone());

    let body = vbox(0);
    f.area.set_margin_start(28);
    f.area.set_margin_end(28);
    f.area.set_margin_top(18);
    body.append(&f.area);
    body.append(&status_bar(&app));
    split.set_content(Some(&body));

    let view = adw::ToolbarView::new();
    let header = adw::HeaderBar::new();
    view.add_top_bar(&header);
    toast.set_child(Some(&view));

    // Left: the one switch that matters. Centre: search. Right: mode.
    let switch = gtk::Switch::builder().valign(gtk::Align::Center).tooltip_text("开关代理").build();
    let state = label("", &["header-state"]);
    let left = hbox(10);
    left.append(&switch);
    left.append(&state);
    header.pack_start(&left);
    {
        let a = app.clone();
        switch.connect_state_set(move |_, on| {
            if a.read(|s| s.on) != on {
                a.update(|s| s.on = on);
            }
            glib::Propagation::Proceed
        });
        app.watch(move |s| {
            switch.set_active(s.on);
            state.set_text(if s.on { "已连接" } else { "未连接" });
        });
    }

    let (search, popover) = search(&app, select.clone());
    header.set_title_widget(Some(&search));
    let over = gtk::Overlay::builder().child(&split).build();
    over.add_overlay(&popover);
    view.set_content(Some(&over));

    let menu = gtk::gio::Menu::new();
    menu.append(Some("导入配置…"), Some("win.import"));
    menu.append(Some("首选项"), Some("win.preferences"));
    menu.append(Some("关于 anyclash"), Some("win.about"));
    header.pack_end(&gtk::MenuButton::builder().icon_name("open-menu-symbolic").menu_model(&menu).build());
    let (modes, buttons) = widgets::segmented(&["规则", "全局", "直连"]);
    modes.set_valign(gtk::Align::Center);
    modes.set_width_request(186);
    for (b, mode) in buttons.iter().zip([Mode::Rule, Mode::Global, Mode::Direct]) {
        let a = app.clone();
        b.connect_toggled(move |b| {
            if b.is_active() && a.read(|s| s.mode) != mode {
                a.update(|s| s.mode = mode);
            }
        });
        let w = b.clone();
        app.watch(move |s| w.set_active(s.mode == mode));
    }
    header.pack_end(&modes);

    // Screenshot hooks.
    if let Ok(q) = std::env::var("ANYCLASH_QUERY") {
        let (s, p) = (search.clone(), popover.clone());
        glib::idle_add_local_once(move || {
            s.set_text(&q);
            s.grab_focus();
            p.set_visible(true);
        });
    }
    if let Ok(v) = std::env::var("ANYCLASH_SELECT") {
        let sel = app.read(|s| parse_sel(s, &v));
        let sel_fn = select.clone();
        glib::idle_add_local_once(move || sel_fn(sel));
    }
    (win, app)
}

/// Demo state whose throughput matches the sources on the map.
fn demo() -> State {
    let mut s = model::demo();
    s.down = flow::sources().iter().map(|x| x.rate).sum();
    s.up = s.down * 0.11;
    s
}

fn parse_sel(_s: &State, v: &str) -> Sel {
    let srcs = flow::sources();
    match v.split_once(':') {
        Some(("src", h)) => srcs.iter().position(|x| x.host == h).map(Sel::Src).unwrap_or(Sel::None),
        Some(("group", g)) => Sel::Group(g.into()),
        Some(("exit", e)) => Sel::Exit(e.into()),
        _ => Sel::None,
    }
}

fn install_actions(app: &App, window: &adw::ApplicationWindow) {
    let add = |name: &str, f: Box<dyn Fn(&App)>| {
        let action = gtk::gio::SimpleAction::new(name, None);
        let app = app.clone();
        action.connect_activate(move |_, _| f(&app));
        window.add_action(&action);
    };
    add("import", Box::new(dialogs::import));
    add("preferences", Box::new(|a| dialogs::preferences(a, None)));
    add("kernels", Box::new(|a| dialogs::preferences(a, Some("kernel"))));
    add("new-rule", Box::new(|a| dialogs::rule_editor(a, None)));
    add("raw", Box::new(dialogs::raw));
    add("about", Box::new(|_| {}));
    for tag in ["rules", "profiles", "logs", "connections"] {
        add(&format!("sheet-{tag}"), Box::new(move |a| sheet(a, tag)));
    }
}

/// Configuration opens over the map rather than replacing it, so you never
/// lose your place.
pub fn sheet(app: &App, tag: &str) {
    let (title, content) = pages::build_content(app, tag);
    let d = adw::Dialog::builder().title(title).content_width(900).content_height(680).child(&content).build();
    d.present(Some(app.window()));
}

fn status_bar(app: &App) -> gtk::Box {
    let bar = hbox(4);
    bar.add_css_class("statusbar");
    let item = |text: &str, action: Option<&str>, tip: &str| {
        let b = gtk::Button::builder().label(text).css_classes(["flat", "status-item"]).tooltip_text(tip).build();
        if let Some(a) = action {
            b.set_action_name(Some(a));
        }
        b
    };
    let rates = label("", &["status-rates"]);
    let r = rates.clone();
    app.watch(move |s| {
        let (d, du) = chart::rate(s.down);
        let (u, uu) = chart::rate(s.up);
        r.set_text(&format!("↓ {d} {du}   ↑ {u} {uu}"));
    });
    bar.append(&rates);
    let today: f64 = app.read(|s| s.groups.iter().map(|g| g.today).sum());
    bar.append(&label(&format!("今天 {:.2} GB", today / 1e9), &["status-text"]));
    let spacer = gtk::Box::builder().hexpand(true).build();
    bar.append(&spacer);
    let (profile, left, rules, kernel) = app.read(|s| {
        let p = s.profiles.iter().find(|p| p.active).unwrap();
        (p.name, p.total_gb - p.used_gb, s.rules.len(), s.kernel)
    });
    bar.append(&item(&format!("{profile} · 剩 {left:.0} GB"), Some("win.sheet-profiles"), "订阅与配置"));
    bar.append(&item(&format!("{rules} 条规则"), Some("win.sheet-rules"), "查看和编辑全部规则"));
    bar.append(&item("全部连接", Some("win.sheet-connections"), "每一条连接的明细"));
    bar.append(&item("日志", Some("win.sheet-logs"), "内核日志"));
    bar.append(&item(kernel, Some("win.kernels"), "切换或更新内核"));
    bar
}

// ── Inspector ────────────────────────────────────────────────────────

fn inspector(app: &App, sel: &Sel, select: Select) -> gtk::Box {
    let b = vbox(26);
    b.add_css_class("inspector-body");
    let close = gtk::Button::builder()
        .icon_name("window-close-symbolic")
        .css_classes(["flat", "circular"])
        .halign(gtk::Align::End)
        .valign(gtk::Align::Start)
        .tooltip_text("关闭")
        .build();
    let s2 = select.clone();
    close.connect_clicked(move |_| s2(Sel::None));
    let top = gtk::Overlay::new();
    let head = vbox(4);
    top.set_child(Some(&head));
    top.add_overlay(&close);
    b.append(&top);

    let srcs = flow::sources();
    app.read(|s| match sel {
        Sel::Src(i) => src_view(app, s, &srcs[*i], &head, &b, select.clone()),
        Sel::Group(g) => group_view(app, s, g, &head, &b, select.clone()),
        Sel::Exit(e) => exit_view(app, s, e, &head, &b, select.clone()),
        Sel::None => {}
    });
    b
}

fn heading(head: &gtk::Box, kind: &str, title: &str, meta: &str) {
    head.append(&label(kind, &["smallcaps"]));
    let t = label(title, &["insp-title"]);
    t.set_wrap(true);
    t.set_margin_end(36);
    head.append(&t);
    if !meta.is_empty() {
        head.append(&label(meta, &["now-meta"]));
    }
}

fn section(title: &str, aside: Option<&str>) -> gtk::Box {
    let b = vbox(8);
    let h = hbox(8);
    h.append(&label(title, &["insp-section"]));
    if let Some(a) = aside {
        let l = label(a, &["faint", "small"]);
        l.set_hexpand(true);
        l.set_xalign(1.0);
        h.append(&l);
    }
    b.append(&h);
    b
}

/// The path as a vertical line of stops: rule, group, exit.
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
        text.set_margin_bottom(if i + 1 < stops.len() { 14 } else { 0 });
        let m = label(main, &["vmain"]);
        if *strong {
            m.add_css_class("strong");
        }
        m.set_wrap(true);
        text.append(&m);
        if !sub.is_empty() {
            let s = label(sub, &["quiet", "small"]);
            s.set_wrap(true);
            text.append(&s);
        }
        row.append(&rail);
        row.append(&text);
        b.append(&row);
    }
    b
}

fn plain(cond: &model::Cond) -> String {
    let markup = pages::rules::sentence(cond);
    gtk::pango::parse_markup(&markup, '\0').map(|(_, t, _)| t.to_string()).unwrap_or(markup)
}

fn action(text: &str, icon: &str) -> gtk::Button {
    let c = adw::ButtonContent::builder().label(text).icon_name(icon).halign(gtk::Align::Start).build();
    gtk::Button::builder().child(&c).css_classes(["flat", "insp-action"]).build()
}

fn src_view(app: &App, s: &State, src: &Src, head: &gtk::Box, b: &gtk::Box, select: Select) {
    let target = flow::target(s, src);
    let kind = if src.host.contains('.') { "网站" } else { "应用" };
    let meta = if src.rate > 0.0 {
        let (v, u) = chart::rate(src.rate);
        format!("{} · {} 个连接 · ↓ {v} {u}", src.app, src.conns)
    } else {
        src.app.to_owned()
    };
    heading(head, if target == "REJECT" { "被拦截的" } else { kind }, src.host, &meta);

    let rule = &s.rules[src.rule];
    let mut stops = vec![(format!("命中第 {} 条规则", src.rule + 1), plain(&rule.cond), false)];
    match target {
        "REJECT" => stops.push(("拦截".into(), "连接直接被拒绝，不会发出去".into(), true)),
        "DIRECT" => stops.push(("直连".into(), "不经过代理，走本机网络".into(), true)),
        g => {
            let grp = s.group(g).unwrap();
            stops.push((
                format!("交给 {g}"),
                format!("{} · 现在用 {}", grp.kind.label(), window::pick_text(s, g)),
                false,
            ));
            let exit = flow::exit_of(s, src).unwrap_or_default();
            let n = s.resolve(g);
            let sub = match n {
                Some(n) if n.name == "DIRECT" => "不经过代理".to_owned(),
                Some(n) => format!("{} · {}", n.protocol, n.delay.map(|d| format!("{d} ms")).unwrap_or("超时".into())),
                None => String::new(),
            };
            stops.push((format!("从 {exit} 出去"), sub, true));
        }
    }
    let why = section("怎么走的", None);
    why.append(&path(&stops));
    b.append(&why);

    if target != "REJECT" && target != "DIRECT" && s.group(target).map(|g| g.kind) == Some(model::GroupKind::Select) {
        let n = s.group(target).map(|g| g.nodes.len()).unwrap_or(0);
        let sw = section("换个出口", Some(&format!("{target} 里的 {n} 个")));
        let note = label(&format!("{target} 里的其他网站会一起换。"), &["faint", "small"]);
        note.set_wrap(true);
        note.set_xalign(0.0);
        sw.append(&note);
        sw.append(&node_picker(app, s, target, 5));
        b.append(&sw);
    }

    let acts = section("其他", None);
    let only = action(&format!("只让 {} 改走别处…", src.host), "edit-redo-symbolic");
    only.set_action_name(Some("win.new-rule"));
    acts.append(&only);
    let edit = action(&format!("编辑第 {} 条规则", src.rule + 1), "document-edit-symbolic");
    let (a, i) = (app.clone(), src.rule);
    edit.connect_clicked(move |_| dialogs::rule_editor(&a, Some(i)));
    acts.append(&edit);
    if src.conns > 0 {
        acts.append(&action(&format!("断开它的 {} 个连接", src.conns), "network-offline-symbolic"));
    }
    b.append(&acts);
    let _ = select;
}

fn group_view(app: &App, s: &State, g: &str, head: &gtk::Box, b: &gtk::Box, select: Select) {
    let srcs = flow::sources();
    let using: Vec<&Src> = srcs.iter().filter(|x| flow::target(s, x) == g).collect();
    match g {
        "REJECT" => heading(head, "拦截", "被拦下的流量", &format!("今天 {} 次", group_digits(s.blocked_today))),
        "DIRECT" => heading(head, "直连", "不经过代理", &format!("{} 个网站和应用正在直连", using.len())),
        _ => {
            let grp = s.group(g).unwrap();
            heading(
                head,
                grp.kind.label(),
                g,
                &format!("今天 {:.2} GB · {} 个网站和应用在用", grp.today / 1e9, using.len()),
            );
            let n = grp.nodes.len();
            let pick = section(
                match grp.kind {
                    model::GroupKind::Select => "用哪个节点",
                    _ => "成员",
                },
                Some(&format!("共 {n} 个")),
            );
            pick.append(&node_picker(app, s, g, 6));
            b.append(&pick);
        }
    }

    let sent = section("这些规则把流量交给它", None);
    let list = gtk::ListBox::new();
    list.add_css_class("plain");
    list.set_selection_mode(gtk::SelectionMode::None);
    for (i, r) in s.rules.iter().enumerate().filter(|(_, r)| r.target == g) {
        let line = hbox(10);
        let num = label(&format!("{}", i + 1), &["faint", "small", "tnum"]);
        num.set_width_request(18);
        num.set_xalign(1.0);
        let t = label(&plain(&r.cond), &[]);
        t.set_hexpand(true);
        t.set_ellipsize(gtk::pango::EllipsizeMode::End);
        let hits = label(&if r.hits > 0 { group_digits(r.hits) } else { "—".into() }, &["faint", "small", "tnum"]);
        line.append(&num);
        line.append(&t);
        line.append(&hits);
        let row = gtk::ListBoxRow::builder().child(&line).build();
        row.add_css_class("insp-row");
        list.append(&row);
    }
    let a = app.clone();
    let idx: Vec<usize> = s.rules.iter().enumerate().filter(|(_, r)| r.target == g).map(|(i, _)| i).collect();
    list.connect_row_activated(move |_, row| dialogs::rule_editor(&a, Some(idx[row.index() as usize])));
    sent.append(&list);
    let add = action("加一条规则", "list-add-symbolic");
    add.set_action_name(Some("win.new-rule"));
    sent.append(&add);
    b.append(&sent);

    if !using.is_empty() {
        let now = section("现在在用的", None);
        let wrap =
            gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).column_spacing(6).row_spacing(6).build();
        for x in using {
            let chip = gtk::Button::builder().label(x.host).css_classes(["chip"]).build();
            let (sel, i) = (select.clone(), srcs.iter().position(|y| y.host == x.host).unwrap());
            chip.connect_clicked(move |_| sel(Sel::Src(i)));
            wrap.append(&chip);
        }
        now.append(&wrap);
        b.append(&now);
    }
}

fn exit_view(app: &App, s: &State, e: &str, head: &gtk::Box, b: &gtk::Box, select: Select) {
    let node = s.groups.iter().flat_map(|g| g.nodes.iter()).find(|n| n.name == e && !n.group);
    match node {
        Some(n) => {
            let d = n.delay.map(|d| format!("{d} ms")).unwrap_or("超时".into());
            heading(head, "出口节点", e, &format!("{} · {}", n.protocol, d));
            let hist = section("最近 14 次测速", None);
            let spark = widgets::sparkline(
                (0..14).map(|i| n.delay.unwrap_or(500) as f64 * (1.0 + ((i * 5 % 7) as f64 - 3.0) / 20.0)).collect(),
            );
            spark.set_halign(gtk::Align::Fill);
            spark.set_hexpand(true);
            spark.set_content_height(40);
            hist.append(&spark);
            let test = action("再测一次", "view-refresh-symbolic");
            hist.append(&test);
            b.append(&hist);
        }
        None => heading(head, "出口", "直连", "走本机网络，不经过任何节点"),
    }
    let srcs = flow::sources();
    let groups: Vec<String> = s
        .groups
        .iter()
        .filter(|g| s.resolve(&g.name).map(|n| n.name == e || (e == "直连" && n.name == "DIRECT")).unwrap_or(false))
        .map(|g| g.name.clone())
        .collect();
    if !groups.is_empty() {
        let via = section("通过它出去的分组", None);
        let wrap =
            gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).column_spacing(6).row_spacing(6).build();
        for g in groups {
            let chip = gtk::Button::builder().label(&g).css_classes(["chip"]).build();
            let sel = select.clone();
            chip.connect_clicked(move |_| sel(Sel::Group(g.clone())));
            wrap.append(&chip);
        }
        via.append(&wrap);
        b.append(&via);
    }
    let _ = (app, srcs);
}

/// The members of a group, fastest first; picking one switches the group
/// and the map follows.
fn node_picker(app: &App, s: &State, g: &str, show: usize) -> gtk::Box {
    let b = vbox(0);
    let grp = s.group(g).unwrap();
    let mut nodes = grp.nodes.clone();
    let delay = |n: &model::Node| if n.group { s.resolve(&n.name).and_then(|x| x.delay) } else { n.delay };
    nodes.sort_by_key(|n| (n.name != grp.now, delay(n).unwrap_or(u32::MAX)));
    let list = gtk::ListBox::new();
    list.add_css_class("plain");
    list.set_selection_mode(gtk::SelectionMode::None);
    let names: Vec<String> = nodes.iter().map(|n| n.name.clone()).collect();
    for (k, n) in nodes.iter().enumerate() {
        let line = hbox(10);
        let check = gtk::Image::from_icon_name("object-select-symbolic");
        check.add_css_class("check");
        check.set_opacity(if n.name == grp.now { 1.0 } else { 0.0 });
        let name = label(crate::ui::node_title(&n.name), &["name"]);
        name.set_hexpand(true);
        let d = delay(n);
        let bar = widgets::latency_bar(d);
        let ms = label(&d.map(|d| format!("{d} ms")).unwrap_or("超时".into()), &["ms"]);
        ms.set_width_request(52);
        ms.set_xalign(1.0);
        line.append(&check);
        line.append(&name);
        if n.name != "DIRECT" {
            line.append(&bar);
            line.append(&ms);
        }
        let row = gtk::ListBoxRow::builder().child(&line).visible(k < show).build();
        row.add_css_class("node");
        if n.name == grp.now {
            row.add_css_class("current");
        }
        list.append(&row);
    }
    let (a, g2) = (app.clone(), g.to_owned());
    list.connect_row_activated(move |l, row| {
        let pick = names[row.index() as usize].clone();
        a.update(|s| {
            if let Some(x) = s.groups.iter_mut().find(|x| x.name == g2) {
                x.now = pick.clone();
            }
        });
        let mut i = 0;
        while let Some(r) = l.row_at_index(i) {
            let on = names[i as usize] == pick;
            if on {
                r.add_css_class("current");
            } else {
                r.remove_css_class("current");
            }
            if let Some(c) = r.child().and_then(|c| c.first_child()) {
                c.set_opacity(if on { 1.0 } else { 0.0 });
            }
            i += 1;
        }
    });
    b.append(&list);
    if nodes.len() > show {
        let more = action(&format!("还有 {} 个", nodes.len() - show), "pan-down-symbolic");
        let l = list.clone();
        more.connect_clicked(move |m| {
            let mut i = 0;
            while let Some(r) = l.row_at_index(i) {
                r.set_visible(true);
                i += 1;
            }
            m.set_visible(false);
        });
        b.append(&more);
    }
    b
}

// ── Search ───────────────────────────────────────────────────────────

struct Hit {
    title: String,
    sub: String,
    act: &'static str,
    go: Rc<dyn Fn()>,
}

/// The search box and the panel of results that drops from it. The panel
/// lives in the window's overlay, so it sits over the map like a sheet.
fn search(app: &App, select: Select) -> (gtk::SearchEntry, gtk::Box) {
    let entry = gtk::SearchEntry::builder().placeholder_text("搜索网站、应用、节点或规则").width_request(440).build();
    entry.add_css_class("omni");
    let results = vbox(0);
    let popover = vbox(0);
    popover.add_css_class("omni-results");
    popover.append(&results);
    popover.set_visible(false);
    popover.set_halign(gtk::Align::Center);
    popover.set_valign(gtk::Align::Start);
    popover.set_margin_top(6);
    popover.set_size_request(560, -1);

    let (a, p, r) = (app.clone(), popover.clone(), results.clone());
    entry.connect_search_changed(move |e| {
        while let Some(c) = r.first_child() {
            r.remove(&c);
        }
        let q = e.text().trim().to_lowercase();
        if q.is_empty() {
            p.set_visible(false);
            return;
        }
        let sections = a.read(|s| find(&a, s, &q, select.clone()));
        if sections.is_empty() {
            r.append(&label(&format!("没有找到“{q}”"), &["quiet", "omni-empty"]));
        }
        for (title, hits) in sections {
            r.append(&label(title, &["omni-head"]));
            for h in hits {
                let line = hbox(12);
                let text = vbox(1);
                text.set_hexpand(true);
                let t = label(&h.title, &["omni-title"]);
                t.set_ellipsize(gtk::pango::EllipsizeMode::End);
                text.append(&t);
                let s = label(&h.sub, &["quiet", "small"]);
                s.set_ellipsize(gtk::pango::EllipsizeMode::End);
                text.append(&s);
                line.append(&text);
                line.append(&label(h.act, &["omni-act"]));
                let btn = gtk::Button::builder().child(&line).css_classes(["flat", "omni-row"]).build();
                let (go, p2) = (h.go.clone(), p.clone());
                btn.connect_clicked(move |_| {
                    go();
                    p2.set_visible(false);
                });
                r.append(&btn);
            }
        }
        p.set_visible(true);
    });
    let p = popover.clone();
    entry.connect_stop_search(move |e| {
        e.set_text("");
        p.set_visible(false);
    });
    (entry, popover)
}

fn find(app: &App, s: &State, q: &str, select: Select) -> Vec<(&'static str, Vec<Hit>)> {
    let mut out: Vec<(&'static str, Vec<Hit>)> = Vec::new();
    let srcs = flow::sources();

    let mut sites = Vec::new();
    for (i, x) in srcs.iter().enumerate() {
        if x.host.to_lowercase().contains(q) || x.app.to_lowercase().contains(q) {
            let t = flow::target(s, x);
            let exit = flow::exit_of(s, x).unwrap_or("拦截".into());
            let sel = select.clone();
            sites.push(Hit {
                title: x.host.to_owned(),
                sub: format!("正在访问 · {} → {}", flow::mid_label(t), exit),
                act: "在图上看",
                go: Rc::new(move || sel(Sel::Src(i))),
            });
        }
    }
    // A host nobody is visiting yet: say where it would go.
    if q.contains('.') && !srcs.iter().any(|x| x.host == q) {
        if let Some((i, r)) = s.first_match(q) {
            let via = match r.target.as_str() {
                "DIRECT" => "直连".to_owned(),
                "REJECT" => "拦截".to_owned(),
                g => format!("{g} → {}", window::exit_text(s, g)),
            };
            let a = app.clone();
            sites.push(Hit {
                title: format!("{q} 会走哪"),
                sub: format!("第 {} 条规则 · {via}", i + 1),
                act: "改它",
                go: Rc::new(move || dialogs::rule_editor(&a, None)),
            });
        }
    }
    if !sites.is_empty() {
        out.push(("网站和应用", sites));
    }

    let mut nodes = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    for g in &s.groups {
        for n in g.nodes.iter().filter(|n| !n.group && n.name != "DIRECT") {
            if n.name.to_lowercase().contains(q) && !seen.contains(&n.name.as_str()) {
                seen.push(&n.name);
                let users: Vec<&str> = s.groups.iter().filter(|x| x.now == n.name).map(|x| x.name.as_str()).collect();
                let d = n.delay.map(|d| format!("{d} ms")).unwrap_or("超时".into());
                let sub = if users.is_empty() {
                    format!("{} · {d}", n.protocol)
                } else {
                    format!("{} · {d} · {} 在用", n.protocol, users.join("、"))
                };
                let (sel, name) = (select.clone(), n.name.clone());
                nodes.push(Hit {
                    title: n.name.clone(),
                    sub,
                    act: "查看",
                    go: Rc::new(move || sel(Sel::Exit(name.clone()))),
                });
            }
        }
    }
    if !nodes.is_empty() {
        nodes.truncate(4);
        out.push(("节点", nodes));
    }

    let mut groups = Vec::new();
    for g in s.groups.iter().filter(|g| g.name.to_lowercase().contains(q)) {
        let (sel, name) = (select.clone(), g.name.clone());
        groups.push(Hit {
            title: g.name.clone(),
            sub: format!("{} · 现在用 {}", g.kind.label(), window::pick_text(s, &g.name)),
            act: "换节点",
            go: Rc::new(move || sel(Sel::Group(name.clone()))),
        });
    }
    if !groups.is_empty() {
        out.push(("分组", groups));
    }

    let mut rules = Vec::new();
    for (i, r) in s.rules.iter().enumerate() {
        let text = plain(&r.cond);
        if text.to_lowercase().contains(q) || r.note.as_deref().unwrap_or("").contains(q) {
            let a = app.clone();
            rules.push(Hit {
                title: format!("第 {} 条 · {text}", i + 1),
                sub: format!("交给 {} · 今天 {} 次", flow::mid_label(&r.target), group_digits(r.hits)),
                act: "编辑",
                go: Rc::new(move || dialogs::rule_editor(&a, Some(i))),
            });
        }
    }
    if !rules.is_empty() {
        rules.truncate(3);
        out.push(("规则", rules));
    }
    out
}

// ── Tray ─────────────────────────────────────────────────────────────

/// What the tray icon opens: the everyday controls, nothing else.
pub fn tray(application: &adw::Application) -> (adw::ApplicationWindow, App) {
    let app = Ctx::new(demo());
    let win = adw::ApplicationWindow::builder()
        .application(application)
        .title("anyclash")
        .default_width(360)
        .default_height(560)
        .resizable(false)
        .build();
    let toast = adw::ToastOverlay::new();
    win.set_content(Some(&toast));
    app.set_window(&win, &toast);

    let b = vbox(14);
    b.add_css_class("tray");

    let top = hbox(10);
    let text = vbox(1);
    text.set_hexpand(true);
    let state = label("", &["state"]);
    let speed = label("", &["speed"]);
    text.append(&state);
    text.append(&speed);
    let switch = gtk::Switch::builder().valign(gtk::Align::Center).build();
    top.append(&text);
    top.append(&switch);
    b.append(&top);
    {
        let a = app.clone();
        switch.connect_state_set(move |_, on| {
            if a.read(|s| s.on) != on {
                a.update(|s| s.on = on);
            }
            glib::Propagation::Proceed
        });
        app.watch(move |s| {
            switch.set_active(s.on);
            state.set_text(if s.on { "已连接" } else { "未连接" });
            let (d, du) = chart::rate(s.down);
            let (u, uu) = chart::rate(s.up);
            speed.set_text(&format!("↓ {d} {du}   ↑ {u} {uu}"));
        });
    }
    let (modes, buttons) = widgets::segmented(&["规则", "全局", "直连"]);
    for (bt, mode) in buttons.iter().zip([Mode::Rule, Mode::Global, Mode::Direct]) {
        let w = bt.clone();
        app.watch(move |s| w.set_active(s.mode == mode));
    }
    b.append(&modes);

    // Only the groups you pick by hand; automatic ones look after themselves.
    let list = gtk::ListBox::new();
    list.add_css_class("plain");
    list.add_css_class("tray-groups");
    list.set_selection_mode(gtk::SelectionMode::None);
    let expand = std::env::var("ANYCLASH_EXPAND").unwrap_or_default();
    app.read(|s| {
        for g in s.groups.iter().filter(|g| g.kind == model::GroupKind::Select && g.name != "国内") {
            let line = hbox(8);
            let name = label(&g.name, &["name"]);
            name.set_hexpand(true);
            let pick = label(&window::exit_text(s, &g.name), &["quiet"]);
            let dot = widgets::dot(s.resolve(&g.name).and_then(|n| n.delay));
            let open = g.name == expand;
            let chev = gtk::Image::from_icon_name(if open { "pan-down-symbolic" } else { "pan-end-symbolic" });
            chev.add_css_class("faint");
            line.append(&name);
            line.append(&pick);
            line.append(&dot);
            line.append(&chev);
            let col = vbox(4);
            col.append(&line);
            if open {
                col.append(&node_picker(&app, s, &g.name, 4));
            }
            let row = gtk::ListBoxRow::builder().child(&col).build();
            row.add_css_class("tray-row");
            list.append(&row);
        }
    });
    b.append(&list);

    let spacer = gtk::Box::builder().vexpand(true).build();
    b.append(&spacer);
    let foot = hbox(8);
    let open = gtk::Button::builder()
        .label("打开 anyclash")
        .css_classes(["flat"])
        .hexpand(true)
        .halign(gtk::Align::Start)
        .build();
    let quit = gtk::Button::builder().label("退出").css_classes(["flat"]).build();
    foot.append(&open);
    foot.append(&quit);
    b.append(&foot);
    toast.set_child(Some(&b));
    (win, app)
}
