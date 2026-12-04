use gtk4::prelude::*;
use gtk4::{Align, Box as GtkBox, Button, Grid, Label, Orientation};

use crate::monitor::{HistoryBuffer, SeriesStats, SystemSnapshot};
use crate::ui::charts::{ChartSeries, LineChart};
use crate::ui::theme::{AMBER, LAVENDER, PASTEL_BLUE, SAGE};

struct HistoryCard {
    chart: LineChart,
    current_pill: Label,
    stats_label: Label,
}

pub struct MonitoringPage {
    pub root: GtkBox,
    sample_pill: Label,
    pub pause_button: Button,
    pub clear_button: Button,
    cpu_card: HistoryCard,
    ram_card: HistoryCard,
    nvidia_card: HistoryCard,
    intel_card: HistoryCard,
}

impl MonitoringPage {
    pub fn new() -> Self {
        let root = GtkBox::new(Orientation::Vertical, 18);
        root.set_margin_top(20);
        root.set_margin_bottom(24);
        root.set_margin_start(24);
        root.set_margin_end(24);

        // Header + Controls
        let header_row = GtkBox::new(Orientation::Horizontal, 12);
        let title_box = GtkBox::new(Orientation::Vertical, 4);
        title_box.set_hexpand(true);
        let title = Label::new(Some("Resource Monitoring"));
        title.set_halign(Align::Start);
        title.add_css_class("airm-page-title");
        let subtitle = Label::new(Some(
            "Rolling utilization history across CPU, memory, and GPU accelerators",
        ));
        subtitle.set_halign(Align::Start);
        subtitle.add_css_class("airm-page-subtitle");
        title_box.append(&title);
        title_box.append(&subtitle);

        let controls = GtkBox::new(Orientation::Horizontal, 8);
        controls.set_valign(Align::Center);

        let sample_pill = Label::new(Some("0 samples"));
        sample_pill.add_css_class("airm-pill");
        sample_pill.add_css_class("airm-pill-muted");

        let pause_button = Button::with_label("Pause");
        pause_button.add_css_class("airm-button");

        let clear_button = Button::with_label("Clear History");
        clear_button.add_css_class("airm-button");

        controls.append(&sample_pill);
        controls.append(&pause_button);
        controls.append(&clear_button);

        header_row.append(&title_box);
        header_row.append(&controls);
        root.append(&header_row);

        // 2x2 Grid of History Charts
        let grid = Grid::new();
        grid.set_row_spacing(14);
        grid.set_column_spacing(14);
        grid.set_column_homogeneous(true);
        grid.set_row_homogeneous(true);
        grid.set_vexpand(true);

        let (cpu_widget, cpu_card) = build_history_card("CPU Usage History", "airm-pill-lavender");
        let (ram_widget, ram_card) = build_history_card("RAM Usage History", "airm-pill-sage");
        let (nv_widget, nvidia_card) =
            build_history_card("NVIDIA GPU Usage History", "airm-pill-blue");
        let (intel_widget, intel_card) =
            build_history_card("Intel Integrated GPU History", "airm-pill-amber");

        grid.attach(&cpu_widget, 0, 0, 1, 1);
        grid.attach(&ram_widget, 1, 0, 1, 1);
        grid.attach(&nv_widget, 0, 1, 1, 1);
        grid.attach(&intel_widget, 1, 1, 1, 1);
        root.append(&grid);

        Self {
            root,
            sample_pill,
            pause_button,
            clear_button,
            cpu_card,
            ram_card,
            nvidia_card,
            intel_card,
        }
    }

    pub fn set_paused_ui(&self, paused: bool) {
        if paused {
            self.pause_button.set_label("Resume");
            self.pause_button.add_css_class("selected");
        } else {
            self.pause_button.set_label("Pause");
            self.pause_button.remove_css_class("selected");
        }
    }

    pub fn update(&self, snapshot: Option<&SystemSnapshot>, history: &HistoryBuffer) {
        self.sample_pill
            .set_text(&format!("{} / 120 samples", history.len()));

        // CPU
        update_series_card(
            &self.cpu_card,
            history.cpu_stats(),
            history.cpu.iter().copied().map(Some).collect(),
            LAVENDER,
            None,
            None,
        );

        // RAM
        let ram_extra = snapshot.map(|s| {
            let gb = 1024.0 * 1024.0 * 1024.0;
            format!(
                "{:.2} / {:.2} GB",
                s.memory.used as f64 / gb,
                s.memory.total as f64 / gb
            )
        });
        update_series_card(
            &self.ram_card,
            history.ram_stats(),
            history.ram.iter().copied().map(Some).collect(),
            SAGE,
            ram_extra.as_deref(),
            None,
        );

        // NVIDIA GPU
        let nv_err = snapshot.and_then(|s| s.nvidia.as_ref().err());
        let nv_has_any = history.nvidia_gpu.iter().any(|v| v.is_some());
        let nv_msg = if !nv_has_any {
            nv_err.map(|e| format!("NVIDIA GPU unavailable: {}", first_line(e)))
        } else {
            None
        };
        let nv_extra = snapshot.and_then(|s| {
            s.nvidia
                .as_ref()
                .ok()
                .map(|n| format!("{} / {} MiB · {:.0}°C", n.memory_used, n.memory_total, n.temperature))
        });
        update_series_card(
            &self.nvidia_card,
            history.nvidia_stats(),
            history.nvidia_gpu.iter().copied().collect(),
            PASTEL_BLUE,
            nv_extra.as_deref(),
            nv_msg,
        );

        // Intel GPU
        let intel_err = snapshot.and_then(|s| s.intel.as_ref().err());
        let intel_has_any = history.intel_gpu.iter().any(|v| v.is_some());
        let intel_msg = if !intel_has_any {
            intel_err.map(|e| format!("Intel GPU unavailable: {}", first_line(e)))
        } else {
            None
        };
        let intel_extra = snapshot.and_then(|s| {
            s.intel
                .as_ref()
                .ok()
                .map(|i| format!("Pkg {:.1} W · RC6 {:.0}%", i.package_power, i.rc6))
        });
        update_series_card(
            &self.intel_card,
            history.intel_stats(),
            history.intel_gpu.iter().copied().collect(),
            AMBER,
            intel_extra.as_deref(),
            intel_msg,
        );
    }
}

fn build_history_card(title_text: &str, pill_class: &str) -> (GtkBox, HistoryCard) {
    let card = GtkBox::new(Orientation::Vertical, 10);
    card.add_css_class("airm-card");

    let header = GtkBox::new(Orientation::Horizontal, 8);
    let title = Label::new(Some(title_text));
    title.set_halign(Align::Start);
    title.set_hexpand(true);
    title.add_css_class("airm-section-title");

    let current_pill = Label::new(Some("--"));
    current_pill.add_css_class("airm-pill");
    current_pill.add_css_class(pill_class);

    header.append(&title);
    header.append(&current_pill);

    let stats_label = Label::new(Some("Waiting for samples..."));
    stats_label.set_halign(Align::Start);
    stats_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    stats_label.add_css_class("airm-caption");

    let chart_wrap = GtkBox::new(Orientation::Vertical, 0);
    chart_wrap.add_css_class("airm-chart-box");
    chart_wrap.set_vexpand(true);
    let chart = LineChart::new(190, true);
    chart.area.set_vexpand(true);
    chart_wrap.append(&chart.area);

    card.append(&header);
    card.append(&stats_label);
    card.append(&chart_wrap);

    (
        card,
        HistoryCard {
            chart,
            current_pill,
            stats_label,
        },
    )
}

fn update_series_card(
    card: &HistoryCard,
    stats: Option<SeriesStats>,
    values: Vec<Option<f64>>,
    color: (f64, f64, f64),
    extra: Option<&str>,
    empty_message: Option<String>,
) {
    match stats {
        Some(st) => {
            card.current_pill.set_text(&format!("{:.1}%", st.current));
            let base = format!(
                "Avg {:.1}% · Peak {:.1}% · {} pts",
                st.average, st.peak, st.samples
            );
            if let Some(ext) = extra {
                card.stats_label.set_text(&format!("{base} · {ext}"));
            } else {
                card.stats_label.set_text(&base);
            }
        }
        None => {
            card.current_pill.set_text("N/A");
            if let Some(msg) = &empty_message {
                card.stats_label.set_text(msg);
            } else {
                card.stats_label.set_text("No samples recorded yet");
            }
        }
    }

    card.chart.update(
        vec![ChartSeries {
            values,
            color,
            fill: true,
        }],
        empty_message,
    );
}

fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or(text).trim()
}
