#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod system_monitor;
mod theme;
mod ui;

use eframe::egui;
use ui::MacSysApp;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("MacSys Info")
            .with_inner_size([1060.0, 700.0])
            .with_min_inner_size([840.0, 560.0])
            .with_decorations(false) // Enables custom macOS traffic-light titlebar
            .with_transparent(false),
        ..Default::default()
    };

    eframe::run_native(
        "MacSys Info",
        options,
        Box::new(|cc| Ok(Box::new(MacSysApp::new(cc)))),
    )
}
