//! The flow map: what is using the network right now, which group each one
//! goes through, and where it leaves. Connections, groups, rules and nodes
//! are four views of this one picture, so they are drawn as one.
//!
//! Left: sites and apps, banded by how much they move. Middle: the group a
//! rule sent them to. Right: the node the traffic actually leaves from.
//! Click anything to select it and its whole path lights up.

use std::cell::RefCell;
use std::f64::consts::{FRAC_PI_2, PI};
use std::rc::Rc;

use adw::prelude::*;
use gtk::pango;

use crate::app::App;
use crate::model::State;
use crate::widgets::{delay_color, HUES};

/// Something using the network now. The core reports these per
/// connection; the map groups them by host (or by app for raw IPs).
pub struct Src {
    pub host: &'static str,
    pub app: &'static str,
    /// Index of the rule that matched.
    pub rule: usize,
    /// Bytes per second right now; 0 for things that were only blocked.
    pub rate: f64,
    pub conns: u32,
}

pub fn sources() -> Vec<Src> {
    let s = |host, app, rule, rate, conns| Src { host, app, rule, rate, conns };
    vec![
        s("googlevideo.com", "Firefox", 6, 1.45e6, 6),
        s("cdn.steamcontent.com", "Steam", 8, 0.62e6, 4),
        s("bilibili.com", "Firefox", 12, 0.38e6, 3),
        s("chatgpt.com", "Firefox", 2, 0.14e6, 2),
        s("Telegram", "149.154.167.51", 7, 0.064e6, 1),
        s("claude.ai", "Firefox", 3, 0.052e6, 1),
        s("api.github.com", "VS Code", 10, 0.036e6, 1),
        s("广告与跟踪", "今天拦了 1,284 次", 0, 0.0, 0),
    ]
}

#[derive(Clone, PartialEq, Debug)]
pub enum Sel {
    None,
    Src(usize),
    Group(String),
    Exit(String),
}

/// Where a source's rule sends it: a group name, or DIRECT / REJECT.
pub fn target<'a>(s: &'a State, src: &Src) -> &'a str {
    s.rules.get(src.rule).map(|r| r.target.as_str()).unwrap_or("DIRECT")
}

/// The node traffic leaves from, by name; None when it is blocked.
pub fn exit_of(s: &State, src: &Src) -> Option<String> {
    match target(s, src) {
        "REJECT" => None,
        "DIRECT" => Some("直连".into()),
        g => Some(s.resolve(g).map(|n| if n.name == "DIRECT" { "直连".into() } else { n.name.clone() })?),
    }
}

pub fn mid_label(t: &str) -> &str {
    match t {
        "DIRECT" => "直连",
        "REJECT" => "拦截",
        t => t,
    }
}

pub fn hue(target: &str) -> usize {
    match target {
        "流媒体" => 0,
        "节点选择" => 1,
        "AI 服务" => 2,
        "电报" => 3,
        "REJECT" => 5,
        _ => 4,
    }
}

#[derive(Default, Clone, Copy)]
struct Rect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

impl Rect {
    fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x && x <= self.x + self.w && y >= self.y && y <= self.y + self.h
    }
}

/// One source's path through the picture: its band at each of the four
/// edges it crosses.
struct Band {
    hue: usize,
    left: (f64, f64),
    mid_in: (f64, f64),
    mid_out: Option<(f64, f64)>,
    exit: Option<(f64, f64)>,
}

struct Layout {
    src: Vec<Rect>,
    mids: Vec<(String, Rect)>,
    exits: Vec<(String, Rect)>,
    bands: Vec<Band>,
    bar_x: f64,
    mid_x: f64,
    mid_w: f64,
    exit_x: f64,
}

const TOP: f64 = 40.0;
const BOTTOM: f64 = 12.0;

/// Spreads slots of the given heights down the column, centred, with gaps
/// that grow when there is room but never past `max_gap`.
fn spread(heights: &[f64], top: f64, avail: f64, gap: f64, max_gap: f64) -> Vec<f64> {
    let sum: f64 = heights.iter().sum();
    let n = heights.len().max(1) as f64;
    let g = if n > 1.0 { ((avail - sum) / (n - 1.0)).clamp(gap, max_gap) } else { 0.0 };
    let total = sum + g * (n - 1.0);
    let mut y = top + ((avail - total) / 2.0).max(0.0);
    heights
        .iter()
        .map(|h| {
            let at = y;
            y += h + g;
            at
        })
        .collect()
}

fn layout(s: &State, srcs: &[Src], order: &[usize], w: f64, h: f64) -> Layout {
    let bar_x = (w * 0.24).clamp(190.0, 300.0);
    let mid_w = 150.0;
    let mid_x = w * 0.52 - mid_w / 2.0;
    let exit_x = w * 0.80;
    let avail = h - TOP - BOTTOM;

    let max_rate = srcs.iter().map(|s| s.rate).fold(1.0, f64::max);
    let thick: Vec<f64> = srcs.iter().map(|x| (x.rate / max_rate * 96.0).max(3.0)).collect();

    // Middle column: targets in the order their sources appear.
    let mut mids: Vec<String> = Vec::new();
    for &i in order {
        let t = target(s, &srcs[i]).to_owned();
        if !mids.contains(&t) {
            mids.push(t);
        }
    }
    // Right column: exits in the order the middle column reaches them,
    // which keeps ribbons from crossing more than they must.
    let mut exits: Vec<String> = Vec::new();
    for m in &mids {
        for &i in order {
            if target(s, &srcs[i]) == m {
                if let Some(e) = exit_of(s, &srcs[i]) {
                    if !exits.contains(&e) {
                        exits.push(e);
                    }
                }
            }
        }
    }

    let src_h: Vec<f64> = order.iter().map(|&i| (thick[i] + 10.0).max(40.0)).collect();
    let src_y = spread(&src_h, TOP, avail, 6.0, 22.0);
    let mid_sum =
        |m: &String| -> f64 { order.iter().filter(|&&i| target(s, &srcs[i]) == m).map(|&i| thick[i] + 1.0).sum() };
    let mid_h: Vec<f64> = mids.iter().map(|m| (mid_sum(m) + 20.0).max(56.0)).collect();
    let mid_y = spread(&mid_h, TOP, avail, 14.0, 36.0);
    let exit_sum = |e: &String| -> f64 {
        order.iter().filter(|&&i| exit_of(s, &srcs[i]).as_ref() == Some(e)).map(|&i| thick[i] + 1.0).sum()
    };
    let exit_h: Vec<f64> = exits.iter().map(|e| (exit_sum(e)).max(44.0)).collect();
    let exit_y = spread(&exit_h, TOP, avail, 22.0, 60.0);

    let mut src_rects = vec![Rect::default(); srcs.len()];
    let mut bands: Vec<Option<Band>> = (0..srcs.len()).map(|_| None).collect();
    let mut mid_fill: Vec<f64> =
        mids.iter().enumerate().map(|(k, m)| mid_y[k] + (mid_h[k] - mid_sum(m)) / 2.0).collect();
    let mut exit_fill: Vec<f64> =
        exits.iter().enumerate().map(|(k, e)| exit_y[k] + (exit_h[k] - exit_sum(e)) / 2.0).collect();

    for (slot, &i) in order.iter().enumerate() {
        let t = thick[i];
        src_rects[i] = Rect { x: 0.0, y: src_y[slot], w: bar_x + 8.0, h: src_h[slot] };
        let ly = src_y[slot] + (src_h[slot] - t) / 2.0;
        let target = target(s, &srcs[i]);
        let m = mids.iter().position(|m| m == target).unwrap();
        let my = mid_fill[m];
        mid_fill[m] += t + 1.0;
        let (mid_out, exit) = match exit_of(s, &srcs[i]) {
            Some(e) => {
                let k = exits.iter().position(|x| *x == e).unwrap();
                let ey = exit_fill[k];
                exit_fill[k] += t + 1.0;
                (Some((my, my + t)), Some((ey, ey + t)))
            }
            None => (None, None),
        };
        bands[i] = Some(Band { hue: hue(target), left: (ly, ly + t), mid_in: (my, my + t), mid_out, exit });
    }

    Layout {
        src: src_rects,
        mids: mids
            .into_iter()
            .enumerate()
            .map(|(k, m)| (m, Rect { x: mid_x, y: mid_y[k], w: mid_w, h: mid_h[k] }))
            .collect(),
        exits: exits
            .into_iter()
            .enumerate()
            .map(|(k, e)| (e, Rect { x: exit_x, y: exit_y[k], w: w - exit_x, h: exit_h[k] }))
            .collect(),
        bands: bands.into_iter().map(|b| b.unwrap()).collect(),
        bar_x,
        mid_x,
        mid_w,
        exit_x,
    }
}

fn hit(l: &Layout, x: f64, y: f64) -> Sel {
    if let Some(i) = l.src.iter().position(|r| r.contains(x, y)) {
        return Sel::Src(i);
    }
    if let Some((m, _)) = l.mids.iter().find(|(_, r)| r.contains(x, y)) {
        return Sel::Group(m.clone());
    }
    if let Some((e, _)) = l.exits.iter().find(|(_, r)| r.contains(x, y)) {
        return Sel::Exit(e.clone());
    }
    Sel::None
}

/// Whether source `i` is on the path of the selection.
fn lit(sel: &Sel, s: &State, srcs: &[Src], i: usize) -> bool {
    match sel {
        Sel::None => true,
        Sel::Src(j) => *j == i,
        Sel::Group(g) => passes(s, target(s, &srcs[i]), g),
        Sel::Exit(e) => exit_of(s, &srcs[i]).as_deref() == Some(e.as_str()),
    }
}

/// Whether traffic sent to `from` goes through group `g`, following
/// groups that use other groups (电报 uses 节点选择).
fn passes(s: &State, from: &str, g: &str) -> bool {
    let mut at = from.to_owned();
    for _ in 0..8 {
        if at == g {
            return true;
        }
        match s.group(&at).and_then(|x| x.current()) {
            Some(n) if n.group => at = n.name.clone(),
            _ => return false,
        }
    }
    false
}

pub struct Flow {
    pub area: gtk::DrawingArea,
    pub sel: Rc<RefCell<Sel>>,
}

pub fn build(app: &App, on_select: impl Fn(&Sel) + 'static) -> Flow {
    let area = gtk::DrawingArea::builder().hexpand(true).vexpand(true).build();
    area.add_css_class("flow");
    let srcs = Rc::new(sources());
    // Targets by their total traffic, busiest first and blocked last;
    // sources by their own traffic within each.
    let order: Rc<Vec<usize>> = Rc::new(app.read(|s| {
        let mut totals: Vec<(String, f64)> = Vec::new();
        for x in srcs.iter() {
            let t = target(s, x).to_owned();
            match totals.iter_mut().find(|(n, _)| *n == t) {
                Some(e) => e.1 += x.rate,
                None => totals.push((t, x.rate)),
            }
        }
        let total = |t: &str| totals.iter().find(|(n, _)| n == t).map(|(_, v)| *v).unwrap_or(0.0);
        let mut o: Vec<usize> = (0..srcs.len()).collect();
        o.sort_by(|&a, &b| {
            let (ta, tb) = (target(s, &srcs[a]), target(s, &srcs[b]));
            (ta == "REJECT")
                .cmp(&(tb == "REJECT"))
                .then(total(tb).total_cmp(&total(ta)))
                .then(ta.cmp(tb))
                .then(srcs[b].rate.total_cmp(&srcs[a].rate))
        });
        o
    }));
    let sel = Rc::new(RefCell::new(Sel::None));
    let hover = Rc::new(RefCell::new(Sel::None));

    {
        let (a, srcs, order, sel, hover) = (app.clone(), srcs.clone(), order.clone(), sel.clone(), hover.clone());
        area.set_draw_func(move |area, cr, w, h| {
            a.read(|s| {
                let l = layout(s, &srcs, &order, w as f64, h as f64);
                let active = match &*hover.borrow() {
                    Sel::None => sel.borrow().clone(),
                    h => h.clone(),
                };
                draw(area, cr, s, &srcs, &l, &active, &sel.borrow(), w as f64);
            })
        });
    }

    let click = gtk::GestureClick::new();
    {
        let (a, srcs, order, sel, area_c) = (app.clone(), srcs.clone(), order.clone(), sel.clone(), area.clone());
        click.connect_released(move |_, _, x, y| {
            let new = a.read(|s| {
                let l = layout(s, &srcs, &order, area_c.width() as f64, area_c.height() as f64);
                hit(&l, x, y)
            });
            let new = if *sel.borrow() == new { Sel::None } else { new };
            *sel.borrow_mut() = new.clone();
            on_select(&new);
            area_c.queue_draw();
        });
    }
    area.add_controller(click);

    let motion = gtk::EventControllerMotion::new();
    {
        let (a, srcs, order, area_c) = (app.clone(), srcs.clone(), order.clone(), area.clone());
        let hover = hover.clone();
        let hover_m = hover.clone();
        motion.connect_motion(move |_, x, y| {
            let new = a.read(|s| {
                let l = layout(s, &srcs, &order, area_c.width() as f64, area_c.height() as f64);
                hit(&l, x, y)
            });
            if *hover_m.borrow() != new {
                *hover_m.borrow_mut() = new;
                area_c.set_cursor_from_name(if *hover_m.borrow() == Sel::None { None } else { Some("pointer") });
                area_c.queue_draw();
            }
        });
        let (hover, area_c) = (hover.clone(), area.clone());
        motion.connect_leave(move |_| {
            *hover.borrow_mut() = Sel::None;
            area_c.queue_draw();
        });
    }
    area.add_controller(motion);

    let area_w = area.downgrade();
    app.watch(move |_| {
        if let Some(a) = area_w.upgrade() {
            a.queue_draw();
        }
    });
    Flow { area, sel }
}

fn text(area: &gtk::DrawingArea, cr: &gtk::cairo::Context, s: &str, size: f64, weight: pango::Weight) -> pango::Layout {
    let layout = area.create_pango_layout(Some(s));
    let mut font = pango::FontDescription::new();
    font.set_absolute_size(size * pango::SCALE as f64);
    font.set_weight(weight);
    layout.set_font_description(Some(&font));
    let attrs = pango::AttrList::new();
    attrs.insert(pango::AttrFontFeatures::new("tnum"));
    layout.set_attributes(Some(&attrs));
    pangocairo::functions::update_layout(cr, &layout);
    layout
}

fn size(l: &pango::Layout) -> (f64, f64) {
    let (w, h) = l.pixel_size();
    (w as f64, h as f64)
}

fn round_rect(cr: &gtk::cairo::Context, r: Rect, rad: f64) {
    cr.new_sub_path();
    cr.arc(r.x + r.w - rad, r.y + rad, rad, -FRAC_PI_2, 0.0);
    cr.arc(r.x + r.w - rad, r.y + r.h - rad, rad, 0.0, FRAC_PI_2);
    cr.arc(r.x + rad, r.y + r.h - rad, rad, FRAC_PI_2, PI);
    cr.arc(r.x + rad, r.y + rad, rad, PI, 3.0 * FRAC_PI_2);
    cr.close_path();
}

fn ribbon(cr: &gtk::cairo::Context, x0: f64, a: (f64, f64), x1: f64, b: (f64, f64)) {
    let mx = (x0 + x1) / 2.0;
    cr.move_to(x0, a.0);
    cr.curve_to(mx, a.0, mx, b.0, x1, b.0);
    cr.line_to(x1, b.1);
    cr.curve_to(mx, b.1, mx, a.1, x0, a.1);
    cr.close_path();
}

#[allow(clippy::too_many_arguments)]
fn draw(
    area: &gtk::DrawingArea,
    cr: &gtk::cairo::Context,
    s: &State,
    srcs: &[Src],
    l: &Layout,
    active: &Sel,
    chosen: &Sel,
    w: f64,
) {
    let fg = area.color();
    let (fr, fg_, fb) = (fg.red() as f64, fg.green() as f64, fg.blue() as f64);
    let ink = |a: f64| cr.set_source_rgba(fr, fg_, fb, a);
    let dark = adw::StyleManager::default().is_dark();
    let any = *active != Sel::None;

    // Column headings.
    let head = |t: &str, x: f64, align: f64| {
        let lay = text(area, cr, t, 11.0, pango::Weight::Bold);
        let (tw, _) = size(&lay);
        ink(0.45);
        cr.move_to(x - tw * align, 10.0);
        pangocairo::functions::show_layout(cr, &lay);
    };
    head("正在用网络的", l.bar_x - 12.0, 1.0);
    head("交给", l.mid_x + l.mid_w / 2.0, 0.5);
    head("从这里出去", l.exit_x + 16.0, 0.0);

    // Ribbons first, so boxes and bars sit on top of them.
    for (i, b) in l.bands.iter().enumerate() {
        let on = lit(active, s, srcs, i);
        let (r, g, bl) = HUES[b.hue];
        let alpha = if !any {
            0.30
        } else if on {
            0.55
        } else {
            0.07
        };
        cr.set_source_rgba(r, g, bl, if dark { alpha * 1.15 } else { alpha });
        ribbon(cr, l.bar_x + 6.0, b.left, l.mid_x, b.mid_in);
        let _ = cr.fill();
        if let (Some(o), Some(e)) = (b.mid_out, b.exit) {
            ribbon(cr, l.mid_x + l.mid_w, o, l.exit_x, e);
            let _ = cr.fill();
        }
    }

    // Sources: bar plus host and app, right-aligned against the bar.
    for (i, x) in srcs.iter().enumerate() {
        let on = !any || lit(active, s, srcs, i);
        let r = l.src[i];
        let b = &l.bands[i];
        let (hr, hg, hb) = HUES[b.hue];
        cr.set_source_rgba(hr, hg, hb, if on { 1.0 } else { 0.25 });
        round_rect(
            cr,
            Rect { x: l.bar_x, y: b.left.0, w: 6.0, h: b.left.1 - b.left.0 },
            2.0_f64.min((b.left.1 - b.left.0) / 2.0),
        );
        let _ = cr.fill();

        let picked = *chosen == Sel::Src(i);
        let name = text(area, cr, x.host, 13.5, if picked { pango::Weight::Bold } else { pango::Weight::Medium });
        let rate = if x.rate > 0.0 {
            let (v, u) = crate::chart::rate(x.rate);
            format!("{} · {v} {u}", x.app)
        } else {
            x.app.to_owned()
        };
        let sub = text(area, cr, &rate, 11.5, pango::Weight::Normal);
        let ((nw, nh), (sw, sh)) = (size(&name), size(&sub));
        let cy = r.y + r.h / 2.0 - (nh + sh) / 2.0;
        ink(if on { 0.92 } else { 0.3 });
        cr.move_to(l.bar_x - 12.0 - nw, cy);
        pangocairo::functions::show_layout(cr, &name);
        ink(if on { 0.5 } else { 0.2 });
        cr.move_to(l.bar_x - 12.0 - sw, cy + nh);
        pangocairo::functions::show_layout(cr, &sub);
    }

    // Groups: a box per target, named, with the node it uses now.
    for (m, r) in &l.mids {
        let on = !any
            || match active {
                Sel::Group(g) => g == m,
                Sel::Src(i) => target(s, &srcs[*i]) == m,
                Sel::Exit(_) => (0..srcs.len()).any(|i| lit(active, s, srcs, i) && target(s, &srcs[i]) == m),
                Sel::None => true,
            };
        let picked = *chosen == Sel::Group(m.clone());
        let (hr, hg, hb) = HUES[hue(m)];
        round_rect(cr, *r, 10.0);
        if dark {
            cr.set_source_rgba(0.17, 0.17, 0.19, 1.0);
        } else {
            cr.set_source_rgba(1.0, 1.0, 1.0, 1.0);
        }
        let _ = cr.fill_preserve();
        cr.set_source_rgba(
            hr,
            hg,
            hb,
            if picked {
                0.9
            } else if on {
                0.35
            } else {
                0.12
            },
        );
        cr.set_line_width(if picked { 2.0 } else { 1.0 });
        let _ = cr.stroke();

        let title = text(area, cr, mid_label(m), 14.0, pango::Weight::Bold);
        let pick = match m.as_str() {
            "REJECT" => format!("今天 {} 次", crate::model::group_digits(s.blocked_today)),
            "DIRECT" => "不经过代理".to_owned(),
            g => crate::window::pick_text(s, g),
        };
        let sub = text(area, cr, &pick, 11.5, pango::Weight::Normal);
        sub.set_width(((l.mid_w - 24.0) * pango::SCALE as f64) as i32);
        sub.set_ellipsize(pango::EllipsizeMode::Middle);
        let ((_, th), (_, sh)) = (size(&title), size(&sub));
        let cy = r.y + r.h / 2.0 - (th + sh) / 2.0;
        ink(if on { 0.95 } else { 0.35 });
        cr.move_to(r.x + 12.0, cy);
        pangocairo::functions::show_layout(cr, &title);
        ink(if on { 0.55 } else { 0.25 });
        cr.move_to(r.x + 12.0, cy + th);
        pangocairo::functions::show_layout(cr, &sub);
    }

    // Exits: a bar and the node's name with its latency.
    for (e, r) in &l.exits {
        let on = !any || (0..srcs.len()).any(|i| lit(active, s, srcs, i) && exit_of(s, &srcs[i]).as_ref() == Some(e));
        let picked = *chosen == Sel::Exit(e.clone());
        let bands: Vec<&Band> =
            l.bands.iter().filter(|b| b.exit.map(|x| x.0 >= r.y && x.1 <= r.y + r.h).unwrap_or(false)).collect();
        let (top, bot) =
            bands.iter().fold((f64::MAX, f64::MIN), |(t, b), x| (t.min(x.exit.unwrap().0), b.max(x.exit.unwrap().1)));
        ink(if on { 0.55 } else { 0.18 });
        if top < bot {
            round_rect(cr, Rect { x: l.exit_x, y: top, w: 6.0, h: bot - top }, 2.0_f64.min((bot - top) / 2.0));
            let _ = cr.fill();
        }
        let delay = node_delay(s, e);
        let name = text(area, cr, e, 14.0, if picked { pango::Weight::Heavy } else { pango::Weight::Bold });
        let detail = match (e.as_str(), delay) {
            ("直连", _) => "本机网络".to_owned(),
            (_, Some(d)) => format!("{d} ms"),
            (_, None) => "超时".to_owned(),
        };
        let sub = text(area, cr, &detail, 11.5, pango::Weight::Medium);
        let ((_, nh), (_, sh)) = (size(&name), size(&sub));
        let cy = r.y + r.h / 2.0 - (nh + sh) / 2.0;
        ink(if on { 0.95 } else { 0.3 });
        cr.move_to(l.exit_x + 16.0, cy);
        pangocairo::functions::show_layout(cr, &name);
        match delay.filter(|_| e != "直连") {
            Some(d) => {
                let (dr, dg, db) = delay_color(d);
                cr.set_source_rgba(dr, dg, db, if on { 1.0 } else { 0.35 });
            }
            None => ink(if on { 0.5 } else { 0.2 }),
        }
        cr.move_to(l.exit_x + 16.0, cy + nh);
        pangocairo::functions::show_layout(cr, &sub);
    }
    let _ = w;
}

pub fn node_delay(s: &State, name: &str) -> Option<u32> {
    s.groups.iter().flat_map(|g| g.nodes.iter()).find(|n| n.name == name && !n.group).and_then(|n| n.delay)
}
