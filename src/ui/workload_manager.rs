use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{Align, Box as GtkBox, Button, DropDown, Label, Orientation, StringList};

use crate::system::telemetry::ProcessTelemetry;

#[derive(Clone, Copy, PartialEq, Eq)]
enum OrchestrationMode {
    Auto,
    Manual,
}

pub struct WorkloadManagerPage {
    pub root: GtkBox,
    mode: Rc<Cell<OrchestrationMode>>,
    priorities: Rc<RefCell<HashMap<u32, u32>>>,
    mode_status_label: Label,
    workload_rows_box: GtkBox,
    count_pill: Label,
}

impl WorkloadManagerPage {
    pub fn new() -> Self {
        let root = GtkBox::new(Orientation::Vertical, 18);
        root.set_margin_top(20);
        root.set_margin_bottom(24);
        root.set_margin_start(24);
        root.set_margin_end(24);

        // Page Header
        let header = GtkBox::new(Orientation::Vertical, 4);
        let title = Label::new(Some("Workload Manager"));
        title.set_halign(Align::Start);
        title.add_css_class("airm-page-title");
        let subtitle = Label::new(Some(
            "Preliminary orchestration view for detected AI/ML workloads",
        ));
        subtitle.set_halign(Align::Start);
        subtitle.add_css_class("airm-page-subtitle");
        header.append(&title);
        header.append(&subtitle);
        root.append(&header);

        // Explicit Placeholder Notice Banner
        let notice = GtkBox::new(Orientation::Horizontal, 12);
        notice.add_css_class("airm-banner-preview");
        let notice_text_box = GtkBox::new(Orientation::Vertical, 2);
        notice_text_box.set_hexpand(true);
        let notice_title = Label::new(Some("Preliminary Interface (UI Placeholder)"));
        notice_title.set_halign(Align::Start);
        notice_title.add_css_class("airm-section-title");
        let notice_desc = Label::new(Some(
            "Detected workloads below are live from system telemetry. Mode selection and priority indicators are UI placeholders and do not yet modify OS/GPU scheduling.",
        ));
        notice_desc.set_halign(Align::Start);
        notice_desc.set_wrap(true);
        notice_desc.add_css_class("airm-caption");
        notice_text_box.append(&notice_title);
        notice_text_box.append(&notice_desc);

        let notice_pill = Label::new(Some("Preview"));
        notice_pill.set_valign(Align::Center);
        notice_pill.add_css_class("airm-pill");
        notice_pill.add_css_class("airm-pill-lavender");
        notice.append(&notice_text_box);
        notice.append(&notice_pill);
        root.append(&notice);

        // Orchestration Mode Card (Auto vs Manual)
        let mode_card = GtkBox::new(Orientation::Vertical, 12);
        mode_card.add_css_class("airm-card");

        let mode_top = GtkBox::new(Orientation::Horizontal, 10);
        let mode_title = Label::new(Some("Orchestration Mode"));
        mode_title.set_halign(Align::Start);
        mode_title.set_hexpand(true);
        mode_title.add_css_class("airm-section-title");

        let btn_auto = Button::with_label("Auto Mode");
        btn_auto.add_css_class("airm-button");
        btn_auto.add_css_class("airm-button-sage");
        btn_auto.add_css_class("selected");

        let btn_manual = Button::with_label("Manual Mode");
        btn_manual.add_css_class("airm-button");

        let toggle_group = GtkBox::new(Orientation::Horizontal, 8);
        toggle_group.append(&btn_auto);
        toggle_group.append(&btn_manual);

        mode_top.append(&mode_title);
        mode_top.append(&toggle_group);
        mode_card.append(&mode_top);

        let mode_status_label = Label::new(Some(
            "Auto Mode selected (UI placeholder): designed to balance training and inference priorities automatically when scheduler integration is enabled.",
        ));
        mode_status_label.set_halign(Align::Start);
        mode_status_label.set_wrap(true);
        mode_status_label.add_css_class("airm-caption");
        mode_card.append(&mode_status_label);

        root.append(&mode_card);

        // Detected Workloads & Priority Indicators Card
        let list_card = GtkBox::new(Orientation::Vertical, 12);
        list_card.add_css_class("airm-card");
        list_card.set_vexpand(true);

        let list_header = GtkBox::new(Orientation::Horizontal, 8);
        let list_title = Label::new(Some("Detected AI/ML Workloads & Priority Indicators"));
        list_title.set_halign(Align::Start);
        list_title.set_hexpand(true);
        list_title.add_css_class("airm-section-title");

        let count_pill = Label::new(Some("0 workloads"));
        count_pill.add_css_class("airm-pill");
        count_pill.add_css_class("airm-pill-sage");
        list_header.append(&list_title);
        list_header.append(&count_pill);
        list_card.append(&list_header);

        let workload_rows_box = GtkBox::new(Orientation::Vertical, 10);
        list_card.append(&workload_rows_box);
        root.append(&list_card);

        let mode = Rc::new(Cell::new(OrchestrationMode::Auto));
        let priorities = Rc::new(RefCell::new(HashMap::new()));

        // Wire Auto / Manual toggles
        {
            let mode_ref = Rc::clone(&mode);
            let status_ref = mode_status_label.clone();
            let auto_c = btn_auto.clone();
            let manual_c = btn_manual.clone();
            btn_auto.connect_clicked(move |_| {
                mode_ref.set(OrchestrationMode::Auto);
                auto_c.add_css_class("selected");
                manual_c.remove_css_class("selected");
                status_ref.set_text(
                    "Auto Mode selected (UI placeholder): designed to balance training and inference priorities automatically when scheduler integration is enabled.",
                );
            });
        }
        {
            let mode_ref = Rc::clone(&mode);
            let status_ref = mode_status_label.clone();
            let auto_c = btn_auto.clone();
            let manual_c = btn_manual.clone();
            btn_manual.connect_clicked(move |_| {
                mode_ref.set(OrchestrationMode::Manual);
                manual_c.add_css_class("selected");
                auto_c.remove_css_class("selected");
                status_ref.set_text(
                    "Manual Mode selected (UI placeholder): per-workload priority indicators below can be adjusted locally for preview.",
                );
            });
        }

        Self {
            root,
            mode,
            priorities,
            mode_status_label,
            workload_rows_box,
            count_pill,
        }
    }

    pub fn update(&self, processes: &[ProcessTelemetry]) {
        let mut workloads: Vec<_> = processes
            .iter()
            .filter(|p| p.heuristic_label.is_some())
            .collect();
        workloads.sort_by(|a, b| b.cpu_usage_percent.total_cmp(&a.cpu_usage_percent));

        self.count_pill.set_text(&format!(
            "{} workload{}",
            workloads.len(),
            if workloads.len() == 1 { "" } else { "s" }
        ));

        while let Some(child) = self.workload_rows_box.first_child() {
            self.workload_rows_box.remove(&child);
        }

        if workloads.is_empty() {
            let empty = GtkBox::new(Orientation::Vertical, 4);
            empty.add_css_class("airm-card-subtle");
            let msg = Label::new(Some("No active AI/ML workloads to manage."));
            msg.set_halign(Align::Start);
            msg.add_css_class("airm-card-title");
            let hint = Label::new(Some(
                "Start a workload such as `python torch_training.py` or `python yolo_inference.py` and it will appear here automatically.",
            ));
            hint.set_halign(Align::Start);
            hint.set_wrap(true);
            hint.add_css_class("airm-caption");
            empty.append(&msg);
            empty.append(&hint);
            self.workload_rows_box.append(&empty);
            return;
        }

        let is_manual = self.mode.get() == OrchestrationMode::Manual;
        let _ = &self.mode_status_label;

        for proc_item in workloads {
            let pid = proc_item.pid;
            let row = GtkBox::new(Orientation::Horizontal, 12);
            row.add_css_class("airm-proc-row");
            row.add_css_class("ai-workload");

            let info_box = GtkBox::new(Orientation::Vertical, 3);
            info_box.set_hexpand(true);

            let top_line = GtkBox::new(Orientation::Horizontal, 8);
            let name = Label::new(Some(&proc_item.process_name));
            name.set_halign(Align::Start);
            name.add_css_class("airm-section-title");

            let kind = proc_item.heuristic_label.as_deref().unwrap_or("AI/ML");
            let kind_pill = Label::new(Some(kind));
            kind_pill.add_css_class("airm-pill");
            if kind == "AI Inference" {
                kind_pill.add_css_class("airm-pill-sage");
            } else {
                kind_pill.add_css_class("airm-pill-lavender");
            }

            top_line.append(&name);
            top_line.append(&kind_pill);

            let stats = Label::new(Some(&format!(
                "PID {} · CPU {:.1}% · Memory {:.1} MB",
                pid,
                proc_item.cpu_usage_percent,
                proc_item.memory_bytes as f64 / (1024.0 * 1024.0)
            )));
            stats.set_halign(Align::Start);
            stats.add_css_class("airm-caption");

            info_box.append(&top_line);
            info_box.append(&stats);

            // Priority indicator (UI placeholder)
            let default_idx = if kind == "AI Inference" { 0 } else { 1 };
            let saved_idx = *self
                .priorities
                .borrow()
                .get(&pid)
                .unwrap_or(&default_idx);

            let priority_label = Label::new(Some(match saved_idx {
                0 => "Priority: High (UI)",
                1 => "Priority: Balanced (UI)",
                _ => "Priority: Background (UI)",
            }));
            priority_label.set_valign(Align::Center);
            priority_label.add_css_class("airm-pill");
            priority_label.add_css_class(match saved_idx {
                0 => "airm-pill-sage",
                1 => "airm-pill-blue",
                _ => "airm-pill-muted",
            });

            let prio_options = StringList::new(&["High", "Balanced", "Background"]);
            let prio_dropdown = DropDown::new(Some(prio_options), gtk4::Expression::NONE);
            prio_dropdown.set_selected(saved_idx);
            prio_dropdown.set_sensitive(is_manual);
            prio_dropdown.set_valign(Align::Center);
            prio_dropdown.add_css_class("airm-dropdown");

            let prio_map = Rc::clone(&self.priorities);
            let prio_pill_c = priority_label.clone();
            prio_dropdown.connect_selected_notify(move |dd| {
                let idx = dd.selected();
                prio_map.borrow_mut().insert(pid, idx);
                for cls in ["airm-pill-sage", "airm-pill-blue", "airm-pill-muted"] {
                    prio_pill_c.remove_css_class(cls);
                }
                match idx {
                    0 => {
                        prio_pill_c.set_text("Priority: High (UI)");
                        prio_pill_c.add_css_class("airm-pill-sage");
                    }
                    1 => {
                        prio_pill_c.set_text("Priority: Balanced (UI)");
                        prio_pill_c.add_css_class("airm-pill-blue");
                    }
                    _ => {
                        prio_pill_c.set_text("Priority: Background (UI)");
                        prio_pill_c.add_css_class("airm-pill-muted");
                    }
                }
            });

            row.append(&info_box);
            row.append(&priority_label);
            row.append(&prio_dropdown);
            self.workload_rows_box.append(&row);
        }
    }
}
