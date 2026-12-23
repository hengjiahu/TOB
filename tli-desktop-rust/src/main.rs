#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod assets;
mod calculator;
mod capture;
mod gear_ui;
mod llm;
mod models;
mod ocr;
mod pact_ui;
mod pacts;
mod slate_ui;
mod slates;
mod talent_ui;
mod talents;
mod tlidb_crafted;
mod tlidb_gear;
mod tlidb_legendary_randoms;
mod tlidb_memory_affixes;
mod tlidb_pacts;
mod tlidb_revival;
mod tlidb_skills;
mod tlidb_slates;
mod tlidb_talents;
mod tlidb_traits;
mod ui_widgets;

use app::TliDesktopApp;
use eframe::egui;

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let verify_dir = args
        .iter()
        .position(|a| a == "--verify-ui")
        .map(|idx| {
            args.get(idx + 1)
                .map(std::path::PathBuf::from)
                .unwrap_or_else(|| std::path::PathBuf::from("verify_shots"))
        });

    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1480.0, 880.0])
        .with_min_inner_size([1180.0, 720.0]);
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        concat!(
            "火炬之光：無限 BD 軍械庫模擬器 (TLI Assistant v",
            env!("CARGO_PKG_VERSION"),
            ")"
        ),
        options,
        Box::new(move |cc| {
            cc.egui_ctx.set_theme(egui::Theme::Dark);
            let mut app = TliDesktopApp::new(cc);
            if let Some(dir) = verify_dir {
                app.enable_visual_verify(dir);
            }
            Ok(Box::new(app))
        }),
    )
}

fn load_app_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../assets/tob_icon.png");
    let img = image::load_from_memory(bytes).ok()?.into_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}
