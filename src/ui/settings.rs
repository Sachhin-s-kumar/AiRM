use std::sync::{Arc, Mutex};

use gtk4::prelude::*;
use gtk4::{Align, Box as GtkBox, DropDown, Label, Orientation, StringList, Switch};

use crate::monitor::{MonitorConfig, StorageStatus};

pub struct SettingsPage {
    pub root: GtkBox,
    storage_status_label: Label,
}

impl SettingsPage {
    pub fn new(
        config: Arc<Mutex<MonitorConfig>>,
        window: &libadwaita::ApplicationWindow,
    ) -> Self {
        let root = GtkBox::new(Orientation::Vertical, 18);
        root.set_margin_top(20);
        root.set_margin_bottom(24);
        root.set_margin_start(24);
        root.set_margin_end(24);

        // Header
        let header = GtkBox::new(Orientation::Vertical, 4);
        let title = Label::new(Some("Settings"));
        title.set_halign(Align::Start);
        title.add_css_class("airm-page-title");
        let subtitle = Label::new(Some(
            "Configure monitoring cadence, telemetry archiving, and visual density",
        ));
        subtitle.set_halign(Align::Start);
        subtitle.add_css_class("airm-page-subtitle");
        header.append(&title);
        header.append(&subtitle);
        root.append(&header);

        // Card 1: Monitoring Preferences
        let mon_card = GtkBox::new(Orientation::Vertical, 14);
        mon_card.add_css_class("airm-card");
        let mon_title = Label::new(Some("Monitoring Preferences"));
        mon_title.set_halign(Align::Start);
        mon_title.add_css_class("airm-section-title");
        mon_card.append(&mon_title);

        // Refresh Interval
        let interval_items = StringList::new(&["1.0 second", "2.0 seconds", "5.0 seconds"]);
        let interval_dd = DropDown::new(Some(interval_items), gtk4::Expression::NONE);
        interval_dd.add_css_class("airm-dropdown");
        interval_dd.set_valign(Align::Center);
        {
            let cfg_ref = Arc::clone(&config);
            interval_dd.connect_selected_notify(move |dd| {
                let ms = match dd.selected() {
                    0 => 1000,
                    1 => 2000,
                    _ => 5000,
                };
                if let Ok(mut guard) = cfg_ref.lock() {
                    guard.refresh_interval_ms = ms;
                }
            });
        }
        mon_card.append(&setting_row(
            "Refresh Interval",
            "How frequently CPU, RAM, processes, and GPU telemetry are sampled",
            &interval_dd,
        ));

        // Intel GPU Polling Toggle
        let intel_switch = Switch::new();
        intel_switch.set_active(true);
        intel_switch.set_valign(Align::Center);
        intel_switch.add_css_class("airm-switch");
        {
            let cfg_ref = Arc::clone(&config);
            intel_switch.connect_state_set(move |_, active| {
                if let Ok(mut guard) = cfg_ref.lock() {
                    guard.enable_intel_gpu = active;
                }
                gtk4::glib::Propagation::Proceed
            });
        }
        mon_card.append(&setting_row(
            "Intel Integrated GPU Polling",
            "Queries `intel_gpu_top` on `/dev/dri/card1` (requires CAP_PERFMON or root on Fedora)",
            &intel_switch,
        ));

        // Local Telemetry Storage Toggle
        let storage_switch = Switch::new();
        storage_switch.set_active(true);
        storage_switch.set_valign(Align::Center);
        storage_switch.add_css_class("airm-switch");
        {
            let cfg_ref = Arc::clone(&config);
            storage_switch.connect_state_set(move |_, active| {
                if let Ok(mut guard) = cfg_ref.lock() {
                    guard.enable_telemetry_storage = active;
                }
                gtk4::glib::Propagation::Proceed
            });
        }
        mon_card.append(&setting_row(
            "Local Compressed Telemetry Storage",
            "Saves zstd-compressed JSON snapshots with SHA-256 checksums to `data/telemetry/` every 10 cycles",
            &storage_switch,
        ));

        let storage_status_label = Label::new(Some("Batch progress: 0 / 10 cycles"));
        storage_status_label.set_halign(Align::Start);
        storage_status_label.set_wrap(true);
        storage_status_label.add_css_class("airm-caption");
        let status_box = GtkBox::new(Orientation::Vertical, 2);
        status_box.add_css_class("airm-card-subtle");
        status_box.append(&storage_status_label);
        mon_card.append(&status_box);

        root.append(&mon_card);

        // Card 2: Application Appearance
        let app_card = GtkBox::new(Orientation::Vertical, 14);
        app_card.add_css_class("airm-card");
        let app_title = Label::new(Some("Application Appearance"));
        app_title.set_halign(Align::Start);
        app_title.add_css_class("airm-section-title");
        app_card.append(&app_title);

        let theme_pill = Label::new(Some("Minimal Dark Pastel"));
        theme_pill.set_valign(Align::Center);
        theme_pill.add_css_class("airm-pill");
        theme_pill.add_css_class("airm-pill-lavender");
        app_card.append(&setting_row(
            "Color Palette",
            "Charcoal surface with muted blue-grey cards, dusty lavender, sage green, and pastel blue accents",
            &theme_pill,
        ));

        let density_switch = Switch::new();
        density_switch.set_active(false);
        density_switch.set_valign(Align::Center);
        density_switch.add_css_class("airm-switch");
        {
            let win_weak = window.downgrade();
            density_switch.connect_state_set(move |_, compact| {
                if let Some(win) = win_weak.upgrade() {
                    if compact {
                        win.add_css_class("compact");
                    } else {
                        win.remove_css_class("compact");
                    }
                }
                gtk4::glib::Propagation::Proceed
            });
        }
        app_card.append(&setting_row(
            "Compact Card Density",
            "Reduces vertical padding across cards and process rows",
            &density_switch,
        ));

        root.append(&app_card);

        // Card 3: About
        let about_card = GtkBox::new(Orientation::Vertical, 8);
        about_card.add_css_class("airm-card");
        let about_title = Label::new(Some("About AiRM"));
        about_title.set_halign(Align::Start);
        about_title.add_css_class("airm-section-title");
        let about_body = Label::new(Some(
            "AiRM v0.1.0 · AI Training Resource Manager · Fedora Linux / GNOME GTK4 + libadwaita · Native Rust backend (sysinfo, nvidia-smi, intel_gpu_top, zstd)",
        ));
        about_body.set_halign(Align::Start);
        about_body.set_wrap(true);
        about_body.add_css_class("airm-caption");
        about_card.append(&about_title);
        about_card.append(&about_body);
        root.append(&about_card);

        Self {
            root,
            storage_status_label,
        }
    }

    pub fn update_storage_status(&self, status: &StorageStatus, storage_enabled: bool) {
        if !storage_enabled {
            self.storage_status_label
                .set_text("Local telemetry archiving is paused in Settings.");
            return;
        }
        if let Some(err) = &status.last_error {
            self.storage_status_label
                .set_text(&format!("Storage error: {err}"));
            return;
        }
        match (&status.last_file, &status.last_fingerprint) {
            (Some(file), Some(fp)) => {
                let short_fp: String = fp.chars().take(12).collect();
                self.storage_status_label.set_text(&format!(
                    "Batch: {}/{} cycles · Last archive: {} ({} records, sha256: {}…)",
                    status.batch_cycles,
                    status.batch_size,
                    file,
                    status.last_record_count,
                    short_fp
                ));
            }
            _ => {
                self.storage_status_label.set_text(&format!(
                    "Batch progress: {}/{} cycles until next zstd archive in `data/telemetry/`",
                    status.batch_cycles, status.batch_size
                ));
            }
        }
    }
}

fn setting_row<W: IsA<gtk4::Widget>>(title: &str, desc: &str, control: &W) -> GtkBox {
    let row = GtkBox::new(Orientation::Horizontal, 16);
    row.add_css_class("airm-card-subtle");

    let text_box = GtkBox::new(Orientation::Vertical, 2);
    text_box.set_hexpand(true);

    let title_label = Label::new(Some(title));
    title_label.set_halign(Align::Start);
    title_label.add_css_class("airm-card-title");

    let desc_label = Label::new(Some(desc));
    desc_label.set_halign(Align::Start);
    desc_label.set_wrap(true);
    desc_label.add_css_class("airm-caption");

    text_box.append(&title_label);
    text_box.append(&desc_label);

    row.append(&text_box);
    row.append(control);
    row
}
