#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Arc;

use arithm::app::ArithmApp;
use arithm::storage::load_settings;
use arithm::theme::APP_ICON_ICO;
use arithm::window::{
    MIN_WINDOW_HEIGHT, MIN_WINDOW_WIDTH, query_monitors_and_scale, resolve_viewport,
    windows_wgpu_configuration,
};
use eframe::egui::{IconData, ViewportBuilder};

fn load_window_icon() -> Option<Arc<IconData>> {
    let img = image::load_from_memory_with_format(APP_ICON_ICO, image::ImageFormat::Ico).ok()?;
    let rgba = img.to_rgba8();
    let (width, height) = rgba.dimensions();
    Some(Arc::new(IconData {
        rgba: rgba.into_raw(),
        width,
        height,
    }))
}

fn main() -> eframe::Result {
    let settings = load_settings();
    let (monitors, scale_factor) = query_monitors_and_scale();
    let initial = resolve_viewport(settings.window.as_ref(), &monitors, scale_factor);

    let mut viewport = ViewportBuilder::default()
        .with_title("Arithm")
        .with_position(initial.position_logical)
        .with_inner_size(initial.inner_size)
        .with_min_inner_size([MIN_WINDOW_WIDTH, MIN_WINDOW_HEIGHT])
        .with_maximized(initial.maximized);

    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        wgpu_options: windows_wgpu_configuration(),
        ..Default::default()
    };

    eframe::run_native(
        "Arithm",
        options,
        Box::new(|cc| {
            let app = ArithmApp::new(cc).listen_for_expressions(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
}
