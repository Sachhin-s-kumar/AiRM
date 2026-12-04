use std::cell::RefCell;
use std::rc::Rc;

use gtk4::cairo;
use gtk4::prelude::*;
use gtk4::DrawingArea;

use crate::ui::theme::TEXT_MUTED;

#[derive(Clone)]
pub struct ChartSeries {
    pub values: Vec<Option<f64>>,
    pub color: (f64, f64, f64),
    pub fill: bool,
}

#[derive(Clone, Default)]
pub struct ChartState {
    pub series: Vec<ChartSeries>,
    pub empty_message: Option<String>,
}

pub struct LineChart {
    pub area: DrawingArea,
    state: Rc<RefCell<ChartState>>,
}

impl LineChart {
    pub fn new(min_height: i32, show_axes: bool) -> Self {
        let area = DrawingArea::new();
        area.set_content_height(min_height);
        area.set_hexpand(true);
        area.set_vexpand(false);

        let state = Rc::new(RefCell::new(ChartState::default()));
        let draw_state = Rc::clone(&state);

        area.set_draw_func(move |_, cr, width, height| {
            let st = draw_state.borrow();
            draw_chart(cr, width as f64, height as f64, &st, show_axes);
        });

        Self { area, state }
    }

    pub fn update(&self, series: Vec<ChartSeries>, empty_message: Option<String>) {
        {
            let mut st = self.state.borrow_mut();
            st.series = series;
            st.empty_message = empty_message;
        }
        self.area.queue_draw();
    }
}

fn draw_chart(
    cr: &cairo::Context,
    width: f64,
    height: f64,
    state: &ChartState,
    show_axes: bool,
) {
    if width <= 4.0 || height <= 4.0 {
        return;
    }

    let left_pad = if show_axes { 36.0 } else { 4.0 };
    let right_pad = if show_axes { 10.0 } else { 4.0 };
    let top_pad = if show_axes { 10.0 } else { 4.0 };
    let bottom_pad = if show_axes { 14.0 } else { 4.0 };

    let plot_w = (width - left_pad - right_pad).max(1.0);
    let plot_h = (height - top_pad - bottom_pad).max(1.0);

    if show_axes {
        cr.select_font_face("Sans", cairo::FontSlant::Normal, cairo::FontWeight::Normal);
        cr.set_font_size(10.0);

        for pct in [0.0, 25.0, 50.0, 75.0, 100.0] {
            let y = top_pad + plot_h * (1.0 - pct / 100.0);

            cr.set_source_rgba(0.925, 0.910, 0.882, 0.06);
            cr.set_line_width(1.0);
            cr.move_to(left_pad, y);
            cr.line_to(left_pad + plot_w, y);
            let _ = cr.stroke();

            cr.set_source_rgba(TEXT_MUTED.0, TEXT_MUTED.1, TEXT_MUTED.2, 0.85);
            let label = format!("{:.0}%", pct);
            cr.move_to(2.0, y + 3.5);
            let _ = cr.show_text(&label);
        }
    }

    if let Some(msg) = &state.empty_message {
        cr.select_font_face("Sans", cairo::FontSlant::Normal, cairo::FontWeight::Normal);
        cr.set_font_size(12.0);
        if let Ok(extents) = cr.text_extents(msg) {
            let x = left_pad + (plot_w - extents.width()) / 2.0;
            let y = top_pad + (plot_h + extents.height()) / 2.0;
            cr.set_source_rgba(TEXT_MUTED.0, TEXT_MUTED.1, TEXT_MUTED.2, 0.90);
            cr.move_to(x.max(left_pad + 4.0), y);
            let _ = cr.show_text(msg);
        }
        return;
    }

    for series in &state.series {
        let len = series.values.len();
        if len == 0 {
            continue;
        }

        // Collect contiguous segments of `Some(value)` so missing samples create clean breaks.
        let mut segments: Vec<Vec<(f64, f64)>> = Vec::new();
        let mut current = Vec::new();

        for (idx, maybe_val) in series.values.iter().enumerate() {
            if let Some(val) = maybe_val {
                let clamped = val.clamp(0.0, 100.0);
                let x = if len == 1 {
                    left_pad + plot_w
                } else {
                    left_pad + (idx as f64 / (len - 1) as f64) * plot_w
                };
                let y = top_pad + plot_h * (1.0 - clamped / 100.0);
                current.push((x, y));
            } else if !current.is_empty() {
                segments.push(std::mem::take(&mut current));
            }
        }
        if !current.is_empty() {
            segments.push(current);
        }

        let (r, g, b) = series.color;
        let bottom_y = top_pad + plot_h;

        for seg in &segments {
            if seg.len() == 1 {
                let (x, y) = seg[0];
                cr.set_source_rgba(r, g, b, 0.95);
                cr.arc(x, y, 2.8, 0.0, std::f64::consts::TAU);
                let _ = cr.fill();
                continue;
            }

            if series.fill {
                let pattern = cairo::LinearGradient::new(0.0, top_pad, 0.0, bottom_y);
                pattern.add_color_stop_rgba(0.0, r, g, b, 0.24);
                pattern.add_color_stop_rgba(1.0, r, g, b, 0.02);

                cr.move_to(seg[0].0, bottom_y);
                for (x, y) in seg {
                    cr.line_to(*x, *y);
                }
                cr.line_to(seg[seg.len() - 1].0, bottom_y);
                cr.close_path();
                let _ = cr.set_source(&pattern);
                let _ = cr.fill();
            }

            cr.set_source_rgba(r, g, b, 0.95);
            cr.set_line_width(if show_axes { 2.2 } else { 1.8 });
            cr.set_line_join(cairo::LineJoin::Round);
            cr.set_line_cap(cairo::LineCap::Round);
            cr.move_to(seg[0].0, seg[0].1);
            for (x, y) in seg.iter().skip(1) {
                cr.line_to(*x, *y);
            }
            let _ = cr.stroke();
        }

        if show_axes
            && let Some(last_seg) = segments.last()
            && let Some((lx, ly)) = last_seg.last()
        {
            cr.set_source_rgba(r, g, b, 1.0);
            cr.arc(*lx, *ly, 3.2, 0.0, std::f64::consts::TAU);
            let _ = cr.fill();
        }
    }
}
