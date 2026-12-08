//! Live connections as a real table: sortable columns, nothing hidden
//! behind a hover.

use adw::prelude::*;
use gtk::{gio, glib};

use crate::app::App;
use crate::model::Conn;
use crate::ui::{self, label, vbox};

fn column(
    title: &str,
    expand: bool,
    numeric: bool,
    text: fn(&Conn) -> &str,
    sub: Option<fn(&Conn) -> &str>,
) -> gtk::ColumnViewColumn {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(move |_, item| {
        let item = item.downcast_ref::<gtk::ListItem>().unwrap();
        let b = vbox(1);
        b.set_valign(gtk::Align::Center);
        let main = label("", &[]);
        main.set_ellipsize(gtk::pango::EllipsizeMode::End);
        b.append(&main);
        if sub.is_some() {
            main.add_css_class("host");
            let s = label("", &["dim-label", "caption"]);
            b.append(&s);
        } else {
            main.add_css_class("tnum");
            if numeric {
                main.set_xalign(1.0);
            }
        }
        item.set_child(Some(&b));
    });
    factory.connect_bind(move |_, item| {
        let item = item.downcast_ref::<gtk::ListItem>().unwrap();
        let obj = item.item().and_downcast::<glib::BoxedAnyObject>().unwrap();
        let conn = obj.borrow::<Conn>();
        let b = item.child().and_downcast::<gtk::Box>().unwrap();
        let main = b.first_child().and_downcast::<gtk::Label>().unwrap();
        main.set_text(text(&conn));
        if let (Some(f), Some(s)) = (sub, main.next_sibling().and_downcast::<gtk::Label>()) {
            s.set_text(f(&conn));
        }
    });
    gtk::ColumnViewColumn::builder().title(title).factory(&factory).expand(expand).resizable(true).build()
}

pub fn build(app: &App) -> adw::ToolbarView {
    let store = gio::ListStore::new::<glib::BoxedAnyObject>();
    app.read(|s| {
        for c in &s.conns {
            store.append(&glib::BoxedAnyObject::new(Conn { ..*c }));
        }
    });
    let count = store.n_items();
    let table = gtk::ColumnView::builder()
        .model(&gtk::NoSelection::new(Some(store)))
        .show_row_separators(true)
        .reorderable(true)
        .build();
    table.add_css_class("conns");
    table.append_column(&column("目标", true, false, |c| c.host, Some(|c| c.process)));
    table.append_column(&column("命中规则", true, false, |c| c.rule, None));
    table.append_column(&column("线路", true, false, |c| c.chain, None));
    table.append_column(&column("下载", false, true, |c| c.down, None));
    table.append_column(&column("上传", false, true, |c| c.up, None));
    table.append_column(&column("时长", false, true, |c| c.age, None));

    // Numbers are right-aligned in their cells, so their headings are too.
    // ColumnView has no API for a heading's alignment; set it once it exists.
    table.connect_map(|t| align_headings(t.upcast_ref(), &["下载", "上传", "时长"]));

    let scroller = gtk::ScrolledWindow::builder().child(&table).vexpand(true).build();
    let (view, header, title) = ui::page("连接", &format!("{count} 个活动连接"), &scroller);
    app.watch(move |s| {
        let (d, du) = crate::chart::rate(s.down);
        title.set_subtitle(&format!("{count} 个活动连接 · ↓ {d} {du}"));
    });

    let close_all = gtk::Button::builder().label("全部断开").tooltip_text("断开所有连接，应用会自动重连").build();
    let pause =
        gtk::ToggleButton::builder().icon_name("media-playback-pause-symbolic").tooltip_text("暂停刷新").build();
    let search = gtk::ToggleButton::builder().icon_name("system-search-symbolic").tooltip_text("筛选").build();
    header.pack_end(&close_all);
    header.pack_end(&pause);
    header.pack_end(&search);
    view
}

fn align_headings(w: &gtk::Widget, titles: &[&str]) {
    let mut child = w.first_child();
    while let Some(c) = child {
        if let Some(l) = c.downcast_ref::<gtk::Label>() {
            if titles.contains(&l.text().as_str()) {
                l.set_xalign(1.0);
                l.set_hexpand(true);
            }
        }
        align_headings(&c, titles);
        child = c.next_sibling();
    }
}
