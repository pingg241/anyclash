//! The throughput curve on the overview: the last 90 seconds, download
//! filled in the accent colour, upload as a quiet line on the same scale.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;

const SAMPLES: usize = 90;

/// Bytes per second, (down, up).
pub type Samples = Rc<RefCell<VecDeque<(f64, f64)>>>;

/// Repeatable noise in 0..1 for a given second.
fn grain(t: f64) -> f64 {
    ((t * 12.9898).sin() * 43_758.545).fract().abs()
}

/// Demo traffic: bursts on a steady stream with some per-second grain, so
/// the curve has the texture of real browsing and repeats between runs.
fn wave(t: f64) -> (f64, f64) {
    let burst = ((t * 0.21).sin() * 0.5 + 0.5).powi(3);
    let down = 1.6e6 + 1.1e6 * (t * 0.07).sin() + 3.2e6 * burst + 0.9e6 * grain(t).powi(2);
    let up = 0.22e6 + 0.12e6 * (t * 0.13 + 1.0).sin() + 0.25e6 * burst + 0.1e6 * grain(t + 0.5).powi(2);
    (down.max(0.0), up.max(0.0))
}

pub fn build(on_tick: impl Fn(f64, f64) + 'static) -> gtk::DrawingArea {
    let samples: Samples = Rc::new(RefCell::new((0..SAMPLES).map(|i| wave(i as f64)).collect()));
    let area = gtk::DrawingArea::builder().content_height(150).hexpand(true).build();

    let s = samples.clone();
    area.set_draw_func(move |area, cr, w, h| draw(area, cr, w as f64, h as f64, &s.borrow()));

    let (d, u) = *samples.borrow().back().unwrap();
    on_tick(d, u);

    let mut t = SAMPLES as f64;
    let weak = area.downgrade();
    glib::timeout_add_local(std::time::Duration::from_secs(1), move || {
        let Some(area) = weak.upgrade() else { return glib::ControlFlow::Break };
        let next = wave(t);
        t += 1.0;
        let mut s = samples.borrow_mut();
        s.pop_front();
        s.push_back(next);
        on_tick(next.0, next.1);
        area.queue_draw();
        glib::ControlFlow::Continue
    });
    area
}

fn draw(area: &gtk::DrawingArea, cr: &gtk::cairo::Context, w: f64, h: f64, s: &VecDeque<(f64, f64)>) {
    let dark = adw::StyleManager::default().is_dark();
    let accent = if dark { (0.56, 0.61, 1.0) } else { (0.30, 0.37, 0.84) };
    let fg = area.color();

    let top = 6.0;
    let bottom = h - 1.0;
    let max = s.iter().map(|p| p.0).fold(1.0, f64::max) * 1.12;
    let x = |i: usize| (w - 4.0) * i as f64 / (s.len() - 1) as f64; // room for the end dot
    let y = |v: f64| bottom - (bottom - top) * v / max;

    let trace = |values: &mut dyn Iterator<Item = f64>| {
        let pts: Vec<(f64, f64)> = values.enumerate().map(|(i, v)| (x(i), y(v))).collect();
        cr.move_to(pts[0].0, pts[0].1);
        // Catmull-Rom through the samples: smooth without flattening each
        // sample into a step, and never overshooting far between neighbours.
        let at = |i: isize| pts[i.clamp(0, pts.len() as isize - 1) as usize];
        for i in 0..pts.len() as isize - 1 {
            let (p0, p1, p2, p3) = (at(i - 1), at(i), at(i + 1), at(i + 2));
            let c1 = (p1.0 + (p2.0 - p0.0) / 6.0, p1.1 + (p2.1 - p0.1) / 6.0);
            let c2 = (p2.0 - (p3.0 - p1.0) / 6.0, p2.1 - (p3.1 - p1.1) / 6.0);
            cr.curve_to(c1.0, c1.1, c2.0, c2.1, p2.0, p2.1);
        }
        *pts.last().unwrap()
    };

    // Baseline.
    cr.set_source_rgba(fg.red() as f64, fg.green() as f64, fg.blue() as f64, 0.1);
    cr.set_line_width(1.0);
    cr.move_to(0.0, bottom + 0.5);
    cr.line_to(w, bottom + 0.5);
    let _ = cr.stroke();

    // Download: filled area.
    let end = trace(&mut s.iter().map(|p| p.0));
    let line = cr.copy_path().expect("path");
    cr.line_to(w, bottom);
    cr.line_to(0.0, bottom);
    cr.close_path();
    let fill = gtk::cairo::LinearGradient::new(0.0, top, 0.0, bottom);
    fill.add_color_stop_rgba(0.0, accent.0, accent.1, accent.2, if dark { 0.32 } else { 0.22 });
    fill.add_color_stop_rgba(1.0, accent.0, accent.1, accent.2, 0.0);
    let _ = cr.set_source(&fill);
    let _ = cr.fill();
    cr.append_path(&line);
    cr.set_source_rgb(accent.0, accent.1, accent.2);
    cr.set_line_width(2.0);
    cr.set_line_join(gtk::cairo::LineJoin::Round);
    let _ = cr.stroke();

    // Upload: thin line.
    trace(&mut s.iter().map(|p| p.1));
    cr.set_source_rgba(fg.red() as f64, fg.green() as f64, fg.blue() as f64, 0.35);
    cr.set_line_width(1.5);
    let _ = cr.stroke();

    // "Now" marker.
    cr.arc(end.0, end.1, 3.5, 0.0, std::f64::consts::TAU);
    cr.set_source_rgb(accent.0, accent.1, accent.2);
    let _ = cr.fill();
}

/// 4.2 MB/s → ("4.2", "MB/s")
pub fn rate(bps: f64) -> (String, &'static str) {
    match bps {
        b if b >= 1e9 => (format!("{:.1}", b / 1e9), "GB/s"),
        b if b >= 1e6 => (format!("{:.1}", b / 1e6), "MB/s"),
        b if b >= 1e3 => (format!("{:.0}", b / 1e3), "KB/s"),
        b => (format!("{b:.0}"), "B/s"),
    }
}
