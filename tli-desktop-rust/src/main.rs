#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod assets;
mod calculator;
mod capture;
mod llm;
mod models;
mod ocr;
mod ui_widgets;

use app::TliDesktopApp;
use eframe::egui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1440.0, 860.0])
            .with_min_inner_size([1120.0, 680.0]),
        ..Default::default()
    };

    eframe::run_native(
        "TORCHLIGHT: INFINITE - BUILD SIMULATOR v3.0",
        options,
        Box::new(|cc| Ok(Box::new(TliDesktopApp::new(cc)))),
    )
}
