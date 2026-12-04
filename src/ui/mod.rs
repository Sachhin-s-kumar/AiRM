pub mod charts;
pub mod monitoring;
pub mod overview;
pub mod processes;
pub mod settings;
pub mod theme;
pub mod workload_manager;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{
    Align, Box as GtkBox, Button, Image, Label, Orientation, PolicyType, ScrolledWindow, Stack,
    StackTransitionType,
};
use libadwaita as adw;
use libadwaita::prelude::*;

use crate::monitor::{start_monitor_thread, HistoryBuffer, MonitorHandle, SystemSnapshot};
use crate::ui::monitoring::MonitoringPage;
use crate::ui::overview::OverviewPage;
use crate::ui::processes::ProcessesPage;
use crate::ui::settings::SettingsPage;
use crate::ui::workload_manager::WorkloadManagerPage;

const APP_ID: &str = "org.airm.Desktop";

pub fn run() -> glib::ExitCode {
    let app = adw::Application::builder().application_id(APP_ID).build();

    app.connect_startup(|_| {
        theme::install_theme();
    });

    app.connect_activate(|app| {
        build_window(app);
    });

    // Pass empty args so CLI-specific flags (if any) do not confuse GtkApplication.
    app.run_with_args::<&str>(&[])
}

fn build_window(app: &adw::Application) {
    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("AiRM — AI Resource Manager")
        .default_width(1240)
        .default_height(800)
        .width_request(920)
        .height_request(620)
        .build();
    window.add_css_class("airm-window");

    // Header Bar
    let header = adw::HeaderBar::new();
    header.add_css_class("airm-headerbar");
    let header_title = adw::WindowTitle::new("AiRM", "AI Training Resource Manager");
    header.set_title_widget(Some(&header_title));

    let live_pill = Label::new(Some("● Monitoring"));
    live_pill.add_css_class("airm-pill");
    live_pill.add_css_class("airm-pill-sage");

    let cadence_pill = Label::new(Some("1.0s"));
    cadence_pill.add_css_class("airm-pill");
    cadence_pill.add_css_class("airm-pill-muted");

    header.pack_end(&cadence_pill);
    header.pack_end(&live_pill);

    // Main Horizontal Split: Sidebar + Stack
    let body = GtkBox::new(Orientation::Horizontal, 0);

    let sidebar = GtkBox::new(Orientation::Vertical, 14);
    sidebar.add_css_class("airm-sidebar");
    sidebar.set_width_request(224);

    let brand_box = GtkBox::new(Orientation::Vertical, 2);
    brand_box.set_margin_start(6);
    brand_box.set_margin_bottom(6);
    let brand_title = Label::new(Some("AiRM"));
    brand_title.set_halign(Align::Start);
    brand_title.add_css_class("airm-brand-title");
    let brand_sub = Label::new(Some("Workload & System Monitor"));
    brand_sub.set_halign(Align::Start);
    brand_sub.add_css_class("airm-brand-subtitle");
    brand_box.append(&brand_title);
    brand_box.append(&brand_sub);
    sidebar.append(&brand_box);

    let nav_list = GtkBox::new(Orientation::Vertical, 6);
    let nav_specs = [
        ("overview", "Overview", "speedometer-symbolic"),
        ("processes", "Processes", "view-list-symbolic"),
        (
            "monitoring",
            "Resource Monitoring",
            "utilities-system-monitor-symbolic",
        ),
        (
            "workloads",
            "Workload Manager",
            "applications-science-symbolic",
        ),
        ("settings", "Settings", "emblem-system-symbolic"),
    ];

    let mut nav_buttons: Vec<(&'static str, Button)> = Vec::new();
    for (idx, (id, label, icon)) in nav_specs.iter().enumerate() {
        let btn = build_nav_button(label, icon);
        if idx == 0 {
            btn.add_css_class("active");
        }
        nav_list.append(&btn);
        nav_buttons.push((*id, btn));
    }
    sidebar.append(&nav_list);

    // Spacer
    let spacer = GtkBox::new(Orientation::Vertical, 0);
    spacer.set_vexpand(true);
    sidebar.append(&spacer);

    // Sidebar System Telemetry Summary Card
    let side_card = GtkBox::new(Orientation::Vertical, 6);
    side_card.add_css_class("airm-card-subtle");
    let side_host = Label::new(Some("Platform: Fedora Linux"));
    side_host.set_halign(Align::Start);
    side_host.add_css_class("airm-caption");
    let side_nvidia = Label::new(Some("NVIDIA: Checking…"));
    side_nvidia.set_halign(Align::Start);
    side_nvidia.add_css_class("airm-caption");
    let side_intel = Label::new(Some("Intel GPU: Checking…"));
    side_intel.set_halign(Align::Start);
    side_intel.add_css_class("airm-caption");
    let side_ai = Label::new(Some("AI Workloads: 0"));
    side_ai.set_halign(Align::Start);
    side_ai.add_css_class("airm-caption");

    side_card.append(&side_host);
    side_card.append(&side_nvidia);
    side_card.append(&side_intel);
    side_card.append(&side_ai);
    sidebar.append(&side_card);

    // Background Monitor
    let monitor = start_monitor_thread();
    let config_arc = monitor.config.clone();

    // Content Stack & Pages
    let stack = Stack::new();
    stack.set_hexpand(true);
    stack.set_vexpand(true);
    stack.set_transition_type(StackTransitionType::Crossfade);
    stack.set_transition_duration(150);

    let overview_page = Rc::new(OverviewPage::new());
    let processes_page = Rc::new(ProcessesPage::new());
    let monitoring_page = Rc::new(MonitoringPage::new());
    let workload_page = Rc::new(WorkloadManagerPage::new());
    let settings_page = Rc::new(SettingsPage::new(config_arc.clone(), &window));

    stack.add_named(&wrap_scrollable(&overview_page.root), Some("overview"));
    stack.add_named(&processes_page.root, Some("processes"));
    stack.add_named(&wrap_scrollable(&monitoring_page.root), Some("monitoring"));
    stack.add_named(&wrap_scrollable(&workload_page.root), Some("workloads"));
    stack.add_named(&wrap_scrollable(&settings_page.root), Some("settings"));
    stack.set_visible_child_name("overview");

    // Wire Sidebar Navigation
    let all_buttons: Vec<Button> = nav_buttons.iter().map(|(_, b)| b.clone()).collect();
    for (page_id, btn) in nav_buttons {
        let stack_c = stack.clone();
        let all_c = all_buttons.clone();
        let btn_c = btn.clone();
        btn.connect_clicked(move |_| {
            stack_c.set_visible_child_name(page_id);
            for b in &all_c {
                b.remove_css_class("active");
            }
            btn_c.add_css_class("active");
        });
    }

    body.append(&sidebar);
    body.append(&stack);

    let toolbar_view = adw::ToolbarView::new();
    toolbar_view.add_top_bar(&header);
    toolbar_view.set_content(Some(&body));
    window.set_content(Some(&toolbar_view));

    // Shared UI state
    let history = Rc::new(RefCell::new(HistoryBuffer::default()));
    let latest_snapshot: Rc<RefCell<Option<SystemSnapshot>>> = Rc::new(RefCell::new(None));
    let monitor_handle: Rc<RefCell<Option<MonitorHandle>>> = Rc::new(RefCell::new(Some(monitor)));

    // Pause/Resume Button on Resource Monitoring Page
    {
        let cfg_ref = config_arc.clone();
        let mon_page = Rc::clone(&monitoring_page);
        let live_pill_c = live_pill.clone();
        monitoring_page.pause_button.connect_clicked(move |_| {
            let now_paused = if let Ok(mut guard) = cfg_ref.lock() {
                guard.paused = !guard.paused;
                guard.paused
            } else {
                false
            };
            mon_page.set_paused_ui(now_paused);
            live_pill_c.remove_css_class("airm-pill-sage");
            live_pill_c.remove_css_class("airm-pill-amber");
            if now_paused {
                live_pill_c.set_text("● Paused");
                live_pill_c.add_css_class("airm-pill-amber");
            } else {
                live_pill_c.set_text("● Monitoring");
                live_pill_c.add_css_class("airm-pill-sage");
            }
        });
    }

    // Clear History Button on Resource Monitoring Page
    {
        let hist_ref = Rc::clone(&history);
        let snap_ref = Rc::clone(&latest_snapshot);
        let ov_page = Rc::clone(&overview_page);
        let mon_page = Rc::clone(&monitoring_page);
        monitoring_page.clear_button.connect_clicked(move |_| {
            hist_ref.borrow_mut().clear();
            let h = hist_ref.borrow();
            let s = snap_ref.borrow();
            mon_page.update(s.as_ref(), &h);
            if let Some(snap) = s.as_ref() {
                ov_page.update(snap, &h);
            }
        });
    }

    // Poll Telemetry Channel on Main GTK Loop
    let timer_source = {
        let monitor_ref = Rc::clone(&monitor_handle);
        let hist_ref = Rc::clone(&history);
        let snap_ref = Rc::clone(&latest_snapshot);
        let cfg_ref = config_arc;
        let ov_page = Rc::clone(&overview_page);
        let proc_page = Rc::clone(&processes_page);
        let mon_page = Rc::clone(&monitoring_page);
        let wl_page = Rc::clone(&workload_page);
        let set_page = Rc::clone(&settings_page);
        let cadence_c = cadence_pill.clone();
        let side_nv_c = side_nvidia.clone();
        let side_intel_c = side_intel.clone();
        let side_ai_c = side_ai.clone();

        glib::timeout_add_local(Duration::from_millis(120), move || {
            let (interval_ms, storage_enabled) = cfg_ref
                .lock()
                .map(|c| (c.refresh_interval_ms, c.enable_telemetry_storage))
                .unwrap_or((1000, true));
            cadence_c.set_text(&format!("{:.1}s", interval_ms as f64 / 1000.0));

            let mut newest: Option<SystemSnapshot> = None;
            if let Some(handle) = monitor_ref.borrow().as_ref() {
                while let Ok(snapshot) = handle.receiver.try_recv() {
                    hist_ref.borrow_mut().push(&snapshot);
                    newest = Some(snapshot);
                }
            }

            if let Some(snapshot) = newest {
                let hist = hist_ref.borrow();
                ov_page.update(&snapshot, &hist);
                proc_page.update(&snapshot.processes);
                mon_page.update(Some(&snapshot), &hist);
                wl_page.update(&snapshot.processes);
                set_page.update_storage_status(&snapshot.storage, storage_enabled);

                let nv_text = match &snapshot.nvidia {
                    Ok(nv) => format!("NVIDIA: {}% · {:.0}°C", nv.utilization, nv.temperature),
                    Err(_) => "NVIDIA: Unavailable".to_string(),
                };
                side_nv_c.set_text(&nv_text);

                let intel_text = match &snapshot.intel {
                    Ok(ig) => format!("Intel GPU: {:.1}%", ig.render_usage),
                    Err(_) => "Intel GPU: Unavailable".to_string(),
                };
                side_intel_c.set_text(&intel_text);
                let side_text = format!(
                    "AI Workloads: {} · {}s",
                    snapshot.ai_workload_count(),
                    snapshot.timestamp_unix_ms / 1000
                );
                side_ai_c.set_text(&side_text);

                *snap_ref.borrow_mut() = Some(snapshot);
            }

            glib::ControlFlow::Continue
        })
    };

    // Cleanly stop timer & background threads on window close
    let timer_cell = Rc::new(RefCell::new(Some(timer_source)));
    window.connect_close_request(move |_| {
        if let Some(source) = timer_cell.borrow_mut().take() {
            source.remove();
        }
        if let Some(mut handle) = monitor_handle.borrow_mut().take() {
            handle.stop();
        }
        glib::Propagation::Proceed
    });

    window.present();
}

fn build_nav_button(label_text: &str, icon_name: &str) -> Button {
    let btn = Button::new();
    btn.add_css_class("airm-nav-button");

    let row = GtkBox::new(Orientation::Horizontal, 10);
    let icon = Image::from_icon_name(icon_name);
    icon.set_pixel_size(16);
    let label = Label::new(Some(label_text));
    label.set_halign(Align::Start);

    row.append(&icon);
    row.append(&label);
    btn.set_child(Some(&row));
    btn
}

fn wrap_scrollable(child: &impl IsA<gtk4::Widget>) -> ScrolledWindow {
    let scroller = ScrolledWindow::new();
    scroller.set_policy(PolicyType::Never, PolicyType::Automatic);
    scroller.set_hexpand(true);
    scroller.set_vexpand(true);
    scroller.add_css_class("airm-content-scroll");
    scroller.set_child(Some(child));
    scroller
}
