use gtk4::prelude::*;
use gtk4::{Align, Box as GtkBox, Grid, Label, Orientation, ProgressBar};

use crate::monitor::{HistoryBuffer, SystemSnapshot};
use crate::ui::charts::{ChartSeries, LineChart};
use crate::ui::theme::{AMBER, LAVENDER, PASTEL_BLUE, SAGE};

struct MetricCardWidgets {
    value: Label,
    detail: Label,
    badge: Label,
    progress: ProgressBar,
    sparkline: Option<LineChart>,
}

pub struct OverviewPage {
    pub root: GtkBox,
    status_banner: GtkBox,
    status_title: Label,
    status_detail: Label,
    status_pill: Label,
    cpu_card: MetricCardWidgets,
    ram_card: MetricCardWidgets,
    nvidia_card: MetricCardWidgets,
    vram_card: MetricCardWidgets,
    temp_card: MetricCardWidgets,
    intel_card: MetricCardWidgets,
    workloads_list: GtkBox,
    workloads_count_pill: Label,
    trends_chart: LineChart,
}

impl OverviewPage {
    pub fn new() -> Self {
        let root = GtkBox::new(Orientation::Vertical, 18);
        root.set_margin_top(20);
        root.set_margin_bottom(24);
        root.set_margin_start(24);
        root.set_margin_end(24);

        // Page Header
        let header = GtkBox::new(Orientation::Vertical, 4);
        let title = Label::new(Some("System Overview"));
        title.set_halign(Align::Start);
        title.add_css_class("airm-page-title");
        let subtitle = Label::new(Some(
            "Real-time compute, memory, GPU telemetry, and AI/ML workload status",
        ));
        subtitle.set_halign(Align::Start);
        subtitle.add_css_class("airm-page-subtitle");
        header.append(&title);
        header.append(&subtitle);
        root.append(&header);

        // Overall System Status Banner
        let status_banner = GtkBox::new(Orientation::Horizontal, 12);
        status_banner.add_css_class("airm-banner-healthy");
        let status_text_box = GtkBox::new(Orientation::Vertical, 2);
        status_text_box.set_hexpand(true);
        let status_title = Label::new(Some("Initializing telemetry..."));
        status_title.set_halign(Align::Start);
        status_title.add_css_class("airm-section-title");
        let status_detail = Label::new(Some("Waiting for first monitoring snapshot from backend."));
        status_detail.set_halign(Align::Start);
        status_detail.set_wrap(true);
        status_detail.add_css_class("airm-caption");
        status_text_box.append(&status_title);
        status_text_box.append(&status_detail);

        let status_pill = Label::new(Some("Starting"));
        status_pill.set_valign(Align::Center);
        status_pill.add_css_class("airm-pill");
        status_pill.add_css_class("airm-pill-sage");
        status_banner.append(&status_text_box);
        status_banner.append(&status_pill);
        root.append(&status_banner);

        // 3x2 Metric Cards Grid
        let grid = Grid::new();
        grid.set_row_spacing(14);
        grid.set_column_spacing(14);
        grid.set_column_homogeneous(true);

        let (cpu_widget, cpu_card) = build_metric_card("CPU Usage", "lavender", true);
        let (ram_widget, ram_card) = build_metric_card("RAM Usage", "sage", true);
        let (nvidia_widget, nvidia_card) = build_metric_card("NVIDIA GPU", "blue", true);
        let (vram_widget, vram_card) = build_metric_card("VRAM Consumption", "blue", false);
        let (temp_widget, temp_card) = build_metric_card("GPU Temperature", "amber", false);
        let (intel_widget, intel_card) = build_metric_card("Intel Integrated GPU", "amber", true);

        grid.attach(&cpu_widget, 0, 0, 1, 1);
        grid.attach(&ram_widget, 1, 0, 1, 1);
        grid.attach(&nvidia_widget, 2, 0, 1, 1);
        grid.attach(&vram_widget, 0, 1, 1, 1);
        grid.attach(&temp_widget, 1, 1, 1, 1);
        grid.attach(&intel_widget, 2, 1, 1, 1);
        root.append(&grid);

        // Lower Split: Detected AI/ML Workloads + Combined Trends Chart
        let lower_grid = Grid::new();
        lower_grid.set_column_spacing(14);
        lower_grid.set_row_spacing(14);
        lower_grid.set_column_homogeneous(true);

        // Detected AI/ML Workloads Card
        let workloads_card = GtkBox::new(Orientation::Vertical, 12);
        workloads_card.add_css_class("airm-card");
        workloads_card.set_vexpand(true);

        let workloads_header = GtkBox::new(Orientation::Horizontal, 8);
        let workloads_title = Label::new(Some("Detected AI/ML Workloads"));
        workloads_title.set_halign(Align::Start);
        workloads_title.set_hexpand(true);
        workloads_title.add_css_class("airm-section-title");
        let workloads_count_pill = Label::new(Some("0 active"));
        workloads_count_pill.add_css_class("airm-pill");
        workloads_count_pill.add_css_class("airm-pill-lavender");
        workloads_header.append(&workloads_title);
        workloads_header.append(&workloads_count_pill);
        workloads_card.append(&workloads_header);

        let workloads_list = GtkBox::new(Orientation::Vertical, 8);
        workloads_card.append(&workloads_list);

        // Combined Trends Chart Card
        let trends_card = GtkBox::new(Orientation::Vertical, 12);
        trends_card.add_css_class("airm-card");
        trends_card.set_vexpand(true);

        let trends_header = GtkBox::new(Orientation::Horizontal, 8);
        let trends_title = Label::new(Some("Resource Trends"));
        trends_title.set_halign(Align::Start);
        trends_title.set_hexpand(true);
        trends_title.add_css_class("airm-section-title");
        trends_header.append(&trends_title);

        let legend = GtkBox::new(Orientation::Horizontal, 10);
        legend.append(&legend_pill("CPU", "airm-pill-lavender"));
        legend.append(&legend_pill("RAM", "airm-pill-sage"));
        legend.append(&legend_pill("NVIDIA", "airm-pill-blue"));
        legend.append(&legend_pill("Intel", "airm-pill-amber"));
        trends_header.append(&legend);
        trends_card.append(&trends_header);

        let trends_box = GtkBox::new(Orientation::Vertical, 0);
        trends_box.add_css_class("airm-chart-box");
        let trends_chart = LineChart::new(175, true);
        trends_box.append(&trends_chart.area);
        trends_card.append(&trends_box);

        lower_grid.attach(&workloads_card, 0, 0, 1, 1);
        lower_grid.attach(&trends_card, 1, 0, 1, 1);
        root.append(&lower_grid);

        Self {
            root,
            status_banner,
            status_title,
            status_detail,
            status_pill,
            cpu_card,
            ram_card,
            nvidia_card,
            vram_card,
            temp_card,
            intel_card,
            workloads_list,
            workloads_count_pill,
            trends_chart,
        }
    }

    pub fn update(&self, snapshot: &SystemSnapshot, history: &HistoryBuffer) {
        // System Status Banner
        let ai_count = snapshot.ai_workload_count();
        let total_procs = snapshot.processes.len();

        self.status_banner.remove_css_class("airm-banner-healthy");
        self.status_banner.remove_css_class("airm-banner-warning");
        self.status_pill.remove_css_class("airm-pill-sage");
        self.status_pill.remove_css_class("airm-pill-amber");

        if snapshot.warnings.is_empty() {
            self.status_banner.add_css_class("airm-banner-healthy");
            self.status_pill.add_css_class("airm-pill-sage");
            self.status_pill.set_text("Healthy");
            self.status_title.set_text("System Operating Normally");
            self.status_detail.set_text(&format!(
                "No resource pressure detected · {} processes tracked · {} AI/ML workload{} active",
                total_procs,
                ai_count,
                if ai_count == 1 { "" } else { "s" }
            ));
        } else {
            self.status_banner.add_css_class("airm-banner-warning");
            self.status_pill.add_css_class("airm-pill-amber");
            self.status_pill.set_text("Resource Pressure");
            self.status_title.set_text(&format!(
                "{} Resource Warning{}",
                snapshot.warnings.len(),
                if snapshot.warnings.len() == 1 { "" } else { "s" }
            ));
            self.status_detail.set_text(&snapshot.warnings.join(" · "));
        }

        // CPU Card
        let cpu = snapshot.cpu_usage as f64;
        self.cpu_card.value.set_text(&format!("{:.1}%", cpu));
        self.cpu_card
            .detail
            .set_text(&format!("{} active processes sampled", total_procs));
        self.cpu_card
            .progress
            .set_fraction((cpu / 100.0).clamp(0.0, 1.0));
        set_pill_state(
            &self.cpu_card.badge,
            if cpu > 85.0 { "High" } else { "Normal" },
            if cpu > 85.0 {
                "airm-pill-amber"
            } else {
                "airm-pill-lavender"
            },
        );
        if let Some(spark) = &self.cpu_card.sparkline {
            let vals = history.cpu.iter().copied().map(Some).collect();
            spark.update(
                vec![ChartSeries {
                    values: vals,
                    color: LAVENDER,
                    fill: true,
                }],
                None,
            );
        }

        // RAM Card
        let gb = 1024.0 * 1024.0 * 1024.0;
        let used_gb = snapshot.memory.used as f64 / gb;
        let total_gb = snapshot.memory.total as f64 / gb;
        let avail_gb = snapshot.memory.available as f64 / gb;
        let ram_pct = snapshot.memory.usage_percent;

        self.ram_card.value.set_text(&format!("{:.1}%", ram_pct));
        self.ram_card.detail.set_text(&format!(
            "{:.2} / {:.2} GB used · {:.2} GB free",
            used_gb, total_gb, avail_gb
        ));
        self.ram_card
            .progress
            .set_fraction((ram_pct / 100.0).clamp(0.0, 1.0));
        set_pill_state(
            &self.ram_card.badge,
            if ram_pct > 85.0 { "High" } else { "Normal" },
            if ram_pct > 85.0 {
                "airm-pill-amber"
            } else {
                "airm-pill-sage"
            },
        );
        if let Some(spark) = &self.ram_card.sparkline {
            let vals = history.ram.iter().copied().map(Some).collect();
            spark.update(
                vec![ChartSeries {
                    values: vals,
                    color: SAGE,
                    fill: true,
                }],
                None,
            );
        }

        // NVIDIA GPU, VRAM, Temperature Cards
        match &snapshot.nvidia {
            Ok(nv) => {
                self.nvidia_card
                    .value
                    .set_text(&format!("{}%", nv.utilization));
                self.nvidia_card
                    .detail
                    .set_text(&format!("Power draw: {:.2} W", nv.power_draw));
                self.nvidia_card
                    .progress
                    .set_fraction((nv.utilization as f64 / 100.0).clamp(0.0, 1.0));
                set_pill_state(
                    &self.nvidia_card.badge,
                    if nv.utilization > 90 { "Heavy" } else { "Online" },
                    if nv.utilization > 90 {
                        "airm-pill-amber"
                    } else {
                        "airm-pill-blue"
                    },
                );
                if let Some(spark) = &self.nvidia_card.sparkline {
                    let vals = history.nvidia_gpu.iter().copied().collect();
                    spark.update(
                        vec![ChartSeries {
                            values: vals,
                            color: PASTEL_BLUE,
                            fill: true,
                        }],
                        None,
                    );
                }

                // VRAM Card
                let vram_pct = if nv.memory_total > 0 {
                    (nv.memory_used as f64 / nv.memory_total as f64) * 100.0
                } else {
                    0.0
                };
                self.vram_card
                    .value
                    .set_text(&format!("{} MiB", nv.memory_used));
                self.vram_card.detail.set_text(&format!(
                    "{} / {} MiB ({:.1}%)",
                    nv.memory_used, nv.memory_total, vram_pct
                ));
                self.vram_card
                    .progress
                    .set_fraction((vram_pct / 100.0).clamp(0.0, 1.0));
                set_pill_state(
                    &self.vram_card.badge,
                    &format!("{:.0}%", vram_pct),
                    "airm-pill-blue",
                );

                // GPU Temperature Card
                let temp = nv.temperature;
                self.temp_card.value.set_text(&format!("{:.1} °C", temp));
                self.temp_card
                    .detail
                    .set_text(&format!("NVIDIA thermal sensor · {:.2} W", nv.power_draw));
                self.temp_card
                    .progress
                    .set_fraction(((temp as f64 - 20.0) / 75.0).clamp(0.0, 1.0));
                let (t_label, t_class) = if temp >= 82.0 {
                    ("Hot", "airm-pill-rose")
                } else if temp >= 70.0 {
                    ("Warm", "airm-pill-amber")
                } else {
                    ("Cool", "airm-pill-sage")
                };
                set_pill_state(&self.temp_card.badge, t_label, t_class);
            }
            Err(err) => {
                self.nvidia_card.value.set_text("Unavailable");
                self.nvidia_card.detail.set_text(&shorten_error(err));
                self.nvidia_card.progress.set_fraction(0.0);
                set_pill_state(&self.nvidia_card.badge, "Offline", "airm-pill-muted");
                if let Some(spark) = &self.nvidia_card.sparkline {
                    spark.update(vec![], Some("nvidia-smi unavailable".to_string()));
                }

                self.vram_card.value.set_text("Unavailable");
                self.vram_card.detail.set_text("No NVIDIA GPU telemetry");
                self.vram_card.progress.set_fraction(0.0);
                set_pill_state(&self.vram_card.badge, "Offline", "airm-pill-muted");

                self.temp_card.value.set_text("Unavailable");
                self.temp_card.detail.set_text("No NVIDIA GPU telemetry");
                self.temp_card.progress.set_fraction(0.0);
                set_pill_state(&self.temp_card.badge, "Offline", "airm-pill-muted");
            }
        }

        // Intel Integrated GPU Card
        match &snapshot.intel {
            Ok(igpu) => {
                self.intel_card
                    .value
                    .set_text(&format!("{:.1}%", igpu.render_usage));
                self.intel_card.detail.set_text(&format!(
                    "Blitter {:.1}% · Video {:.1}% · RC6 {:.1}%",
                    igpu.blitter_usage, igpu.video_usage, igpu.rc6
                ));
                self.intel_card
                    .progress
                    .set_fraction((igpu.render_usage / 100.0).clamp(0.0, 1.0));
                set_pill_state(
                    &self.intel_card.badge,
                    &format!("{:.1} W", igpu.gpu_power),
                    "airm-pill-amber",
                );
                if let Some(spark) = &self.intel_card.sparkline {
                    let vals = history.intel_gpu.iter().copied().collect();
                    spark.update(
                        vec![ChartSeries {
                            values: vals,
                            color: AMBER,
                            fill: true,
                        }],
                        None,
                    );
                }
            }
            Err(err) => {
                self.intel_card.value.set_text("Unavailable");
                let (badge_label, badge_class, detail_text, chart_msg) =
                    if err.contains("disabled") {
                        (
                            "Disabled",
                            "airm-pill-muted",
                            "Disabled in Settings".to_string(),
                            "Disabled in Settings".to_string(),
                        )
                    } else if err.contains("Permission denied") || err.contains("CAP_PERFMON") {
                        (
                            "Restricted",
                            "airm-pill-amber",
                            "Run: sudo setcap cap_perfmon+ep /usr/bin/intel_gpu_top".to_string(),
                            "PMU requires CAP_PERFMON".to_string(),
                        )
                    } else {
                        let short = shorten_error(err);
                        ("Unavailable", "airm-pill-muted", short.clone(), short)
                    };
                self.intel_card.detail.set_text(&detail_text);
                self.intel_card.progress.set_fraction(0.0);
                set_pill_state(&self.intel_card.badge, badge_label, badge_class);
                if let Some(spark) = &self.intel_card.sparkline {
                    spark.update(vec![], Some(chart_msg));
                }
            }
        }

        // Detected AI/ML Workloads Card
        while let Some(child) = self.workloads_list.first_child() {
            self.workloads_list.remove(&child);
        }

        let mut workloads: Vec<_> = snapshot
            .processes
            .iter()
            .filter(|p| p.heuristic_label.is_some())
            .collect();
        workloads.sort_by(|a, b| b.cpu_usage_percent.total_cmp(&a.cpu_usage_percent));

        self.workloads_count_pill
            .set_text(&format!("{} active", workloads.len()));

        if workloads.is_empty() {
            let empty = GtkBox::new(Orientation::Vertical, 4);
            empty.add_css_class("airm-card-subtle");
            let msg = Label::new(Some("No active AI/ML workloads detected."));
            msg.set_halign(Align::Start);
            msg.add_css_class("airm-card-title");
            let hint = Label::new(Some(
                "Launch a training or inference script (e.g. torch_training.py or yolo_inference.py) to observe it here.",
            ));
            hint.set_halign(Align::Start);
            hint.set_wrap(true);
            hint.add_css_class("airm-caption");
            empty.append(&msg);
            empty.append(&hint);
            self.workloads_list.append(&empty);
        } else {
            for proc_item in workloads.iter().take(6) {
                let row = GtkBox::new(Orientation::Horizontal, 10);
                row.add_css_class("airm-proc-row");
                row.add_css_class("ai-workload");

                let left = GtkBox::new(Orientation::Vertical, 2);
                left.set_hexpand(true);
                let name = Label::new(Some(&proc_item.process_name));
                name.set_halign(Align::Start);
                name.add_css_class("airm-section-title");
                let meta = Label::new(Some(&format!(
                    "PID {} · CPU {:.1}% · {:.1} MB",
                    proc_item.pid,
                    proc_item.cpu_usage_percent,
                    proc_item.memory_bytes as f64 / (1024.0 * 1024.0)
                )));
                meta.set_halign(Align::Start);
                meta.add_css_class("airm-caption");
                left.append(&name);
                left.append(&meta);

                let kind = proc_item.heuristic_label.as_deref().unwrap_or("AI/ML");
                let pill = Label::new(Some(kind));
                pill.set_valign(Align::Center);
                pill.add_css_class("airm-pill");
                if kind == "AI Inference" {
                    pill.add_css_class("airm-pill-sage");
                } else {
                    pill.add_css_class("airm-pill-lavender");
                }

                row.append(&left);
                row.append(&pill);
                self.workloads_list.append(&row);
            }
        }

        // Combined Trends Chart
        let mut series = vec![
            ChartSeries {
                values: history.cpu.iter().copied().map(Some).collect(),
                color: LAVENDER,
                fill: false,
            },
            ChartSeries {
                values: history.ram.iter().copied().map(Some).collect(),
                color: SAGE,
                fill: false,
            },
        ];
        if history.nvidia_gpu.iter().any(|v| v.is_some()) {
            series.push(ChartSeries {
                values: history.nvidia_gpu.iter().copied().collect(),
                color: PASTEL_BLUE,
                fill: false,
            });
        }
        if history.intel_gpu.iter().any(|v| v.is_some()) {
            series.push(ChartSeries {
                values: history.intel_gpu.iter().copied().collect(),
                color: AMBER,
                fill: false,
            });
        }
        self.trends_chart.update(series, None);
    }
}

fn build_metric_card(
    title_text: &str,
    accent: &str,
    with_sparkline: bool,
) -> (GtkBox, MetricCardWidgets) {
    let card = GtkBox::new(Orientation::Vertical, 10);
    card.add_css_class("airm-card");

    let top = GtkBox::new(Orientation::Horizontal, 8);
    let title = Label::new(Some(title_text));
    title.set_halign(Align::Start);
    title.set_hexpand(true);
    title.add_css_class("airm-card-title");

    let badge = Label::new(Some("--"));
    badge.add_css_class("airm-pill");
    badge.add_css_class(&format!("airm-pill-{accent}"));
    top.append(&title);
    top.append(&badge);

    let value = Label::new(Some("--"));
    value.set_halign(Align::Start);
    value.add_css_class("airm-metric-value");

    let detail = Label::new(Some("Waiting for telemetry..."));
    detail.set_halign(Align::Start);
    detail.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    detail.add_css_class("airm-caption");

    let progress = ProgressBar::new();
    progress.add_css_class("airm-progress");
    progress.add_css_class(accent);
    progress.set_fraction(0.0);

    card.append(&top);
    card.append(&value);
    card.append(&detail);
    card.append(&progress);

    let sparkline = if with_sparkline {
        let spark_wrap = GtkBox::new(Orientation::Vertical, 0);
        spark_wrap.add_css_class("airm-chart-box");
        let chart = LineChart::new(40, false);
        spark_wrap.append(&chart.area);
        card.append(&spark_wrap);
        Some(chart)
    } else {
        None
    };

    (
        card,
        MetricCardWidgets {
            value,
            detail,
            badge,
            progress,
            sparkline,
        },
    )
}

fn legend_pill(text: &str, class: &str) -> Label {
    let label = Label::new(Some(text));
    label.add_css_class("airm-pill");
    label.add_css_class(class);
    label
}

fn set_pill_state(pill: &Label, text: &str, active_class: &str) {
    for cls in [
        "airm-pill-lavender",
        "airm-pill-sage",
        "airm-pill-blue",
        "airm-pill-amber",
        "airm-pill-rose",
        "airm-pill-muted",
    ] {
        pill.remove_css_class(cls);
    }
    pill.add_css_class(active_class);
    pill.set_text(text);
}

fn shorten_error(err: &str) -> String {
    let first_line = err.lines().next().unwrap_or(err).trim();
    if first_line.is_empty() {
        "Telemetry source unavailable".to_string()
    } else {
        first_line.to_string()
    }
}
