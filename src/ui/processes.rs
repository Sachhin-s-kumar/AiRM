use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::gio;
use gtk4::glib::BoxedAnyObject;
use gtk4::prelude::*;
use gtk4::{
    Align, Box as GtkBox, Button, DropDown, Label, ListView, NoSelection, Orientation,
    ScrolledWindow, SearchEntry, SignalListItemFactory, StringList,
};

use crate::system::telemetry::ProcessTelemetry;

#[derive(Clone, Copy, PartialEq, Eq)]
enum SortMode {
    CpuDesc,
    MemoryDesc,
    PidAsc,
    NameAsc,
}

pub struct ProcessesPage {
    pub root: GtkBox,
    store: gio::ListStore,
    latest: Rc<RefCell<Vec<ProcessTelemetry>>>,
    search_query: Rc<RefCell<String>>,
    ai_only: Rc<Cell<bool>>,
    sort_mode: Rc<Cell<SortMode>>,
    summary_pill: Label,
}

impl ProcessesPage {
    pub fn new() -> Self {
        let root = GtkBox::new(Orientation::Vertical, 14);
        root.set_margin_top(20);
        root.set_margin_bottom(20);
        root.set_margin_start(24);
        root.set_margin_end(24);
        root.set_vexpand(true);

        // Header
        let header_row = GtkBox::new(Orientation::Horizontal, 12);
        let title_box = GtkBox::new(Orientation::Vertical, 4);
        title_box.set_hexpand(true);
        let title = Label::new(Some("Processes"));
        title.set_halign(Align::Start);
        title.add_css_class("airm-page-title");
        let subtitle = Label::new(Some(
            "Live process table with automatic AI/ML workload classification",
        ));
        subtitle.set_halign(Align::Start);
        subtitle.add_css_class("airm-page-subtitle");
        title_box.append(&title);
        title_box.append(&subtitle);

        let summary_pill = Label::new(Some("0 processes"));
        summary_pill.set_valign(Align::Center);
        summary_pill.add_css_class("airm-pill");
        summary_pill.add_css_class("airm-pill-lavender");

        header_row.append(&title_box);
        header_row.append(&summary_pill);
        root.append(&header_row);

        // Filter & Sort Toolbar
        let toolbar = GtkBox::new(Orientation::Horizontal, 10);

        let search = SearchEntry::new();
        search.set_placeholder_text(Some("Search by process name or PID..."));
        search.set_hexpand(true);
        search.add_css_class("airm-search");

        let btn_all = Button::with_label("All Processes");
        btn_all.add_css_class("airm-button");
        btn_all.add_css_class("selected");

        let btn_ai = Button::with_label("AI/ML Only");
        btn_ai.add_css_class("airm-button");

        let sort_items = StringList::new(&["Sort: CPU %", "Sort: Memory", "Sort: PID", "Sort: Name"]);
        let sort_dropdown = DropDown::new(Some(sort_items), gtk4::Expression::NONE);
        sort_dropdown.add_css_class("airm-dropdown");
        sort_dropdown.set_valign(Align::Center);

        toolbar.append(&search);
        toolbar.append(&btn_all);
        toolbar.append(&btn_ai);
        toolbar.append(&sort_dropdown);
        root.append(&toolbar);

        // Column Header Row
        let table_header = GtkBox::new(Orientation::Horizontal, 12);
        table_header.add_css_class("airm-table-header");

        let h_name = Label::new(Some("PROCESS"));
        h_name.set_halign(Align::Start);
        h_name.set_hexpand(true);

        let h_pid = Label::new(Some("PID"));
        h_pid.set_width_chars(8);
        h_pid.set_xalign(1.0);

        let h_cpu = Label::new(Some("CPU %"));
        h_cpu.set_width_chars(9);
        h_cpu.set_xalign(1.0);

        let h_mem = Label::new(Some("MEMORY"));
        h_mem.set_width_chars(12);
        h_mem.set_xalign(1.0);

        let h_cat = Label::new(Some("WORKLOAD CATEGORY"));
        h_cat.set_width_chars(18);
        h_cat.set_xalign(1.0);

        table_header.append(&h_name);
        table_header.append(&h_pid);
        table_header.append(&h_cpu);
        table_header.append(&h_mem);
        table_header.append(&h_cat);
        root.append(&table_header);

        // Virtualized ListView
        let store = gio::ListStore::new::<BoxedAnyObject>();
        let selection = NoSelection::new(Some(store.clone()));

        let factory = SignalListItemFactory::new();
        factory.connect_setup(|_, list_item| {
            let item = list_item
                .downcast_ref::<gtk4::ListItem>()
                .expect("Expected ListItem");

            let row = GtkBox::new(Orientation::Horizontal, 12);
            row.add_css_class("airm-proc-row");

            let name_label = Label::new(None);
            name_label.set_halign(Align::Start);
            name_label.set_hexpand(true);
            name_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
            name_label.add_css_class("airm-section-title");

            let pid_label = Label::new(None);
            pid_label.set_width_chars(8);
            pid_label.set_xalign(1.0);
            pid_label.add_css_class("airm-caption");
            pid_label.add_css_class("airm-tabular");

            let cpu_label = Label::new(None);
            cpu_label.set_width_chars(9);
            cpu_label.set_xalign(1.0);
            cpu_label.add_css_class("airm-tabular");

            let mem_label = Label::new(None);
            mem_label.set_width_chars(12);
            mem_label.set_xalign(1.0);
            mem_label.add_css_class("airm-caption");
            mem_label.add_css_class("airm-tabular");

            let cat_wrap = GtkBox::new(Orientation::Horizontal, 0);
            cat_wrap.set_width_request(148);
            cat_wrap.set_halign(Align::End);
            let cat_pill = Label::new(None);
            cat_pill.add_css_class("airm-pill");
            cat_wrap.append(&cat_pill);

            row.append(&name_label);
            row.append(&pid_label);
            row.append(&cpu_label);
            row.append(&mem_label);
            row.append(&cat_wrap);

            item.set_child(Some(&row));
        });

        factory.connect_bind(|_, list_item| {
            let item = list_item
                .downcast_ref::<gtk4::ListItem>()
                .expect("Expected ListItem");
            let boxed = item
                .item()
                .and_downcast::<BoxedAnyObject>()
                .expect("Expected BoxedAnyObject");
            let proc_data = boxed.borrow::<ProcessTelemetry>();

            let row = item
                .child()
                .and_downcast::<GtkBox>()
                .expect("Expected row GtkBox");

            let name_label = row
                .first_child()
                .and_downcast::<Label>()
                .expect("Expected name label");
            let pid_label = name_label
                .next_sibling()
                .and_downcast::<Label>()
                .expect("Expected pid label");
            let cpu_label = pid_label
                .next_sibling()
                .and_downcast::<Label>()
                .expect("Expected cpu label");
            let mem_label = cpu_label
                .next_sibling()
                .and_downcast::<Label>()
                .expect("Expected mem label");
            let cat_wrap = mem_label
                .next_sibling()
                .and_downcast::<GtkBox>()
                .expect("Expected category wrap");
            let cat_pill = cat_wrap
                .first_child()
                .and_downcast::<Label>()
                .expect("Expected category pill");

            name_label.set_text(&proc_data.process_name);
            pid_label.set_text(&proc_data.pid.to_string());
            cpu_label.set_text(&format!("{:.1}%", proc_data.cpu_usage_percent));
            mem_label.set_text(&format_memory(proc_data.memory_bytes));

            row.remove_css_class("ai-workload");
            for cls in [
                "airm-pill-lavender",
                "airm-pill-sage",
                "airm-pill-muted",
            ] {
                cat_pill.remove_css_class(cls);
            }

            if let Some(label) = &proc_data.heuristic_label {
                row.add_css_class("ai-workload");
                cat_pill.set_text(label);
                if label == "AI Inference" {
                    cat_pill.add_css_class("airm-pill-sage");
                } else {
                    cat_pill.add_css_class("airm-pill-lavender");
                }
            } else {
                cat_pill.set_text("Standard");
                cat_pill.add_css_class("airm-pill-muted");
            }
        });

        let list_view = ListView::new(Some(selection), Some(factory));
        list_view.add_css_class("airm-process-list");
        list_view.set_vexpand(true);

        let scroller = ScrolledWindow::new();
        scroller.set_vexpand(true);
        scroller.set_hexpand(true);
        scroller.set_child(Some(&list_view));
        root.append(&scroller);

        let latest = Rc::new(RefCell::new(Vec::new()));
        let search_query = Rc::new(RefCell::new(String::new()));
        let ai_only = Rc::new(Cell::new(false));
        let sort_mode = Rc::new(Cell::new(SortMode::CpuDesc));

        let page = Self {
            root,
            store: store.clone(),
            latest: Rc::clone(&latest),
            search_query: Rc::clone(&search_query),
            ai_only: Rc::clone(&ai_only),
            sort_mode: Rc::clone(&sort_mode),
            summary_pill: summary_pill.clone(),
        };

        // Wire search filter
        {
            let store_ref = store.clone();
            let latest_ref = Rc::clone(&latest);
            let query_ref = Rc::clone(&search_query);
            let ai_ref = Rc::clone(&ai_only);
            let sort_ref = Rc::clone(&sort_mode);
            let summary_ref = summary_pill.clone();
            search.connect_search_changed(move |entry| {
                *query_ref.borrow_mut() = entry.text().to_string();
                refresh_model(
                    &store_ref,
                    &latest_ref.borrow(),
                    &query_ref.borrow(),
                    ai_ref.get(),
                    sort_ref.get(),
                    &summary_ref,
                );
            });
        }

        // Wire All / AI/ML filter buttons
        {
            let store_ref = store.clone();
            let latest_ref = Rc::clone(&latest);
            let query_ref = Rc::clone(&search_query);
            let ai_ref = Rc::clone(&ai_only);
            let sort_ref = Rc::clone(&sort_mode);
            let summary_ref = summary_pill.clone();
            let btn_all_c = btn_all.clone();
            let btn_ai_c = btn_ai.clone();
            btn_all.connect_clicked(move |_| {
                ai_ref.set(false);
                btn_all_c.add_css_class("selected");
                btn_ai_c.remove_css_class("selected");
                refresh_model(
                    &store_ref,
                    &latest_ref.borrow(),
                    &query_ref.borrow(),
                    false,
                    sort_ref.get(),
                    &summary_ref,
                );
            });
        }
        {
            let store_ref = store.clone();
            let latest_ref = Rc::clone(&latest);
            let query_ref = Rc::clone(&search_query);
            let ai_ref = Rc::clone(&ai_only);
            let sort_ref = Rc::clone(&sort_mode);
            let summary_ref = summary_pill.clone();
            let btn_all_c = btn_all.clone();
            let btn_ai_c = btn_ai.clone();
            btn_ai.connect_clicked(move |_| {
                ai_ref.set(true);
                btn_ai_c.add_css_class("selected");
                btn_all_c.remove_css_class("selected");
                refresh_model(
                    &store_ref,
                    &latest_ref.borrow(),
                    &query_ref.borrow(),
                    true,
                    sort_ref.get(),
                    &summary_ref,
                );
            });
        }

        // Wire Sort dropdown
        {
            let store_ref = store;
            let latest_ref = latest;
            let query_ref = search_query;
            let ai_ref = ai_only;
            let sort_ref = sort_mode;
            let summary_ref = summary_pill;
            sort_dropdown.connect_selected_notify(move |dd| {
                let mode = match dd.selected() {
                    0 => SortMode::CpuDesc,
                    1 => SortMode::MemoryDesc,
                    2 => SortMode::PidAsc,
                    _ => SortMode::NameAsc,
                };
                sort_ref.set(mode);
                refresh_model(
                    &store_ref,
                    &latest_ref.borrow(),
                    &query_ref.borrow(),
                    ai_ref.get(),
                    mode,
                    &summary_ref,
                );
            });
        }

        page
    }

    pub fn update(&self, processes: &[ProcessTelemetry]) {
        {
            let mut latest = self.latest.borrow_mut();
            *latest = processes.to_vec();
        }
        refresh_model(
            &self.store,
            processes,
            &self.search_query.borrow(),
            self.ai_only.get(),
            self.sort_mode.get(),
            &self.summary_pill,
        );
    }
}

fn refresh_model(
    store: &gio::ListStore,
    processes: &[ProcessTelemetry],
    query: &str,
    ai_only: bool,
    sort_mode: SortMode,
    summary_pill: &Label,
) {
    let q = query.trim().to_lowercase();
    let total = processes.len();
    let ai_total = processes
        .iter()
        .filter(|p| p.heuristic_label.is_some())
        .count();

    let mut filtered: Vec<ProcessTelemetry> = processes
        .iter()
        .filter(|p| {
            if ai_only && p.heuristic_label.is_none() {
                return false;
            }
            if q.is_empty() {
                return true;
            }
            p.process_name.to_lowercase().contains(&q) || p.pid.to_string().contains(&q)
        })
        .cloned()
        .collect();

    filtered.sort_by(|a, b| {
        // Always float AI/ML workloads slightly or keep pure sort?
        // Pure sort is clearest for users, while AI rows are visually highlighted.
        match sort_mode {
            SortMode::CpuDesc => b
                .cpu_usage_percent
                .total_cmp(&a.cpu_usage_percent)
                .then_with(|| b.memory_bytes.cmp(&a.memory_bytes)),
            SortMode::MemoryDesc => b
                .memory_bytes
                .cmp(&a.memory_bytes)
                .then_with(|| b.cpu_usage_percent.total_cmp(&a.cpu_usage_percent)),
            SortMode::PidAsc => a.pid.cmp(&b.pid),
            SortMode::NameAsc => a
                .process_name
                .to_lowercase()
                .cmp(&b.process_name.to_lowercase())
                .then_with(|| a.pid.cmp(&b.pid)),
        }
    });

    summary_pill.set_text(&format!(
        "Showing {} of {} · {} AI/ML",
        filtered.len(),
        total,
        ai_total
    ));

    let items: Vec<BoxedAnyObject> = filtered.into_iter().map(BoxedAnyObject::new).collect();
    store.splice(0, store.n_items(), &items);
}

fn format_memory(bytes: u64) -> String {
    let mb = bytes as f64 / (1024.0 * 1024.0);
    if mb >= 1024.0 {
        format!("{:.2} GB", mb / 1024.0)
    } else {
        format!("{:.1} MB", mb)
    }
}
