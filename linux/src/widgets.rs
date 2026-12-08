//! The few custom-drawn pieces: where a plain label would hide the
//! information, these show it. Everything else stays stock Adwaita.

use adw::prelude::*;

use crate::ui::{hbox, label, vbox};

pub fn delay_color(ms: u32) -> (f64, f64, f64) {
    match ms {
        0..=120 => (0.18, 0.65, 0.40),
        121..=300 => (0.85, 0.60, 0.10),
        _ => (0.85, 0.27, 0.25),
    }
}

fn rgba(c: gtk::gdk::RGBA, a: f64) -> (f64, f64, f64, f64) {
    (c.red() as f64, c.green() as f64, c.blue() as f64, a)
}

/// Latency on a log scale: 10 ms fills the bar, 500 ms and up leave a sliver.
pub fn latency_bar(delay: Option<u32>) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::builder().content_width(56).content_height(4).valign(gtk::Align::Center).build();
    set_latency(&area, delay);
    area
}

pub fn set_latency(area: &gtk::DrawingArea, delay: Option<u32>) {
    area.set_draw_func(move |a, cr, w, h| {
        let (w, h) = (w as f64, h as f64);
        let r = h / 2.0;
        let pill = |x: f64, width: f64| {
            cr.new_sub_path();
            cr.arc(x + r, r, r, std::f64::consts::FRAC_PI_2, 3.0 * std::f64::consts::FRAC_PI_2);
            cr.arc(x + width - r, r, r, -std::f64::consts::FRAC_PI_2, std::f64::consts::FRAC_PI_2);
            cr.close_path();
        };
        let (fr, fg, fb, _) = rgba(a.color(), 0.0);
        cr.set_source_rgba(fr, fg, fb, 0.1);
        pill(0.0, w);
        let _ = cr.fill();
        if let Some(ms) = delay {
            let t = 1.0 - ((ms.max(10) as f64).log10() - 1.0) / 1.7;
            let width = (w * t.clamp(0.08, 1.0)).max(h);
            let (r_, g_, b_) = delay_color(ms);
            cr.set_source_rgb(r_, g_, b_);
            pill(0.0, width);
            let _ = cr.fill();
        }
    });
    area.queue_draw();
}

/// The last few measurements of one node, as a small line.
pub fn sparkline(values: Vec<f64>) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::builder().content_width(120).content_height(28).valign(gtk::Align::Center).build();
    area.set_draw_func(move |a, cr, w, h| {
        if values.len() < 2 {
            return;
        }
        let (w, h) = (w as f64, h as f64 - 4.0);
        let max = values.iter().cloned().fold(1.0, f64::max) * 1.1;
        let pts: Vec<(f64, f64)> = values
            .iter()
            .enumerate()
            .map(|(i, v)| (w * i as f64 / (values.len() - 1) as f64, 2.0 + h - h * v / max))
            .collect();
        let (r, g, b, _) = rgba(a.color(), 0.0);
        cr.set_source_rgba(r, g, b, 0.45);
        cr.set_line_width(1.5);
        cr.set_line_join(gtk::cairo::LineJoin::Round);
        cr.move_to(pts[0].0, pts[0].1);
        for p in &pts[1..] {
            cr.line_to(p.0, p.1);
        }
        let _ = cr.stroke();
        let last = pts[pts.len() - 1];
        cr.arc(last.0 - 2.5, last.1, 2.5, 0.0, std::f64::consts::TAU);
        let (cr_, cg, cb) = delay_color(*values.last().unwrap() as u32);
        cr.set_source_rgb(cr_, cg, cb);
        let _ = cr.fill();
    });
    area
}

/// Shares are told apart by how much ink they carry, not by hue: the
/// first is full ink, later ones fade, direct is faintest. Blocked is the
/// one place the signal colour appears.
fn tone(ink: &gtk::gdk::RGBA, cr: &gtk::cairo::Context, i: usize) {
    if i == 5 {
        cr.set_source_rgb(0.89, 0.27, 0.11);
        return;
    }
    let a = [1.0, 0.58, 0.36, 0.24, 0.14][i.min(4)];
    cr.set_source_rgba(ink.red() as f64, ink.green() as f64, ink.blue() as f64, a);
}

/// One stacked bar for "where did today's traffic go".
pub fn share_bar(parts: Vec<(f64, usize)>) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::builder().content_height(10).hexpand(true).build();
    area.set_draw_func(move |area, cr, w, h| {
        let ink = area.color();
        let (w, h) = (w as f64, h as f64);
        let total: f64 = parts.iter().map(|p| p.0).sum::<f64>().max(1.0);
        let gap = 3.0;
        let usable = w - gap * (parts.len().saturating_sub(1)) as f64;
        let r = h / 2.0;
        let mut x = 0.0;
        for (i, (v, hue)) in parts.iter().enumerate() {
            let width = (usable * v / total).max(h);
            tone(&ink, cr, *hue);
            let (left, right) = (i == 0, i == parts.len() - 1);
            cr.new_sub_path();
            let rl = if left { r } else { 1.5 };
            let rr = if right { r } else { 1.5 };
            cr.arc(x + width - rr, rr, rr, -std::f64::consts::FRAC_PI_2, 0.0);
            cr.arc(x + width - rr, h - rr, rr, 0.0, std::f64::consts::FRAC_PI_2);
            cr.arc(x + rl, h - rl, rl, std::f64::consts::FRAC_PI_2, std::f64::consts::PI);
            cr.arc(x + rl, rl, rl, std::f64::consts::PI, 3.0 * std::f64::consts::FRAC_PI_2);
            cr.close_path();
            let _ = cr.fill();
            x += width + gap;
        }
    });
    area
}

pub fn swatch(hue: usize) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::builder().content_width(10).content_height(10).valign(gtk::Align::Center).build();
    area.set_draw_func(move |area, cr, _, _| {
        tone(&area.color(), cr, hue);
        cr.arc(5.0, 5.0, 4.0, 0.0, std::f64::consts::TAU);
        let _ = cr.fill();
    });
    area
}

pub fn dot(delay: Option<u32>) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::builder().content_width(8).content_height(8).valign(gtk::Align::Center).build();
    set_dot(&area, delay);
    area
}

pub fn set_dot(area: &gtk::DrawingArea, delay: Option<u32>) {
    area.set_draw_func(move |a, cr, _, _| {
        match delay {
            Some(ms) => {
                let (r, g, b) = delay_color(ms);
                cr.set_source_rgb(r, g, b);
            }
            None => {
                let (r, g, b, _) = rgba(a.color(), 0.0);
                cr.set_source_rgba(r, g, b, 0.25);
            }
        }
        cr.arc(4.0, 4.0, 3.0, 0.0, std::f64::consts::TAU);
        let _ = cr.fill();
    });
    area.queue_draw();
}

/// A route drawn as stops on a line: where a URL enters, which rule
/// catches it, which group and which node carry it out.
pub struct Route {
    pub widget: gtk::Overlay,
    stops: gtk::Box,
}

impl Route {
    pub fn new() -> Self {
        // One continuous track behind the stops; each stop masks it with a
        // ring of window colour so the dots read as stations on a line.
        let track = gtk::DrawingArea::new();
        track.set_draw_func(|a, cr, w, _| {
            let (r, g, b, _) = rgba(a.color(), 0.0);
            cr.set_source_rgba(r, g, b, 0.16);
            cr.set_line_width(2.0);
            cr.move_to(6.0, 6.0);
            cr.line_to(w as f64 - 6.0, 6.0);
            let _ = cr.stroke();
        });
        let stops = hbox(0);
        stops.set_homogeneous(true);
        let widget = gtk::Overlay::builder().child(&track).build();
        widget.add_overlay(&stops);
        widget.set_measure_overlay(&stops, true);
        widget.add_css_class("route");
        Self { widget, stops }
    }

    /// Each stop is (caption, value, emphasis).
    pub fn set(&self, stops: &[(String, String, bool)]) {
        while let Some(c) = self.stops.first_child() {
            self.stops.remove(&c);
        }
        let last = stops.len().saturating_sub(1);
        for (i, (caption, value, strong)) in stops.iter().enumerate() {
            let (align, x) = match i {
                0 => (gtk::Align::Start, 0.0),
                i if i == last => (gtk::Align::End, 1.0),
                _ => (gtk::Align::Center, 0.5),
            };
            let stop = vbox(6);
            let mark = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            mark.add_css_class("route-stop");
            mark.set_halign(align);
            let cap = label(caption, &["route-caption"]);
            let val = label(value, &["route-value"]);
            if *strong {
                mark.add_css_class("strong");
                val.add_css_class("strong");
            }
            cap.set_xalign(x);
            val.set_xalign(x);
            val.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
            stop.append(&mark);
            stop.append(&cap);
            stop.append(&val);
            self.stops.append(&stop);
        }
    }
}

/// Segmented control in the style libadwaita 1.7 gives AdwToggleGroup,
/// built from toggle buttons so it works on 1.5.
pub fn segmented(labels: &[&str]) -> (gtk::Box, Vec<gtk::ToggleButton>) {
    let b = hbox(2);
    b.add_css_class("segmented");
    b.set_homogeneous(true);
    let mut buttons: Vec<gtk::ToggleButton> = Vec::new();
    for l in labels {
        let t = gtk::ToggleButton::with_label(l);
        if let Some(first) = buttons.first() {
            t.set_group(Some(first));
        }
        b.append(&t);
        buttons.push(t);
    }
    (b, buttons)
}
