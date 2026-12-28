use std::path::PathBuf;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use arithm::app::{ArithmApp, InfoTab};
use arithm::i18n::LanguagePreference;
use arithm::storage::ThemePreference;
use arithm::window::windows_wgpu_configuration;
use eframe::egui::{self, ViewportBuilder};

struct CaptureWrapper {
    inner: ArithmApp,
    output: PathBuf,
    frames: u32,
    requested: bool,
    done: Arc<AtomicBool>,
}

impl eframe::App for CaptureWrapper {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.inner.ui(ui, frame);
        let ctx = ui.ctx();

        if self.done.load(Ordering::Acquire) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        self.frames += 1;
        if self.frames < 12 {
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
        } else if !self.requested {
            self.requested = true;
            let out = self.output.clone();
            let done = Arc::clone(&self.done);
            let ctx_clone = ctx.clone();
            ctx.request_screenshot(move |image| {
                let w = image.width() as u32;
                let h = image.height() as u32;
                let mut raw = Vec::with_capacity((w * h * 4) as usize);
                for c in image.pixels() {
                    raw.extend_from_slice(&[c.r(), c.g(), c.b(), c.a()]);
                }
                if let Some(parent) = out.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if let Some(buf) = image::RgbaImage::from_raw(w, h, raw) {
                    let _ = buf.save(&out);
                }
                done.store(true, Ordering::Release);
                ctx_clone.request_repaint();
            });
            ctx.request_repaint();
        }
    }
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    let out = PathBuf::from(args.get(1).map(String::as_str).unwrap_or(".work/shot.png"));
    let expr = args
        .get(2)
        .map(String::as_str)
        .unwrap_or("g := sin(x); h := cos(x)")
        .to_owned();
    let theme = match args.get(3).map(String::as_str).unwrap_or("light") {
        "dark" => ThemePreference::Dark,
        _ => ThemePreference::Light,
    };
    let lang = match args.get(4).map(String::as_str).unwrap_or("de") {
        "en" => LanguagePreference::English,
        _ => LanguagePreference::German,
    };
    let show_drawer = args.get(5).map(String::as_str).unwrap_or("true") == "true";
    let width: f32 = args.get(6).and_then(|s| s.parse().ok()).unwrap_or(760.0);
    let height: f32 = args.get(7).and_then(|s| s.parse().ok()).unwrap_or(500.0);
    let info_mode = args.get(8).map(String::as_str);

    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("Arithm")
            .with_inner_size([width, height]),
        wgpu_options: windows_wgpu_configuration(),
        ..Default::default()
    };

    eframe::run_native(
        "Arithm",
        options,
        Box::new(move |cc| {
            let mut app = ArithmApp::new(cc);
            app.configure_demo_state(&cc.egui_ctx, &expr, show_drawer, theme, lang);
            match info_mode {
                Some("syntax") => app.open_info_tab(InfoTab::Syntax),
                Some("about") => app.open_info_tab(InfoTab::About),
                Some("licenses") => app.open_info_tab(InfoTab::Licenses),
                Some("license-texts") => app.open_license_texts(Some(0)),
                _ => {}
            }
            Ok(Box::new(CaptureWrapper {
                inner: app,
                output: out,
                frames: 0,
                requested: false,
                done: Arc::new(AtomicBool::new(false)),
            }))
        }),
    )
}
