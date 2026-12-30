use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::Receiver,
};
use std::time::Instant;

use eframe::egui::{
    self, Color32, ColorImage, CornerRadius, FontFamily, FontId, Rect, TextureHandle,
    TextureOptions, Vec2, vec2,
};
use egui_plot::{
    CoordinatesFormatter, Corner, Legend, Line, Plot, PlotBounds, PlotImage, PlotPoint, PlotPoints,
};

use crate::i18n::{Language, LanguagePreference, Strings};
use crate::math::{Diagnostic, EvalOutcome, PlotScene, evaluate_input, format_scalar};
use crate::notices::{bundled_notices, short_url_label};
use crate::plot::{
    DEFAULT_T_MAX, DEFAULT_T_MIN, Field2DRender, Implicit2DRender, colormap_viridis,
    estimate_y_bounds, evaluate_field_2d, evaluate_implicit_2d, sample_explicit_1d,
    sample_parametric, sample_polar,
};
use crate::remote::{self, ShowRequest};
use crate::storage::{AppSettings, ThemePreference, WindowState, load_settings, save_settings};
use crate::theme::{
    APP_ICON_ICO, VectorIcon, apply_theme, badge_pill, card_frame, curve_color, disclosure_row,
    example_dot_color, icon_button, inset_card_frame, install_windows_fonts, modal_frame,
    muted_text_color, pill_chip, primary_text_color, resolve_dark_mode, segmented_control,
    subtle_divider,
};
use crate::window::{MIN_WINDOW_HEIGHT, MIN_WINDOW_WIDTH, set_window_cloaked, win32_hwnd};

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const REPOSITORY_URL: &str = env!("CARGO_PKG_REPOSITORY");
const HEADER_ROW_HEIGHT: f32 = 28.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InfoTab {
    Syntax,
    Settings,
    About,
    Licenses,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LicenseView {
    Components,
    FullTexts,
}

#[derive(Debug, Clone, PartialEq)]
struct GridCacheKey {
    generation: u64,
    bounds: [i64; 4],
    resolution: usize,
    dark_mode: bool,
}

struct CachedField {
    key: GridCacheKey,
    render: Field2DRender,
    texture: TextureHandle,
}

struct CachedImplicit {
    key: GridCacheKey,
    items: Vec<(Implicit2DRender, Option<TextureHandle>)>,
}

pub struct ArithmApp {
    input: String,
    generation: u64,
    outcome: Result<EvalOutcome, Diagnostic>,
    settings: AppSettings,
    first_frame: bool,
    refocus_input: bool,
    show_info: bool,
    info_tab: InfoTab,
    license_view: LicenseView,
    license_filter: String,
    expanded_license: Option<usize>,
    app_icon_texture: Option<TextureHandle>,
    last_dark_mode: Option<bool>,
    /// Tracks whether the viewport should reset to computed initial bounds on the next plot frame.
    pending_bounds_reset: bool,
    /// Deferred bounds applied after a plot-area resize to keep square-aspect scale invariant.
    pending_resize_bounds: Option<PlotBounds>,
    /// Last inner plot canvas size (excluding axis labels) to detect window/sidebar resizes.
    last_plot_frame_size: Option<Vec2>,
    /// Invariant minimum bounding span (`min(width, height)`) for 1:1 aspect-ratio plots across resizes.
    square_min_span: Option<f64>,
    /// Last observed plot bounds `(x_min, x_max, y_min, y_max)` for status line and 2D field evaluation.
    visible_bounds: [f64; 4],
    /// Last time the viewport bounds changed, used to refine 2D field/implicit grids once panning stops.
    bounds_changed_at: Instant,
    /// Last screen-space rect of the plot card for crisp clipboard screenshot cropping.
    last_plot_rect: Option<Rect>,
    /// Signaled asynchronously when a plot screenshot copy completes.
    copied_signal: Arc<AtomicBool>,
    /// Timestamp until which the subtle "Copied" feedback badge stays visible.
    copied_until: Option<Instant>,
    /// Tracks latest non-minimized window geometry to persist on exit.
    tracked_window: Option<WindowState>,
    /// Win32 HWND while cloaked via `DWMWA_CLOAK` during the initial settling frames.
    cloaked_hwnd: Option<isize>,
    startup_frames: u8,
    /// Win32 HWND to bring forward when the command line shows an expression.
    hwnd: Option<isize>,
    /// Expressions from the command line, once `listen_for_expressions` was called.
    show_requests: Option<Receiver<ShowRequest>>,
    cached_field: Option<CachedField>,
    cached_implicits: Option<CachedImplicit>,
}

impl ArithmApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_windows_fonts(&cc.egui_ctx);
        let settings = load_settings();
        let dark_mode = resolve_dark_mode(&cc.egui_ctx, settings.theme);
        apply_theme(&cc.egui_ctx, dark_mode);

        let hwnd = win32_hwnd(cc);
        let cloaked_hwnd = hwnd.filter(|&hwnd| set_window_cloaked(hwnd, true));
        let tracked_window = settings.window.clone();
        let visible_bounds = [settings.default_x_min, settings.default_x_max, -1.5, 1.5];
        Self {
            input: String::new(),
            generation: 0,
            outcome: Ok(EvalOutcome::Empty),
            settings,
            first_frame: true,
            refocus_input: true,
            show_info: false,
            info_tab: InfoTab::Syntax,
            license_view: LicenseView::Components,
            license_filter: String::new(),
            expanded_license: None,
            app_icon_texture: None,
            last_dark_mode: Some(dark_mode),
            pending_bounds_reset: true,
            pending_resize_bounds: None,
            last_plot_frame_size: None,
            square_min_span: None,
            visible_bounds,
            bounds_changed_at: Instant::now(),
            last_plot_rect: None,
            copied_signal: Arc::new(AtomicBool::new(false)),
            copied_until: None,
            tracked_window,
            cloaked_hwnd,
            startup_frames: 0,
            hwnd,
            show_requests: None,
            cached_field: None,
            cached_implicits: None,
        }
    }

    /// Let the command line show expressions in this window.
    pub fn listen_for_expressions(mut self, ctx: &egui::Context) -> Self {
        let ctx = ctx.clone();
        self.show_requests = Some(remote::listen(move || ctx.request_repaint()));
        self
    }

    fn take_show_requests(&mut self) {
        let Some(requests) = &self.show_requests else {
            return;
        };
        let requests: Vec<ShowRequest> = requests.try_iter().collect();
        for request in requests {
            // The input is a single line; line breaks mean the same as spaces.
            self.set_expression(request.expression.replace(['\r', '\n', '\t'], " "));
            self.show_info = false;
            if let Some(hwnd) = self.hwnd {
                remote::bring_to_front(hwnd);
            }
            // The plot is drawn after the answer, so its size never delays the command.
            request.accept();
        }
    }

    /// Configure initial expression, theme and language (for deterministic screenshots).
    pub fn configure_demo_state(
        &mut self,
        ctx: &egui::Context,
        expr: &str,
        theme: ThemePreference,
        language: LanguagePreference,
    ) {
        self.settings.theme = theme;
        self.settings.language = language;
        let dark_mode = resolve_dark_mode(ctx, theme);
        apply_theme(ctx, dark_mode);
        self.last_dark_mode = Some(dark_mode);
        self.input = expr.to_owned();
        self.reevaluate(true);
    }

    /// Open a specific tab of the Info modal (used for deterministic screenshot verification).
    pub fn open_info_tab(&mut self, tab: InfoTab) {
        self.show_info = true;
        self.info_tab = tab;
        self.refocus_input = false;
    }

    /// Open the Licenses tab directly on the collapsible full license texts view.
    pub fn open_license_texts(&mut self, expand_index: Option<usize>) {
        self.show_info = true;
        self.info_tab = InfoTab::Licenses;
        self.license_view = LicenseView::FullTexts;
        self.expanded_license = expand_index;
        self.refocus_input = false;
    }

    fn ensure_app_icon(&mut self, ctx: &egui::Context) -> Option<&TextureHandle> {
        if self.app_icon_texture.is_none()
            && let Ok(img) =
                image::load_from_memory_with_format(APP_ICON_ICO, image::ImageFormat::Ico)
        {
            let rgba = img.to_rgba8();
            let (w, h) = rgba.dimensions();
            let color_image = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
            self.app_icon_texture =
                Some(ctx.load_texture("arithm_about_icon", color_image, TextureOptions::LINEAR));
        }
        self.app_icon_texture.as_ref()
    }

    fn track_window_geometry(&mut self, ctx: &egui::Context) {
        let ppp = ctx.pixels_per_point();
        let (outer, inner, maximized, minimized) = ctx.input(|i| {
            let vp = i.viewport();
            (
                vp.outer_rect,
                vp.inner_rect,
                vp.maximized.unwrap_or(false),
                vp.minimized.unwrap_or(false),
            )
        });
        if minimized {
            return;
        }
        if maximized {
            if let Some(st) = &mut self.tracked_window {
                st.maximized = true;
            } else if let (Some(outer), Some(inner)) = (outer, inner) {
                self.tracked_window = Some(WindowState {
                    x_px: (outer.min.x * ppp).round() as i32,
                    y_px: (outer.min.y * ppp).round() as i32,
                    width: inner.width().max(MIN_WINDOW_WIDTH),
                    height: inner.height().max(MIN_WINDOW_HEIGHT),
                    maximized: true,
                });
            }
        } else if let (Some(outer), Some(inner)) = (outer, inner) {
            let w = inner.width();
            let h = inner.height();
            if w.is_finite() && h.is_finite() && w >= MIN_WINDOW_WIDTH && h >= MIN_WINDOW_HEIGHT {
                self.tracked_window = Some(WindowState {
                    x_px: (outer.min.x * ppp).round() as i32,
                    y_px: (outer.min.y * ppp).round() as i32,
                    width: w,
                    height: h,
                    maximized: false,
                });
            }
        }
    }

    fn set_expression(&mut self, expr: String) {
        self.input = expr;
        self.reevaluate(true);
        self.refocus_input = true;
    }

    fn reevaluate(&mut self, reset_bounds: bool) {
        self.generation = self.generation.wrapping_add(1);
        self.outcome = evaluate_input(&self.input);
        self.cached_field = None;
        self.cached_implicits = None;
        if reset_bounds {
            self.pending_bounds_reset = true;
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if self.copied_signal.swap(false, Ordering::AcqRel) {
            self.copied_until = Some(Instant::now() + std::time::Duration::from_millis(1500));
        }

        let mut copy_triggered = false;
        let mut escape_pressed = false;
        let mut f1_pressed = false;

        ctx.input(|i| {
            if i.modifiers.command && i.modifiers.shift && i.key_pressed(egui::Key::C) {
                copy_triggered = true;
            }
            if i.key_pressed(egui::Key::Escape) {
                escape_pressed = true;
            }
            if i.key_pressed(egui::Key::F1) {
                f1_pressed = true;
            }
        });

        if f1_pressed {
            if self.show_info {
                self.show_info = false;
                self.refocus_input = true;
            } else {
                self.show_info = true;
                self.info_tab = InfoTab::Syntax;
            }
        }
        if escape_pressed {
            if self.show_info {
                self.show_info = false;
            }
            self.refocus_input = true;
        }
        if copy_triggered {
            match &self.outcome {
                Ok(EvalOutcome::Scalar { formatted, .. }) => {
                    ctx.copy_text(formatted.clone());
                    self.copied_until =
                        Some(Instant::now() + std::time::Duration::from_millis(1500));
                }
                Ok(EvalOutcome::Plot(_)) => {
                    self.trigger_plot_copy(ctx);
                }
                _ => {}
            }
        }
    }

    fn trigger_plot_copy(&mut self, ctx: &egui::Context) {
        let Some(rect) = self.last_plot_rect else {
            return;
        };
        let ppp = ctx.pixels_per_point();
        let signal = Arc::clone(&self.copied_signal);
        let ctx_clone = ctx.clone();
        ctx.request_screenshot(move |image| {
            if copy_cropped_image_to_clipboard(&image, rect, ppp) {
                signal.store(true, Ordering::Release);
                ctx_clone.request_repaint();
            }
        });
    }

    fn compute_initial_bounds(&self, scene: &PlotScene) -> PlotBounds {
        let default_x_min = self.settings.default_x_min;
        let default_x_max = self.settings.default_x_max;
        let x_min = scene.bounds.x_min.unwrap_or(default_x_min);
        let x_max = scene.bounds.x_max.unwrap_or(default_x_max);
        let (x_min, x_max) = if x_max > x_min {
            (x_min, x_max)
        } else {
            (default_x_min, default_x_max)
        };

        // If parametric or polar curves exist without explicit x/y bounds, frame tightly around them.
        if (!scene.parametrics.is_empty() || !scene.polars.is_empty())
            && scene.curves_1d.is_empty()
            && scene.field.is_none()
            && scene.implicits.is_empty()
        {
            let t_min = scene.bounds.t_min.unwrap_or(DEFAULT_T_MIN);
            let t_max = scene.bounds.t_max.unwrap_or(DEFAULT_T_MAX);
            let mut min_x = f64::INFINITY;
            let mut max_x = f64::NEG_INFINITY;
            let mut min_y = f64::INFINITY;
            let mut max_y = f64::NEG_INFINITY;
            for p in &scene.parametrics {
                for seg in sample_parametric(&scene.env, p, t_min, t_max, 512) {
                    for [x, y] in seg {
                        min_x = min_x.min(x);
                        max_x = max_x.max(x);
                        min_y = min_y.min(y);
                        max_y = max_y.max(y);
                    }
                }
            }
            for p in &scene.polars {
                for seg in sample_polar(&scene.env, p, t_min, t_max, 512) {
                    for [x, y] in seg {
                        min_x = min_x.min(x);
                        max_x = max_x.max(x);
                        min_y = min_y.min(y);
                        max_y = max_y.max(y);
                    }
                }
            }
            if min_x.is_finite() && max_x.is_finite() && min_y.is_finite() && max_y.is_finite() {
                let pad_x = ((max_x - min_x) * 0.15).max(0.5);
                let pad_y = ((max_y - min_y) * 0.15).max(0.5);
                return PlotBounds::from_min_max(
                    [
                        scene.bounds.x_min.unwrap_or(min_x - pad_x),
                        scene.bounds.y_min.unwrap_or(min_y - pad_y),
                    ],
                    [
                        scene.bounds.x_max.unwrap_or(max_x + pad_x),
                        scene.bounds.y_max.unwrap_or(max_y + pad_y),
                    ],
                );
            }
        }

        // For 2D fields or implicit curves without 1D curves, use symmetric square framing.
        if scene.curves_1d.is_empty() && (scene.field.is_some() || !scene.implicits.is_empty()) {
            let half = ((x_max - x_min) * 0.5).max(1.0);
            let y_min = scene.bounds.y_min.unwrap_or(-half);
            let y_max = scene.bounds.y_max.unwrap_or(half);
            return PlotBounds::from_min_max([x_min, y_min], [x_max, y_max]);
        }

        // Explicit 1D curves: sample once to estimate pleasant y-bounds.
        let mut all_segs = Vec::with_capacity(scene.curves_1d.len());
        for c in &scene.curves_1d {
            all_segs.push(sample_explicit_1d(
                &scene.env, &c.expr, x_min, x_max, None, 512,
            ));
        }
        let (est_y_min, est_y_max) = estimate_y_bounds(&all_segs);
        let y_min = scene.bounds.y_min.unwrap_or(est_y_min);
        let y_max = scene.bounds.y_max.unwrap_or(est_y_max);
        let (y_min, y_max) = if y_max > y_min {
            (y_min, y_max)
        } else {
            (-1.0, 1.0)
        };
        PlotBounds::from_min_max([x_min, y_min], [x_max, y_max])
    }

    fn render_top_input_card(&mut self, ui: &mut egui::Ui, s: &Strings, dark_mode: bool) {
        card_frame(dark_mode).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), HEADER_ROW_HEIGHT),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    let button_reserve = 38.0;
                    let input_width = (ui.available_width() - button_reserve).max(160.0);

                    let input_color = if dark_mode {
                        Color32::from_rgb(240, 243, 250)
                    } else {
                        Color32::from_rgb(24, 28, 36)
                    };
                    let edit = egui::TextEdit::singleline(&mut self.input)
                        .font(FontId::new(18.0, FontFamily::Proportional))
                        .text_color(input_color)
                        .frame(egui::Frame::NONE)
                        .margin(egui::Margin::ZERO)
                        .align(egui::Align2::LEFT_CENTER)
                        .min_size(vec2(input_width, HEADER_ROW_HEIGHT))
                        .desired_width(input_width);

                    let resp = ui.add(edit);
                    if self.first_frame || self.refocus_input {
                        resp.request_focus();
                        self.first_frame = false;
                        self.refocus_input = false;
                    }
                    if resp.changed() {
                        self.reevaluate(true);
                    }
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        resp.request_focus();
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button(
                            ui,
                            VectorIcon::Settings,
                            self.show_info,
                            dark_mode,
                            s.settings_button,
                        )
                        .clicked()
                        {
                            self.show_info = !self.show_info;
                            if !self.show_info {
                                self.refocus_input = true;
                            }
                        }
                    });
                },
            );
        });
    }

    fn render_output_card(
        &mut self,
        ui: &mut egui::Ui,
        lang: Language,
        s: &Strings,
        dark_mode: bool,
    ) {
        let muted = if dark_mode {
            Color32::from_rgb(156, 164, 178)
        } else {
            Color32::from_rgb(112, 120, 134)
        };
        let active_text = if dark_mode {
            Color32::from_rgb(242, 245, 250)
        } else {
            Color32::from_rgb(22, 26, 34)
        };
        let error_text = if dark_mode {
            Color32::from_rgb(242, 138, 128)
        } else {
            Color32::from_rgb(184, 58, 48)
        };

        let show_copied = self
            .copied_until
            .map(|until| Instant::now() < until)
            .unwrap_or(false);
        if show_copied {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(120));
        } else {
            self.copied_until = None;
        }

        card_frame(dark_mode).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), HEADER_ROW_HEIGHT),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| match &self.outcome {
                    Ok(EvalOutcome::Empty) => {
                        ui.label(
                            egui::RichText::new(s.empty_output)
                                .font(FontId::new(14.5, FontFamily::Proportional))
                                .color(muted),
                        );
                    }
                    Ok(EvalOutcome::Scalar { formatted, .. }) => {
                        let text = formatted.clone();
                        ui.label(
                            egui::RichText::new(&text)
                                .font(FontId::new(18.0, FontFamily::Proportional))
                                .strong()
                                .color(active_text),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            if icon_button(ui, VectorIcon::Copy, false, dark_mode, s.copy_result)
                                .clicked()
                            {
                                ui.ctx().copy_text(text);
                                self.copied_until =
                                    Some(Instant::now() + std::time::Duration::from_millis(1500));
                            }
                            if show_copied {
                                ui.label(
                                    egui::RichText::new(s.copied)
                                        .font(FontId::new(12.0, FontFamily::Proportional))
                                        .color(muted),
                                );
                            }
                        });
                    }
                    Ok(EvalOutcome::Plot(scene)) => {
                        let summary = self.plot_summary_line(scene, s);
                        ui.label(
                            egui::RichText::new(summary)
                                .font(FontId::new(14.0, FontFamily::Proportional))
                                .color(muted),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            if icon_button(ui, VectorIcon::Copy, false, dark_mode, s.copy_plot)
                                .clicked()
                            {
                                self.trigger_plot_copy(ui.ctx());
                            }
                            if icon_button(
                                ui,
                                VectorIcon::ResetView,
                                false,
                                dark_mode,
                                s.reset_view,
                            )
                            .clicked()
                            {
                                self.pending_bounds_reset = true;
                            }
                            if show_copied {
                                ui.label(
                                    egui::RichText::new(s.copied)
                                        .font(FontId::new(12.0, FontFamily::Proportional))
                                        .color(muted),
                                );
                            }
                        });
                    }
                    Err(diag) => {
                        let detail = lang.format_diagnostic(diag);
                        let resp = ui.add(
                            egui::Label::new(
                                egui::RichText::new(format!(
                                    "{}: {}",
                                    s.invalid_expression, detail
                                ))
                                .font(FontId::new(13.5, FontFamily::Proportional))
                                .color(error_text),
                            )
                            .truncate(),
                        );
                        resp.on_hover_text(&detail);
                    }
                },
            );
        });
    }

    fn plot_summary_line(&self, scene: &PlotScene, s: &Strings) -> String {
        let [x_min, x_max, y_min, y_max] = self.visible_bounds;
        if let Some(cached) = &self.cached_field {
            return format!(
                "{}: {} ≤ x ≤ {}, {} ≤ y ≤ {}, z ∈ [{}, {}]",
                s.field_prefix,
                format_compact(x_min),
                format_compact(x_max),
                format_compact(y_min),
                format_compact(y_max),
                format_compact(cached.render.z_min),
                format_compact(cached.render.z_max),
            );
        }
        if !scene.implicits.is_empty() && scene.curves_1d.is_empty() {
            return format!(
                "{}: {} ≤ x ≤ {}, {} ≤ y ≤ {}",
                s.implicit_prefix,
                format_compact(x_min),
                format_compact(x_max),
                format_compact(y_min),
                format_compact(y_max),
            );
        }
        if !scene.parametrics.is_empty() && scene.curves_1d.is_empty() {
            let t0 = scene.bounds.t_min.unwrap_or(DEFAULT_T_MIN);
            let t1 = scene.bounds.t_max.unwrap_or(DEFAULT_T_MAX);
            return format!(
                "{}: {} ≤ t ≤ {}",
                s.parametric_prefix,
                format_compact(t0),
                format_compact(t1),
            );
        }
        if !scene.polars.is_empty() && scene.curves_1d.is_empty() {
            let t0 = scene.bounds.t_min.unwrap_or(DEFAULT_T_MIN);
            let t1 = scene.bounds.t_max.unwrap_or(DEFAULT_T_MAX);
            return format!(
                "{}: {} ≤ θ ≤ {}",
                s.polar_prefix,
                format_compact(t0),
                format_compact(t1),
            );
        }
        format!(
            "{}: {} ≤ x ≤ {}",
            s.range_prefix,
            format_compact(x_min),
            format_compact(x_max),
        )
    }

    fn render_plot_card(&mut self, ui: &mut egui::Ui, dark_mode: bool) {
        let scene_opt = match &self.outcome {
            Ok(EvalOutcome::Plot(scene)) => Some((**scene).clone()),
            _ => None,
        };

        let frame_resp = card_frame(dark_mode).show(ui, |ui| {
            let show_legend = scene_opt
                .as_ref()
                .map(|sc| {
                    sc.has_multiple_items()
                        || sc.curves_1d.iter().any(|c| c.show_label)
                        || !sc.implicits.is_empty()
                })
                .unwrap_or(false);

            let square_aspect = scene_opt
                .as_ref()
                .map(|sc| {
                    sc.curves_1d.is_empty()
                        && (sc.field.is_some()
                            || !sc.implicits.is_empty()
                            || !sc.parametrics.is_empty()
                            || !sc.polars.is_empty())
                        && sc.bounds.x_min.is_none()
                        && sc.bounds.y_min.is_none()
                })
                .unwrap_or(false);

            let field_hover_info = scene_opt
                .as_ref()
                .and_then(|sc| sc.field.as_ref().map(|f| (sc.env.clone(), f.expr.clone())));

            let mut plot = Plot::new("arithm_plot")
                .x_axis_label("x")
                .y_axis_label("y")
                .auto_bounds([false, false])
                .allow_double_click_reset(false)
                .allow_drag(true)
                .allow_zoom(true)
                .allow_scroll(true)
                .allow_boxed_zoom(true)
                .show_axes(true)
                .show_grid(true)
                .coordinates_formatter(
                    Corner::RightBottom,
                    CoordinatesFormatter::new(move |pt, _| {
                        if let Some((ref env, ref expr)) = field_hover_info {
                            let z = env.eval_2d(expr, pt.x, pt.y);
                            format!(
                                "x = {}, y = {}, z = {}",
                                format_compact(pt.x),
                                format_compact(pt.y),
                                format_scalar(z)
                            )
                        } else {
                            format!("({}, {})", format_compact(pt.x), format_compact(pt.y))
                        }
                    }),
                );

            if show_legend {
                plot = plot.legend(Legend::default());
            }
            if square_aspect {
                plot = plot.data_aspect(1.0);
            }
            if scene_opt.as_ref().is_some_and(|sc| sc.field.is_some()) {
                plot = plot.height((ui.available_height() - 26.0).max(120.0));
            }

            let was_reset = self.pending_bounds_reset;
            let bounds_to_apply = if was_reset {
                self.pending_resize_bounds = None;
                let base = match &scene_opt {
                    Some(scene) => self.compute_initial_bounds(scene),
                    None => PlotBounds::from_min_max(
                        [self.settings.default_x_min, -1.0],
                        [self.settings.default_x_max, 1.0],
                    ),
                };
                if square_aspect {
                    let min_span = base.width().min(base.height()).max(1e-9);
                    self.square_min_span = Some(min_span);
                    if let Some(frame_sz) = self.last_plot_frame_size
                        && frame_sz.x > 1.0
                        && frame_sz.y > 1.0
                    {
                        let c = base.center();
                        Some(fit_square_bounds(
                            [c.x, c.y],
                            min_span,
                            f64::from(frame_sz.x),
                            f64::from(frame_sz.y),
                        ))
                    } else {
                        Some(base)
                    }
                } else {
                    self.square_min_span = None;
                    Some(base)
                }
            } else {
                self.pending_resize_bounds.take()
            };

            let mut observed_bounds = self.visible_bounds;
            let mut needs_refine_repaint = false;

            let plot_resp = plot.show(ui, |plot_ui| {
                if let Some(bounds) = bounds_to_apply {
                    plot_ui.set_plot_bounds(bounds);
                }

                let cur = plot_ui.plot_bounds();
                let new_bounds = [cur.min()[0], cur.max()[0], cur.min()[1], cur.max()[1]];
                if bounds_differ(observed_bounds, new_bounds) {
                    observed_bounds = new_bounds;
                    self.bounds_changed_at = Instant::now();
                }

                let Some(scene) = &scene_opt else {
                    return;
                };

                let [x_min, x_max, y_min, y_max] = new_bounds;
                let y_span = (y_max - y_min).abs().max(1e-6);

                // Coarse fast evaluation while panning/zooming, crisp refinement 120 ms after settling.
                let settled = self.bounds_changed_at.elapsed().as_millis() >= 120;
                let grid_res = if settled { 148 } else { 64 };
                if !settled && (scene.field.is_some() || !scene.implicits.is_empty()) {
                    needs_refine_repaint = true;
                }

                // 1. 2D Scalar field (heatmap + contours)
                if let Some(field) = &scene.field {
                    let key = make_grid_key(self.generation, new_bounds, grid_res, dark_mode);
                    let needs_rebuild = self
                        .cached_field
                        .as_ref()
                        .map(|c| c.key != key)
                        .unwrap_or(true);
                    if needs_rebuild {
                        let render = evaluate_field_2d(
                            &scene.env,
                            &field.expr,
                            x_min,
                            x_max,
                            y_min,
                            y_max,
                            grid_res,
                            grid_res,
                            dark_mode,
                        );
                        let img = ColorImage::from_rgba_unmultiplied(
                            [render.width, render.height],
                            &render.rgba,
                        );
                        let texture = plot_ui.ctx().load_texture(
                            "arithm_field_2d",
                            img,
                            TextureOptions::LINEAR,
                        );
                        self.cached_field = Some(CachedField {
                            key,
                            render,
                            texture,
                        });
                    }
                    if let Some(cached) = &self.cached_field {
                        let center = PlotPoint::new(
                            0.5 * (cached.render.x_min + cached.render.x_max),
                            0.5 * (cached.render.y_min + cached.render.y_max),
                        );
                        let size = Vec2::new(
                            (cached.render.x_max - cached.render.x_min) as f32,
                            (cached.render.y_max - cached.render.y_min) as f32,
                        );
                        plot_ui.image(PlotImage::new(
                            field.label.clone(),
                            cached.texture.id(),
                            center,
                            size,
                        ));
                        let contour_color = if dark_mode {
                            Color32::from_rgba_unmultiplied(255, 255, 255, 130)
                        } else {
                            Color32::from_rgba_unmultiplied(20, 24, 32, 130)
                        };
                        for poly in &cached.render.contours {
                            plot_ui.line(
                                Line::new("", PlotPoints::new(poly.clone()))
                                    .color(contour_color)
                                    .width(1.1),
                            );
                        }
                    }
                } else {
                    self.cached_field = None;
                }

                let mut color_idx = 0usize;

                // 2. Implicit 2D equations & inequalities
                if !scene.implicits.is_empty() {
                    let key = make_grid_key(self.generation, new_bounds, grid_res, dark_mode);
                    let needs_rebuild = self
                        .cached_implicits
                        .as_ref()
                        .map(|c| c.key != key)
                        .unwrap_or(true);
                    if needs_rebuild {
                        let mut rendered = Vec::with_capacity(scene.implicits.len());
                        for (idx, imp) in scene.implicits.iter().enumerate() {
                            let c = curve_color(idx, dark_mode);
                            let r = evaluate_implicit_2d(
                                &scene.env,
                                imp,
                                x_min,
                                x_max,
                                y_min,
                                y_max,
                                grid_res,
                                grid_res,
                                [c.r(), c.g(), c.b()],
                            );
                            let tex = r.region_rgba.as_ref().map(|(w, h, rgba)| {
                                let img = ColorImage::from_rgba_unmultiplied([*w, *h], rgba);
                                plot_ui.ctx().load_texture(
                                    format!("arithm_imp_{idx}"),
                                    img,
                                    TextureOptions::LINEAR,
                                )
                            });
                            rendered.push((r, tex));
                        }
                        self.cached_implicits = Some(CachedImplicit {
                            key,
                            items: rendered,
                        });
                    }

                    if let Some(cached) = &self.cached_implicits {
                        for (imp_render, tex_opt) in &cached.items {
                            let color = curve_color(color_idx, dark_mode);
                            color_idx += 1;
                            if let Some(tex) = tex_opt {
                                let center = PlotPoint::new(
                                    0.5 * (imp_render.x_min + imp_render.x_max),
                                    0.5 * (imp_render.y_min + imp_render.y_max),
                                );
                                let size = Vec2::new(
                                    (imp_render.x_max - imp_render.x_min) as f32,
                                    (imp_render.y_max - imp_render.y_min) as f32,
                                );
                                plot_ui.image(PlotImage::new("", tex.id(), center, size));
                            }
                            for (seg_idx, poly) in imp_render.contours.iter().enumerate() {
                                let name = if seg_idx == 0 {
                                    imp_render.label.as_str()
                                } else {
                                    ""
                                };
                                plot_ui.line(
                                    Line::new(name, PlotPoints::new(poly.clone()))
                                        .color(color)
                                        .width(2.2),
                                );
                            }
                        }
                    }
                } else {
                    self.cached_implicits = None;
                }

                // 3. Explicit 1D curves
                for curve in &scene.curves_1d {
                    let color = curve_color(color_idx, dark_mode);
                    color_idx += 1;
                    let segments = sample_explicit_1d(
                        &scene.env,
                        &curve.expr,
                        x_min,
                        x_max,
                        Some(y_span),
                        1024,
                    );
                    for (seg_idx, seg) in segments.into_iter().enumerate() {
                        let name = if seg_idx == 0 && show_legend {
                            curve.label.as_str()
                        } else {
                            ""
                        };
                        plot_ui.line(
                            Line::new(name, PlotPoints::new(seg))
                                .color(color)
                                .width(2.3),
                        );
                    }
                }

                // 4. Parametric 2D curves
                let t_min = scene.bounds.t_min.unwrap_or(DEFAULT_T_MIN);
                let t_max = scene.bounds.t_max.unwrap_or(DEFAULT_T_MAX);
                for param in &scene.parametrics {
                    let color = curve_color(color_idx, dark_mode);
                    color_idx += 1;
                    let segments = sample_parametric(&scene.env, param, t_min, t_max, 1024);
                    for (seg_idx, seg) in segments.into_iter().enumerate() {
                        let name = if seg_idx == 0 && show_legend {
                            param.label.as_str()
                        } else {
                            ""
                        };
                        plot_ui.line(
                            Line::new(name, PlotPoints::new(seg))
                                .color(color)
                                .width(2.3),
                        );
                    }
                }

                // 5. Polar 2D curves
                for polar in &scene.polars {
                    let color = curve_color(color_idx, dark_mode);
                    color_idx += 1;
                    let segments = sample_polar(&scene.env, polar, t_min, t_max, 1024);
                    for (seg_idx, seg) in segments.into_iter().enumerate() {
                        let name = if seg_idx == 0 && show_legend {
                            polar.label.as_str()
                        } else {
                            ""
                        };
                        plot_ui.line(
                            Line::new(name, PlotPoints::new(seg))
                                .color(color)
                                .width(2.3),
                        );
                    }
                }
            });

            let actual_bounds = *plot_resp.transform.bounds();
            let actual_arr = [
                actual_bounds.min()[0],
                actual_bounds.max()[0],
                actual_bounds.min()[1],
                actual_bounds.max()[1],
            ];
            let frame_size = plot_resp.transform.frame().size();
            let frame_resized = self.last_plot_frame_size.is_some_and(|prev| {
                (prev.x - frame_size.x).abs() > 0.5 || (prev.y - frame_size.y).abs() > 0.5
            });
            if frame_size.x > 1.0 && frame_size.y > 1.0 {
                self.last_plot_frame_size = Some(frame_size);
            }

            if square_aspect && frame_size.x > 1.0 && frame_size.y > 1.0 {
                if frame_resized || was_reset {
                    let min_span = *self.square_min_span.get_or_insert_with(|| {
                        actual_bounds.width().min(actual_bounds.height()).max(1e-9)
                    });
                    let c = actual_bounds.center();
                    let target = fit_square_bounds(
                        [c.x, c.y],
                        min_span,
                        f64::from(frame_size.x),
                        f64::from(frame_size.y),
                    );
                    let target_arr = [
                        target.min()[0],
                        target.max()[0],
                        target.min()[1],
                        target.max()[1],
                    ];
                    if bounds_differ(actual_arr, target_arr) {
                        self.pending_resize_bounds = Some(target);
                        ui.ctx().request_repaint();
                    }
                } else {
                    self.square_min_span =
                        Some(actual_bounds.width().min(actual_bounds.height()).max(1e-9));
                }
            } else if !square_aspect {
                self.square_min_span = None;
                self.pending_resize_bounds = None;
            }

            self.pending_bounds_reset = plot_resp.response.double_clicked();
            self.visible_bounds = actual_arr;
            if bounds_differ(observed_bounds, actual_arr) {
                self.bounds_changed_at = Instant::now();
            }
            if needs_refine_repaint {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(130));
            }

            // Compact horizontal colormap bar for 2D scalar fields.
            if let Some(cached) = &self.cached_field {
                ui.add_space(4.0);
                render_color_scale_bar(ui, cached.render.z_min, cached.render.z_max, dark_mode);
            }
        });

        self.last_plot_rect = Some(frame_resp.response.rect);
    }

    fn render_info_modal(&mut self, ctx: &egui::Context, s: &Strings, dark_mode: bool) {
        if !self.show_info {
            return;
        }

        let screen = ctx.content_rect();
        let mut close_requested = false;
        let mut chosen_expr: Option<String> = None;

        // Subtle dimming backdrop; clicking outside the card dismisses the modal.
        let scrim_color = if dark_mode {
            Color32::from_black_alpha(120)
        } else {
            Color32::from_rgba_unmultiplied(18, 24, 38, 68)
        };
        egui::Area::new(egui::Id::unique("arithm_info_backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
                ui.painter()
                    .rect_filled(rect, CornerRadius::ZERO, scrim_color);
                if resp.clicked() {
                    close_requested = true;
                }
            });

        let modal_w = (screen.width() - 48.0).clamp(360.0, 560.0);
        let modal_h = (screen.height() - 48.0).clamp(280.0, 440.0);

        egui::Area::new(egui::Id::unique("arithm_info_modal"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                modal_frame(dark_mode).show(ui, |ui| {
                    ui.set_width(modal_w);
                    ui.set_height(modal_h);

                    // Top bar: Arithm segmented tab switcher + crisp close icon button.
                    ui.horizontal(|ui| {
                        let tab_w = (modal_w - 44.0).clamp(280.0, 440.0);
                        ui.allocate_ui(vec2(tab_w, 30.0), |ui| {
                            segmented_control(
                                ui,
                                &mut self.info_tab,
                                &[
                                    (InfoTab::Syntax, s.tab_syntax),
                                    (InfoTab::Settings, s.tab_settings),
                                    (InfoTab::About, s.tab_about),
                                    (InfoTab::Licenses, s.tab_licenses),
                                ],
                                dark_mode,
                            );
                        });

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon_button(ui, VectorIcon::Close, false, dark_mode, s.close_label)
                                .clicked()
                            {
                                close_requested = true;
                            }
                        });
                    });

                    ui.add_space(10.0);
                    subtle_divider(ui, dark_mode);
                    ui.add_space(12.0);

                    match self.info_tab {
                        InfoTab::Syntax => {
                            if let Some(expr) = self.render_syntax_tab(ui, s, dark_mode) {
                                chosen_expr = Some(expr);
                            }
                        }
                        InfoTab::Settings => {
                            self.render_settings_tab(ui, s, dark_mode);
                        }
                        InfoTab::About => {
                            self.render_about_tab(ui, ctx, s, dark_mode);
                        }
                        InfoTab::Licenses => {
                            self.render_licenses_tab(ui, s, dark_mode);
                        }
                    }
                });
            });

        if let Some(expr) = chosen_expr {
            self.show_info = false;
            self.set_expression(expr);
        } else if close_requested {
            self.show_info = false;
            self.refocus_input = true;
        }
    }

    fn render_syntax_tab(&self, ui: &mut egui::Ui, s: &Strings, dark_mode: bool) -> Option<String> {
        let muted = muted_text_color(dark_mode);
        let primary = primary_text_color(dark_mode);
        let mut chosen_expr: Option<String> = None;

        egui::ScrollArea::vertical()
            .id_salt("syntax_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let chip_col_w = (ui.available_width() * 0.45).clamp(184.0, 228.0);

                for (sec_idx, sec) in s.syntax_sections.iter().enumerate() {
                    if sec_idx > 0 {
                        ui.add_space(10.0);
                    }
                    ui.label(
                        egui::RichText::new(sec.heading)
                            .font(FontId::new(12.0, FontFamily::Proportional))
                            .strong()
                            .color(muted),
                    );
                    ui.add_space(4.0);

                    inset_card_frame(dark_mode)
                        .inner_margin(egui::Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            for (row_idx, entry) in sec.entries.iter().enumerate() {
                                if row_idx > 0 {
                                    ui.add_space(3.0);
                                    subtle_divider(ui, dark_mode);
                                    ui.add_space(3.0);
                                }
                                ui.horizontal(|ui| {
                                    ui.allocate_ui_with_layout(
                                        vec2(chip_col_w, 26.0),
                                        egui::Layout::left_to_right(egui::Align::Center),
                                        |ui| {
                                            ui.set_min_width(chip_col_w);
                                            let dot =
                                                entry.kind.map(|k| example_dot_color(k, dark_mode));
                                            let resp = pill_chip(
                                                ui,
                                                entry.expression,
                                                dot,
                                                true,
                                                chip_col_w - 8.0,
                                                dark_mode,
                                            )
                                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                                            let resp = if entry.try_expr != entry.expression {
                                                resp.on_hover_text(entry.try_expr)
                                            } else {
                                                resp
                                            };
                                            if resp.clicked() {
                                                chosen_expr = Some(entry.try_expr.to_owned());
                                            }
                                        },
                                    );
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(entry.description)
                                                .font(FontId::new(13.0, FontFamily::Proportional))
                                                .color(primary),
                                        )
                                        .wrap(),
                                    );
                                });
                            }
                        });
                }

                // Built-in functions reference
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new(s.syntax_functions_heading)
                        .font(FontId::new(12.0, FontFamily::Proportional))
                        .strong()
                        .color(muted),
                );
                ui.add_space(4.0);
                inset_card_frame(dark_mode)
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        for (idx, group) in s.function_groups.iter().enumerate() {
                            if idx > 0 {
                                ui.add_space(5.0);
                                subtle_divider(ui, dark_mode);
                                ui.add_space(5.0);
                            }
                            ui.label(
                                egui::RichText::new(group.heading)
                                    .font(FontId::new(11.5, FontFamily::Proportional))
                                    .color(muted),
                            );
                            ui.add_space(2.0);
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(group.names)
                                        .font(FontId::new(12.2, FontFamily::Monospace))
                                        .color(primary),
                                )
                                .wrap(),
                            );
                        }
                    });

                // Keyboard & plot shortcuts
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new(s.syntax_shortcuts_heading)
                        .font(FontId::new(12.0, FontFamily::Proportional))
                        .strong()
                        .color(muted),
                );
                ui.add_space(4.0);
                inset_card_frame(dark_mode)
                    .inner_margin(egui::Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let key_col_w = 148.0;
                        for (idx, sc) in s.shortcuts.iter().enumerate() {
                            if idx > 0 {
                                ui.add_space(4.0);
                                subtle_divider(ui, dark_mode);
                                ui.add_space(4.0);
                            }
                            ui.horizontal(|ui| {
                                ui.allocate_ui_with_layout(
                                    vec2(key_col_w, 22.0),
                                    egui::Layout::left_to_right(egui::Align::Center),
                                    |ui| {
                                        ui.set_min_width(key_col_w);
                                        badge_pill(ui, sc.shortcut, true, dark_mode);
                                    },
                                );
                                ui.label(
                                    egui::RichText::new(sc.description)
                                        .font(FontId::new(12.8, FontFamily::Proportional))
                                        .color(primary),
                                );
                            });
                        }
                    });

                ui.add_space(4.0);
            });

        chosen_expr
    }

    fn render_settings_tab(&mut self, ui: &mut egui::Ui, s: &Strings, dark_mode: bool) {
        let mut settings_changed = false;
        let muted = muted_text_color(dark_mode);
        let label_col_w = 112.0;

        inset_card_frame(dark_mode).show(ui, |ui| {
            ui.set_width(ui.available_width());

            // Theme
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(
                    vec2(label_col_w, 30.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_min_width(label_col_w);
                        ui.label(
                            egui::RichText::new(s.theme_label)
                                .font(FontId::new(13.0, FontFamily::Proportional))
                                .color(muted),
                        );
                    },
                );
                let control_w = ui.available_width().clamp(210.0, 300.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.allocate_ui_with_layout(
                        vec2(control_w, 30.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            if segmented_control(
                                ui,
                                &mut self.settings.theme,
                                &[
                                    (ThemePreference::System, s.theme_system),
                                    (ThemePreference::Light, s.theme_light),
                                    (ThemePreference::Dark, s.theme_dark),
                                ],
                                dark_mode,
                            ) {
                                settings_changed = true;
                            }
                        },
                    );
                });
            });

            ui.add_space(8.0);
            subtle_divider(ui, dark_mode);
            ui.add_space(8.0);

            // Language
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(
                    vec2(label_col_w, 30.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_min_width(label_col_w);
                        ui.label(
                            egui::RichText::new(s.language_label)
                                .font(FontId::new(13.0, FontFamily::Proportional))
                                .color(muted),
                        );
                    },
                );
                let control_w = ui.available_width().clamp(210.0, 300.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.allocate_ui_with_layout(
                        vec2(control_w, 30.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            if segmented_control(
                                ui,
                                &mut self.settings.language,
                                &[
                                    (LanguagePreference::System, s.language_system),
                                    (LanguagePreference::English, "English"),
                                    (LanguagePreference::German, "Deutsch"),
                                ],
                                dark_mode,
                            ) {
                                settings_changed = true;
                            }
                        },
                    );
                });
            });
        });

        if settings_changed {
            save_settings(&self.settings);
        }
    }

    fn render_about_tab(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        s: &Strings,
        dark_mode: bool,
    ) {
        let muted = muted_text_color(dark_mode);
        let primary = primary_text_color(dark_mode);
        let link_color = ui.visuals().hyperlink_color;
        let icon_id = self.ensure_app_icon(ctx).map(|t| t.id());

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            if let Some(tex_id) = icon_id {
                ui.add(
                    egui::Image::new(egui::load::SizedTexture::new(tex_id, vec2(52.0, 52.0)))
                        .corner_radius(CornerRadius::same(11)),
                );
            }
            ui.vertical(|ui| {
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Arithm")
                            .font(FontId::new(21.0, FontFamily::Proportional))
                            .strong()
                            .color(primary),
                    );
                    badge_pill(
                        ui,
                        &format!("{} {APP_VERSION}", s.version_label),
                        false,
                        dark_mode,
                    );
                });
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(s.about_summary)
                            .font(FontId::new(13.2, FontFamily::Proportional))
                            .color(muted),
                    )
                    .wrap(),
                );
            });
        });

        ui.add_space(18.0);

        let mut open_mit_license = false;
        let label_col_w = 108.0;
        inset_card_frame(dark_mode).show(ui, |ui| {
            ui.set_width(ui.available_width());

            // Author
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(
                    vec2(label_col_w, 22.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_min_width(label_col_w);
                        ui.label(
                            egui::RichText::new(s.about_author_label)
                                .font(FontId::new(12.8, FontFamily::Proportional))
                                .color(muted),
                        );
                    },
                );
                ui.label(
                    egui::RichText::new(s.about_author_value)
                        .font(FontId::new(13.2, FontFamily::Proportional))
                        .color(primary),
                );
            });

            ui.add_space(7.0);
            subtle_divider(ui, dark_mode);
            ui.add_space(7.0);

            // License (clickable -> jumps to Licenses tab with MIT expanded)
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(
                    vec2(label_col_w, 22.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_min_width(label_col_w);
                        ui.label(
                            egui::RichText::new(s.about_license_label)
                                .font(FontId::new(12.8, FontFamily::Proportional))
                                .color(muted),
                        );
                    },
                );
                let resp = ui
                    .add(
                        egui::Label::new(
                            egui::RichText::new(s.about_license_value)
                                .font(FontId::new(13.2, FontFamily::Proportional))
                                .color(link_color),
                        )
                        .sense(egui::Sense::click()),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                if resp.clicked() {
                    open_mit_license = true;
                }
            });

            ui.add_space(7.0);
            subtle_divider(ui, dark_mode);
            ui.add_space(7.0);

            // Public GitHub repository link
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(
                    vec2(label_col_w, 22.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_min_width(label_col_w);
                        ui.label(
                            egui::RichText::new(s.about_source_label)
                                .font(FontId::new(12.8, FontFamily::Proportional))
                                .color(muted),
                        );
                    },
                );
                let display_url = REPOSITORY_URL
                    .strip_prefix("https://")
                    .unwrap_or(REPOSITORY_URL);
                ui.hyperlink_to(
                    egui::RichText::new(format!("{display_url} ↗"))
                        .font(FontId::new(13.2, FontFamily::Proportional))
                        .color(link_color),
                    REPOSITORY_URL,
                )
                .on_hover_text(REPOSITORY_URL);
            });
        });

        if open_mit_license {
            self.info_tab = InfoTab::Licenses;
            self.license_view = LicenseView::FullTexts;
            self.license_filter.clear();
            self.expanded_license = Some(0);
        }
    }

    fn render_licenses_tab(&mut self, ui: &mut egui::Ui, s: &Strings, dark_mode: bool) {
        let notices = bundled_notices();
        let muted = muted_text_color(dark_mode);
        let primary = primary_text_color(dark_mode);
        let link_color = ui.visuals().hyperlink_color;

        ui.add(
            egui::Label::new(
                egui::RichText::new(s.licenses_intro)
                    .font(FontId::new(12.4, FontFamily::Proportional))
                    .color(muted),
            )
            .wrap(),
        );
        ui.add_space(8.0);

        // Compact view switcher (Components | License texts) + filter input on one row
        ui.horizontal(|ui| {
            let switcher_w = 212.0;
            ui.allocate_ui(vec2(switcher_w, 30.0), |ui| {
                segmented_control(
                    ui,
                    &mut self.license_view,
                    &[
                        (LicenseView::Components, s.licenses_view_components),
                        (LicenseView::FullTexts, s.licenses_view_texts),
                    ],
                    dark_mode,
                );
            });

            inset_card_frame(dark_mode)
                .inner_margin(egui::Margin::symmetric(10, 5))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let clear_reserve = if self.license_filter.is_empty() {
                            0.0
                        } else {
                            28.0
                        };
                        let w = (ui.available_width() - clear_reserve).max(90.0);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.license_filter)
                                .hint_text(s.licenses_filter_hint)
                                .font(FontId::new(12.5, FontFamily::Proportional))
                                .frame(egui::Frame::NONE)
                                .desired_width(w),
                        );
                        if !self.license_filter.is_empty() {
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if icon_button(
                                        ui,
                                        VectorIcon::Close,
                                        false,
                                        dark_mode,
                                        s.close_label,
                                    )
                                    .clicked()
                                    {
                                        self.license_filter.clear();
                                    }
                                },
                            );
                        }
                    });
                });
        });

        ui.add_space(10.0);

        let query = self.license_filter.trim().to_ascii_lowercase();

        match self.license_view {
            LicenseView::Components => {
                let matching_crates: Vec<_> = notices
                    .crates
                    .iter()
                    .filter(|c| {
                        query.is_empty()
                            || c.name.to_ascii_lowercase().contains(&query)
                            || c.license.to_ascii_lowercase().contains(&query)
                            || c.version.to_ascii_lowercase().contains(&query)
                    })
                    .collect();

                let matching_fonts: Vec<_> = notices
                    .fonts
                    .iter()
                    .filter(|f| {
                        query.is_empty()
                            || f.name.to_ascii_lowercase().contains(&query)
                            || f.detail.to_ascii_lowercase().contains(&query)
                    })
                    .collect();

                egui::ScrollArea::vertical()
                    .id_salt("licenses_components_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());

                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(s.licenses_crates_heading)
                                    .font(FontId::new(12.0, FontFamily::Proportional))
                                    .strong()
                                    .color(muted),
                            );
                            badge_pill(ui, &format!("{}", matching_crates.len()), false, dark_mode);
                        });
                        ui.add_space(5.0);

                        inset_card_frame(dark_mode)
                            .inner_margin(egui::Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                if matching_crates.is_empty() {
                                    ui.label(
                                        egui::RichText::new(s.licenses_empty_filter)
                                            .font(FontId::new(12.5, FontFamily::Proportional))
                                            .color(muted),
                                    );
                                } else {
                                    for (idx, c) in matching_crates.iter().enumerate() {
                                        if idx > 0 {
                                            ui.add_space(4.0);
                                            subtle_divider(ui, dark_mode);
                                            ui.add_space(4.0);
                                        }
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                egui::RichText::new(&c.name)
                                                    .font(FontId::new(12.4, FontFamily::Monospace))
                                                    .strong()
                                                    .color(primary),
                                            );
                                            ui.label(
                                                egui::RichText::new(&c.version)
                                                    .font(FontId::new(11.6, FontFamily::Monospace))
                                                    .color(muted),
                                            );

                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    ui.spacing_mut().item_spacing.x = 8.0;
                                                    if !c.url.is_empty() {
                                                        let host = short_url_label(&c.url);
                                                        ui.hyperlink_to(
                                                            egui::RichText::new(format!(
                                                                "{host} ↗"
                                                            ))
                                                            .font(FontId::new(
                                                                11.6,
                                                                FontFamily::Proportional,
                                                            ))
                                                            .color(link_color),
                                                            &c.url,
                                                        )
                                                        .on_hover_text(&c.url);
                                                    }
                                                    let short_lic = truncate_license(&c.license);
                                                    let badge = badge_pill(
                                                        ui, &short_lic, false, dark_mode,
                                                    );
                                                    if short_lic != c.license {
                                                        badge.on_hover_text(&c.license);
                                                    }
                                                },
                                            );
                                        });
                                    }
                                }
                            });

                        if !matching_fonts.is_empty() {
                            ui.add_space(12.0);
                            ui.label(
                                egui::RichText::new(s.licenses_fonts_heading)
                                    .font(FontId::new(12.0, FontFamily::Proportional))
                                    .strong()
                                    .color(muted),
                            );
                            ui.add_space(5.0);
                            inset_card_frame(dark_mode)
                                .inner_margin(egui::Margin::symmetric(12, 8))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    for (idx, font) in matching_fonts.iter().enumerate() {
                                        if idx > 0 {
                                            ui.add_space(5.0);
                                            subtle_divider(ui, dark_mode);
                                            ui.add_space(5.0);
                                        }
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                egui::RichText::new(&font.name)
                                                    .font(FontId::new(
                                                        12.6,
                                                        FontFamily::Proportional,
                                                    ))
                                                    .strong()
                                                    .color(primary),
                                            );
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if let Some(url) = &font.url {
                                                        let host = short_url_label(url);
                                                        ui.hyperlink_to(
                                                            egui::RichText::new(format!(
                                                                "{host} ↗"
                                                            ))
                                                            .font(FontId::new(
                                                                11.6,
                                                                FontFamily::Proportional,
                                                            ))
                                                            .color(link_color),
                                                            url,
                                                        )
                                                        .on_hover_text(url);
                                                    }
                                                    if !font.detail.is_empty() {
                                                        let short_detail =
                                                            truncate_license(&font.detail);
                                                        let badge = badge_pill(
                                                            ui,
                                                            &short_detail,
                                                            false,
                                                            dark_mode,
                                                        );
                                                        if short_detail != font.detail {
                                                            badge.on_hover_text(&font.detail);
                                                        }
                                                    }
                                                },
                                            );
                                        });
                                    }
                                });
                        }

                        ui.add_space(4.0);
                    });
            }
            LicenseView::FullTexts => {
                let matching_texts: Vec<_> = notices
                    .license_texts
                    .iter()
                    .enumerate()
                    .filter(|(_, l)| {
                        query.is_empty()
                            || l.title.to_ascii_lowercase().contains(&query)
                            || l.body.to_ascii_lowercase().contains(&query)
                    })
                    .collect();

                egui::ScrollArea::vertical()
                    .id_salt("licenses_texts_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());

                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(s.licenses_full_texts_heading)
                                    .font(FontId::new(12.0, FontFamily::Proportional))
                                    .strong()
                                    .color(muted),
                            );
                            badge_pill(ui, &format!("{}", matching_texts.len()), false, dark_mode);
                        });
                        ui.add_space(6.0);

                        if matching_texts.is_empty() {
                            inset_card_frame(dark_mode).show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(
                                    egui::RichText::new(s.licenses_empty_filter)
                                        .font(FontId::new(12.5, FontFamily::Proportional))
                                        .color(muted),
                                );
                            });
                        } else {
                            for (orig_idx, lic) in matching_texts {
                                let is_open = self.expanded_license == Some(orig_idx);
                                if disclosure_row(ui, &lic.title, is_open, dark_mode).clicked() {
                                    self.expanded_license =
                                        if is_open { None } else { Some(orig_idx) };
                                }
                                if is_open {
                                    ui.add_space(4.0);
                                    inset_card_frame(dark_mode).show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(&lic.body)
                                                    .font(FontId::new(11.3, FontFamily::Monospace))
                                                    .color(primary),
                                            )
                                            .wrap(),
                                        );
                                    });
                                }
                                ui.add_space(5.0);
                            }
                        }

                        ui.add_space(4.0);
                    });
            }
        }
    }
}

impl eframe::App for ArithmApp {
    /// Also runs while the window is minimized, unlike `ui`.
    fn logic(&mut self, _ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.take_show_requests();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if let Some(hwnd) = self.cloaked_hwnd {
            self.startup_frames = self.startup_frames.saturating_add(1);
            if self.startup_frames >= 3 {
                set_window_cloaked(hwnd, false);
                self.cloaked_hwnd = None;
            } else {
                ctx.request_repaint();
            }
        }
        self.handle_shortcuts(&ctx);
        self.track_window_geometry(&ctx);

        let dark_mode = resolve_dark_mode(&ctx, self.settings.theme);
        if self.last_dark_mode != Some(dark_mode) {
            apply_theme(&ctx, dark_mode);
            self.last_dark_mode = Some(dark_mode);
        }

        let lang = Language::resolve(self.settings.language);
        let s = lang.strings();

        let panel_fill = ctx.global_style().visuals.panel_fill;

        // Top header: Input + Output cards spanning full width.
        egui::Panel::top("arithm_header")
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(panel_fill)
                    .inner_margin(egui::Margin {
                        left: 10,
                        right: 10,
                        top: 10,
                        bottom: 4,
                    }),
            )
            .show(ui, |ui| {
                self.render_top_input_card(ui, s, dark_mode);
                ui.add_space(6.0);
                self.render_output_card(ui, lang, s, dark_mode);
            });

        // Main plot area (always visible, fills all remaining space).
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(panel_fill)
                    .inner_margin(egui::Margin {
                        left: 10,
                        right: 10,
                        top: 4,
                        bottom: 10,
                    }),
            )
            .show(ui, |ui| {
                self.render_plot_card(ui, dark_mode);
            });

        self.render_info_modal(&ctx, s, dark_mode);
    }

    fn on_exit(&mut self) {
        if let Some(hwnd) = self.cloaked_hwnd.take() {
            set_window_cloaked(hwnd, false);
        }
        if let Some(st) = &self.tracked_window {
            self.settings.window = Some(st.clone());
        }
        save_settings(&self.settings);
    }
}

fn render_color_scale_bar(ui: &mut egui::Ui, z_min: f64, z_max: f64, dark_mode: bool) {
    ui.horizontal(|ui| {
        let label_color = muted_text_color(dark_mode);
        ui.label(
            egui::RichText::new(format_compact(z_min))
                .font(FontId::new(11.5, FontFamily::Monospace))
                .color(label_color),
        );
        let bar_w = (ui.available_width() - 68.0).clamp(60.0, 220.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(bar_w, 10.0), egui::Sense::hover());
        let painter = ui.painter();
        let steps = 24usize;
        let step_w = rect.width() / steps as f32;
        for i in 0..steps {
            let t = i as f64 / (steps - 1) as f64;
            let [r, g, b] = colormap_viridis(t);
            let right_x = if i + 1 == steps {
                rect.right()
            } else {
                rect.left() + (i + 1) as f32 * step_w + 0.5
            };
            let seg = Rect::from_min_max(
                egui::pos2(rect.left() + i as f32 * step_w, rect.top()),
                egui::pos2(right_x, rect.bottom()),
            );
            let rounding = if i == 0 {
                CornerRadius {
                    nw: 4,
                    sw: 4,
                    ne: 0,
                    se: 0,
                }
            } else if i + 1 == steps {
                CornerRadius {
                    nw: 0,
                    sw: 0,
                    ne: 4,
                    se: 4,
                }
            } else {
                CornerRadius::ZERO
            };
            painter.rect_filled(seg, rounding, Color32::from_rgb(r, g, b));
        }
        let border = if dark_mode {
            Color32::from_rgb(66, 72, 86)
        } else {
            Color32::from_rgb(206, 212, 224)
        };
        painter.rect_stroke(
            rect,
            CornerRadius::same(4),
            egui::Stroke::new(1.0, border),
            egui::StrokeKind::Inside,
        );
        ui.label(
            egui::RichText::new(format_compact(z_max))
                .font(FontId::new(11.5, FontFamily::Monospace))
                .color(label_color),
        );
    });
}

fn truncate_license(lic: &str) -> String {
    let max_chars = 26;
    if lic.chars().count() <= max_chars {
        return lic.to_owned();
    }
    let truncated: String = lic.chars().take(max_chars - 1).collect();
    format!("{}…", truncated.trim_end())
}

fn format_compact(v: f64) -> String {
    if !v.is_finite() {
        return format_scalar(v);
    }
    let v = if v.abs() < 1e-12 { 0.0 } else { v };
    let abs = v.abs();
    if abs != 0.0 && !(1e-3..1e5).contains(&abs) {
        return format!("{v:.2e}");
    }
    let s = format!("{v:.3}");
    s.trim_end_matches('0').trim_end_matches('.').to_owned()
}

fn fit_square_bounds(center: [f64; 2], min_span: f64, frame_w: f64, frame_h: f64) -> PlotBounds {
    let span = min_span.max(1e-9);
    let w = frame_w.max(1.0);
    let h = frame_h.max(1.0);
    let (bw, bh) = if w >= h {
        (span * (w / h), span)
    } else {
        (span, span * (h / w))
    };
    PlotBounds::from_min_max(
        [center[0] - bw * 0.5, center[1] - bh * 0.5],
        [center[0] + bw * 0.5, center[1] + bh * 0.5],
    )
}

fn bounds_differ(a: [f64; 4], b: [f64; 4]) -> bool {
    let eps = ((a[1] - a[0]).abs() + (a[3] - a[2]).abs()).max(1e-6) * 1e-4;
    (0..4).any(|i| (a[i] - b[i]).abs() > eps)
}

fn make_grid_key(
    generation: u64,
    bounds: [f64; 4],
    resolution: usize,
    dark_mode: bool,
) -> GridCacheKey {
    let q = |v: f64| (v * 1000.0).round() as i64;
    GridCacheKey {
        generation,
        bounds: [q(bounds[0]), q(bounds[1]), q(bounds[2]), q(bounds[3])],
        resolution,
        dark_mode,
    }
}

fn copy_cropped_image_to_clipboard(image: &ColorImage, rect: Rect, ppp: f32) -> bool {
    let img_w = image.width();
    let img_h = image.height();
    let x0 = ((rect.left() * ppp).round().max(0.0) as usize).min(img_w);
    let y0 = ((rect.top() * ppp).round().max(0.0) as usize).min(img_h);
    let x1 = ((rect.right() * ppp).round().max(0.0) as usize).min(img_w);
    let y1 = ((rect.bottom() * ppp).round().max(0.0) as usize).min(img_h);
    if x1 <= x0 || y1 <= y0 {
        return false;
    }

    let w = x1 - x0;
    let h = y1 - y0;
    let pixels = image.pixels();
    let mut bytes = Vec::with_capacity(w * h * 4);
    for y in y0..y1 {
        let row_start = y * img_w;
        for x in x0..x1 {
            let c = pixels[row_start + x];
            bytes.extend_from_slice(&[c.r(), c.g(), c.b(), c.a()]);
        }
    }

    let Ok(mut clipboard) = arboard::Clipboard::new() else {
        return false;
    };
    clipboard
        .set_image(arboard::ImageData {
            width: w,
            height: h,
            bytes: std::borrow::Cow::Owned(bytes),
        })
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn square_aspect_resize_is_reversible_without_scale_ratcheting() {
        let initial_min_span = 2.3;
        let orig_w = 480.0;
        let orig_h = 360.0;
        let orig = fit_square_bounds([0.0, 0.0], initial_min_span, orig_w, orig_h);

        // Simulate repeated diagonal resizing across wide, tall, large and small viewports.
        let sizes = [
            (720.0, 380.0),
            (420.0, 620.0),
            (1100.0, 680.0),
            (320.0, 480.0),
            (960.0, 540.0),
            (500.0, 500.0),
            (orig_w, orig_h),
        ];
        let mut cur = orig;
        for (w, h) in sizes {
            let c = cur.center();
            let span = cur.width().min(cur.height());
            assert!(
                (span - initial_min_span).abs() < 1e-12,
                "minimum span drifted to {span}"
            );
            cur = fit_square_bounds([c.x, c.y], span, w, h);
            let data_aspect = (cur.width() / w) / (cur.height() / h);
            assert!(
                (data_aspect - 1.0).abs() < 1e-12,
                "1:1 data aspect violated: {data_aspect}"
            );
        }

        assert!((cur.min()[0] - orig.min()[0]).abs() < 1e-12);
        assert!((cur.max()[0] - orig.max()[0]).abs() < 1e-12);
        assert!((cur.min()[1] - orig.min()[1]).abs() < 1e-12);
        assert!((cur.max()[1] - orig.max()[1]).abs() < 1e-12);
    }
}
