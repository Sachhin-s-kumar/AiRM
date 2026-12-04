use gtk4::gdk::Display;
use gtk4::{CssProvider, STYLE_PROVIDER_PRIORITY_APPLICATION};

pub const STYLE_CSS: &str = include_str!("style.css");

pub const LAVENDER: (f64, f64, f64) = (0.706, 0.655, 0.839); // #B4A7D6
pub const SAGE: (f64, f64, f64) = (0.561, 0.725, 0.588); // #8FB996
pub const PASTEL_BLUE: (f64, f64, f64) = (0.537, 0.706, 0.847); // #89B4D8
pub const AMBER: (f64, f64, f64) = (0.886, 0.706, 0.533); // #E2B488
pub const TEXT_MUTED: (f64, f64, f64) = (0.604, 0.620, 0.659); // #9A9EA8

pub fn install_theme() {
    libadwaita::StyleManager::default().set_color_scheme(libadwaita::ColorScheme::ForceDark);

    let provider = CssProvider::new();
    provider.load_from_string(STYLE_CSS);

    if let Some(display) = Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}
