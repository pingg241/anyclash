//! The window: a sidebar that doubles as a status board (each proxy group
//! shows what it is using right now), and the page it opens.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};

use crate::app::{App, Ctx};
use crate::model::{self, Mode, State};
use crate::ui::{self, hbox, label, vbox};
use crate::{chart, dialogs, pages};

pub fn build(application: &adw::Application) -> (adw::ApplicationWindow, App) {
    let app = Ctx::new(model::demo());
    let window = adw::ApplicationWindow::builder()
        .application(application)
        .title("anyclash")
        .default_width(1200)
        .default_height(800)
        .width_request(360)
        .height_request(520)
        .build();

    let split = adw::NavigationSplitView::builder().min_sidebar_width(252.0).max_sidebar_width(300.0).build();
    let toast = adw::ToastOverlay::new();
    toast.set_child(Some(&split));
    window.set_content(Some(&toast));
    app.set_window(&window, &toast);

    let narrow = adw::Breakpoint::new(adw::BreakpointCondition::parse("max-width: 680sp").unwrap());
    narrow.add_setter(&split, "collapsed", Some(&true.to_value()));
    window.add_breakpoint(narrow);

    install_actions(&app, &window);
    let nav = sidebar(&app);
    split.set_sidebar(Some(&nav.page));

    let cache: RefCell<HashMap<String, adw::NavigationPage>> = RefCell::default();
    let weak = Rc::downgrade(&app);
    let list = nav.list.clone();
    app.set_navigator(move |tag| {
        let Some(app) = weak.upgrade() else { return };
        let page = cache.borrow_mut().entry(tag.to_owned()).or_insert_with(|| pages::build(&app, tag)).clone();
        if split.content().as_ref() != Some(&page) {
            split.set_content(Some(&page));
        }
        split.set_show_content(true);
        if let Some(row) = row_for(&list, tag) {
            if list.selected_row().as_ref() != Some(&row) {
                list.select_row(Some(&row));
            }
        }
    });
    app.go("overview");
    (window, app)
}

fn install_actions(app: &App, window: &adw::ApplicationWindow) {
    let add = |name: &str, f: Box<dyn Fn(&App)>| {
        let action = gio::SimpleAction::new(name, None);
        let app = app.clone();
        action.connect_activate(move |_, _| f(&app));
        window.add_action(&action);
    };
    add("import", Box::new(dialogs::import));
    add("preferences", Box::new(|a| dialogs::preferences(a, None)));
    add("kernels", Box::new(|a| dialogs::preferences(a, Some("kernel"))));
    add("new-rule", Box::new(|a| dialogs::rule_editor(a, None)));
    add("raw", Box::new(dialogs::raw));
    add(
        "about",
        Box::new(|a| {
            let about = adw::AboutDialog::builder()
                .application_name("anyclash")
                .developer_name("anyclash 贡献者")
                .version(env!("CARGO_PKG_VERSION"))
                .license_type(gtk::License::Gpl30)
                .website("https://github.com/pingg241/anyclash")
                .build();
            about.present(Some(a.window()));
        }),
    );
}

struct Sidebar {
    page: adw::NavigationPage,
    list: gtk::ListBox,
}

fn sidebar(app: &App) -> Sidebar {
    let list = gtk::ListBox::new();
    list.add_css_class("navigation-sidebar");

    list.append(&nav_row("overview", "preferences-system-network-symbolic", "概览", None));
    list.append(&section("代理组"));
    let groups: Vec<(String, &'static str)> = app.read(|s| s.groups.iter().map(|g| (g.name.clone(), g.icon)).collect());
    for (name, icon) in groups {
        let pick = label("", &["pick"]);
        pick.set_ellipsize(gtk::pango::EllipsizeMode::End);
        let n = name.clone();
        let p = pick.clone();
        app.watch(move |s| p.set_text(&pick_text(s, &n)));
        list.append(&nav_row(&format!("group:{name}"), icon, &name, Some(&pick)));
    }
    list.append(&section("管理"));
    list.append(&nav_row("rules", "view-list-ordered-symbolic", "规则", None));
    list.append(&nav_row("connections", "network-transmit-receive-symbolic", "连接", None));
    list.append(&nav_row("logs", "utilities-terminal-symbolic", "日志", None));
    list.append(&nav_row("profiles", "folder-download-symbolic", "订阅", None));

    let a = app.clone();
    list.connect_row_selected(move |_, row| {
        if let Some(row) = row {
            a.go(&row.widget_name());
        }
    });

    let menu = gio::Menu::new();
    let main = gio::Menu::new();
    main.append(Some("导入订阅…"), Some("win.import"));
    main.append(Some("内核…"), Some("win.kernels"));
    menu.append_section(None, &main);
    let more = gio::Menu::new();
    more.append(Some("首选项"), Some("win.preferences"));
    more.append(Some("关于 anyclash"), Some("win.about"));
    menu.append_section(None, &more);
    let menu_button = gtk::MenuButton::builder()
        .icon_name("open-menu-symbolic")
        .menu_model(&menu)
        .primary(true)
        .tooltip_text("主菜单")
        .build();

    let header = adw::HeaderBar::new();
    let title = adw::WindowTitle::new("anyclash", &app.read(|s| s.kernel.to_owned()));
    header.set_title_widget(Some(&title));
    header.pack_end(&menu_button);

    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.set_content(Some(
        &gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).child(&list).build(),
    ));
    view.add_bottom_bar(&power(app));
    view.set_bottom_bar_style(adw::ToolbarStyle::Raised);

    let page = adw::NavigationPage::builder().title("anyclash").tag("sidebar").child(&view).build();
    Sidebar { page, list }
}

/// What a group uses now, following nested groups: "节点选择 › 香港 03".
pub fn pick_text(s: &State, group: &str) -> String {
    let Some(g) = s.group(group) else { return String::new() };
    let Some(now) = g.current() else { return g.now.clone() };
    if now.group {
        match s.resolve(group) {
            Some(n) => format!("{} › {}", now.name, ui::node_title(&n.name)),
            None => now.name.clone(),
        }
    } else {
        ui::node_title(&now.name).to_owned()
    }
}

fn nav_row(tag: &str, icon: &str, title: &str, sub: Option<&gtk::Label>) -> gtk::ListBoxRow {
    let text = vbox(1);
    text.set_valign(gtk::Align::Center);
    text.append(&label(title, &[]));
    if let Some(s) = sub {
        text.append(s);
    }
    let row_box = hbox(12);
    row_box.append(&ui::icon(icon));
    row_box.append(&text);
    let row = gtk::ListBoxRow::builder().child(&row_box).build();
    row.set_widget_name(tag);
    row
}

fn section(title: &str) -> gtk::ListBoxRow {
    gtk::ListBoxRow::builder().child(&label(title, &["sidebar-section"])).selectable(false).activatable(false).build()
}

fn row_for(list: &gtk::ListBox, tag: &str) -> Option<gtk::ListBoxRow> {
    let mut i = 0;
    while let Some(row) = list.row_at_index(i) {
        if row.widget_name() == tag {
            return Some(row);
        }
        i += 1;
    }
    None
}

/// Always within reach, whatever page is open: on/off, mode, speed.
fn power(app: &App) -> gtk::Box {
    let dot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    dot.add_css_class("status-dot");
    dot.set_valign(gtk::Align::Center);
    let status = label("", &["heading"]);
    let speed = label("", &["speed"]);
    let switch = gtk::Switch::builder().valign(gtk::Align::Center).tooltip_text("开关代理").build();

    let text = vbox(0);
    text.set_hexpand(true);
    text.append(&status);
    text.append(&speed);
    let top = hbox(10);
    top.append(&dot);
    top.append(&text);
    top.append(&switch);

    let modes = hbox(0);
    modes.add_css_class("linked");
    modes.add_css_class("mode");
    modes.set_homogeneous(true);
    let mut first: Option<gtk::ToggleButton> = None;
    for (mode, name, tip) in [
        (Mode::Rule, "规则", "按规则分流"),
        (Mode::Global, "全局", "全部走所选节点"),
        (Mode::Direct, "直连", "全部不走代理"),
    ] {
        let b = gtk::ToggleButton::builder().label(name).tooltip_text(tip).build();
        if let Some(f) = &first {
            b.set_group(Some(f));
        } else {
            first = Some(b.clone());
        }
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

    let a = app.clone();
    switch.connect_state_set(move |_, on| {
        if a.read(|s| s.on) != on {
            a.update(|s| s.on = on);
        }
        glib::Propagation::Proceed
    });
    let (sw, d, st, sp, m) = (switch.clone(), dot.clone(), status.clone(), speed.clone(), modes.clone());
    app.watch(move |s| {
        sw.set_active(s.on);
        if s.on {
            d.remove_css_class("off");
        } else {
            d.add_css_class("off");
        }
        st.set_text(if s.on { "已连接" } else { "未连接" });
        sp.set_text(&if s.on {
            let (d, du) = chart::rate(s.down);
            let (u, uu) = chart::rate(s.up);
            format!("↓ {d} {du}   ↑ {u} {uu}")
        } else {
            "流量不经过 anyclash".to_owned()
        });
        m.set_sensitive(s.on);
    });

    let card = vbox(10);
    card.add_css_class("power");
    card.append(&top);
    card.append(&modes);
    card
}
