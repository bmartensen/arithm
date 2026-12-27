use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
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
use crate::plot::{
    DEFAULT_T_MAX, DEFAULT_T_MIN, Field2DRender, Implicit2DRender, colormap_viridis,
    estimate_y_bounds, evaluate_field_2d, evaluate_implicit_2d, sample_explicit_1d,
    sample_parametric, sample_polar,
};
use crate::storage::{AppSettings, ThemePreference, WindowState, load_settings, save_settings};
use crate::theme::{
    VectorIcon, apply_theme, card_frame, curve_color, example_dot_color, icon_button,
    install_windows_fonts, pill_chip, resolve_dark_mode, segmented_control,
};
use crate::window::{MIN_WINDOW_HEIGHT, MIN_WINDOW_WIDTH, set_window_cloaked, win32_hwnd};

const THIRD_PARTY_NOTICES: &str = include_str!("../licenses/THIRD_PARTY_NOTICES.md");
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InfoTab {
    Syntax,
    About,
    Licenses,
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
    show_drawer: bool,
    show_info: bool,
    info_tab: InfoTab,
    last_dark_mode: Option<bool>,
    /// Tracks whether the viewport should reset to computed initial bounds on the next plot frame.
    pending_bounds_reset: bool,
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
    cached_field: Option<CachedField>,
    cached_implicits: Option<CachedImplicit>,
}

impl ArithmApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_windows_fonts(&cc.egui_ctx);
        let settings = load_settings();
        let dark_mode = resolve_dark_mode(&cc.egui_ctx, settings.theme);
        apply_theme(&cc.egui_ctx, dark_mode);

        let cloaked_hwnd = win32_hwnd(cc).filter(|&hwnd| set_window_cloaked(hwnd, true));
        let tracked_window = settings.window.clone();
        let visible_bounds = [settings.default_x_min, settings.default_x_max, -1.5, 1.5];
        Self {
            input: String::new(),
            generation: 0,
            outcome: Ok(EvalOutcome::Empty),
            settings,
            first_frame: true,
            refocus_input: true,
            show_drawer: false,
            show_info: false,
            info_tab: InfoTab::Syntax,
            last_dark_mode: Some(dark_mode),
            pending_bounds_reset: true,
            visible_bounds,
            bounds_changed_at: Instant::now(),
            last_plot_rect: None,
            copied_signal: Arc::new(AtomicBool::new(false)),
            copied_until: None,
            tracked_window,
            cloaked_hwnd,
            startup_frames: 0,
            cached_field: None,
            cached_implicits: None,
        }
    }

    /// Configure initial expression, sidebar, theme, language and demo history (for deterministic screenshots).
    pub fn configure_demo_state(
        &mut self,
        ctx: &egui::Context,
        expr: &str,
        show_drawer: bool,
        theme: ThemePreference,
        language: LanguagePreference,
        history: Vec<String>,
    ) {
        self.settings.theme = theme;
        self.settings.language = language;
        self.settings.history = history;
        let dark_mode = resolve_dark_mode(ctx, theme);
        apply_theme(ctx, dark_mode);
        self.last_dark_mode = Some(dark_mode);
        self.show_drawer = show_drawer;
        self.input = expr.to_owned();
        self.reevaluate(true);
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

    fn record_current_if_valid(&mut self) {
        if self.outcome.is_ok() && !self.input.trim().is_empty() {
            self.settings.record_history(&self.input);
            save_settings(&self.settings);
        }
    }

    fn set_expression(&mut self, expr: String, record_history: bool) {
        self.record_current_if_valid();
        self.input = expr;
        self.reevaluate(true);
        if record_history && self.outcome.is_ok() {
            self.settings.record_history(&self.input);
            save_settings(&self.settings);
        }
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
            self.show_info = !self.show_info;
        }
        if escape_pressed {
            if self.show_info {
                self.show_info = false;
            } else if self.show_drawer {
                self.show_drawer = false;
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
            ui.horizontal(|ui| {
                let button_reserve = 72.0;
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
                    if self.outcome.is_ok() && !self.input.trim().is_empty() {
                        self.settings.record_history(&self.input);
                        save_settings(&self.settings);
                    }
                    resp.request_focus();
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if icon_button(
                        ui,
                        VectorIcon::Info,
                        self.show_info,
                        dark_mode,
                        s.info_button,
                    )
                    .clicked()
                    {
                        self.show_info = !self.show_info;
                    }
                    if icon_button(
                        ui,
                        VectorIcon::SidebarRight,
                        self.show_drawer,
                        dark_mode,
                        s.toggle_panel,
                    )
                    .clicked()
                    {
                        self.show_drawer = !self.show_drawer;
                    }
                });
            });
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
            ui.set_min_height(28.0);
            ui.horizontal(|ui| match &self.outcome {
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
                        if icon_button(ui, VectorIcon::ResetView, false, dark_mode, s.reset_view)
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
                    let resp = ui.label(
                        egui::RichText::new(format!("{}: {}", s.invalid_expression, detail))
                            .font(FontId::new(13.5, FontFamily::Proportional))
                            .color(error_text),
                    );
                    resp.on_hover_text(&detail);
                }
            });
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

    fn render_sidebar(&mut self, ui: &mut egui::Ui, s: &Strings, dark_mode: bool) {
        let mut chosen_expr: Option<(String, bool)> = None;
        let mut settings_changed = false;
        let section_color = if dark_mode {
            Color32::from_rgb(154, 162, 178)
        } else {
            Color32::from_rgb(104, 114, 130)
        };

        card_frame(dark_mode).show(ui, |ui| {
            ui.set_min_height(ui.available_height());
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let chip_max_w = ui.available_width().max(120.0);

                    // --- Examples (Android/Material-style wrapping pills) ---
                    ui.label(
                        egui::RichText::new(s.examples_heading)
                            .font(FontId::new(12.0, FontFamily::Proportional))
                            .strong()
                            .color(section_color),
                    );
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                        for ex in s.examples {
                            let dot = Some(example_dot_color(ex.kind, dark_mode));
                            if pill_chip(ui, ex.label, dot, false, chip_max_w, dark_mode)
                                .on_hover_text(ex.expression)
                                .clicked()
                            {
                                chosen_expr = Some((ex.expression.to_owned(), true));
                            }
                        }
                    });

                    ui.add_space(9.0);
                    ui.separator();
                    ui.add_space(6.0);

                    // --- Recent history (wrapping monospace pills) ---
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(s.recent_heading)
                                .font(FontId::new(12.0, FontFamily::Proportional))
                                .strong()
                                .color(section_color),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if !self.settings.history.is_empty()
                                && ui
                                    .add(
                                        egui::Button::new(
                                            egui::RichText::new(s.clear_history)
                                                .font(FontId::new(11.5, FontFamily::Proportional))
                                                .color(section_color),
                                        )
                                        .frame(false),
                                    )
                                    .clicked()
                            {
                                self.settings.history.clear();
                                settings_changed = true;
                            }
                        });
                    });
                    ui.add_space(6.0);
                    if self.settings.history.is_empty() {
                        ui.label(
                            egui::RichText::new(s.no_recent)
                                .font(FontId::new(12.0, FontFamily::Proportional))
                                .color(section_color),
                        );
                    } else {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                            for item in &self.settings.history {
                                if pill_chip(ui, item, None, true, chip_max_w, dark_mode)
                                    .on_hover_text(item)
                                    .clicked()
                                {
                                    chosen_expr = Some((item.clone(), false));
                                }
                            }
                        });
                    }

                    ui.add_space(9.0);
                    ui.separator();
                    ui.add_space(6.0);

                    // --- Appearance (segmented pill controls) ---
                    ui.label(
                        egui::RichText::new(s.settings_heading)
                            .font(FontId::new(12.0, FontFamily::Proportional))
                            .strong()
                            .color(section_color),
                    );
                    ui.add_space(6.0);

                    ui.label(
                        egui::RichText::new(s.theme_label)
                            .font(FontId::new(12.0, FontFamily::Proportional))
                            .color(section_color),
                    );
                    ui.add_space(3.0);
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

                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new(s.language_label)
                            .font(FontId::new(12.0, FontFamily::Proportional))
                            .color(section_color),
                    );
                    ui.add_space(3.0);
                    if segmented_control(
                        ui,
                        &mut self.settings.language,
                        &[
                            (LanguagePreference::System, s.language_system),
                            (LanguagePreference::English, "EN"),
                            (LanguagePreference::German, "DE"),
                        ],
                        dark_mode,
                    ) {
                        settings_changed = true;
                    }
                });
        });

        if settings_changed {
            save_settings(&self.settings);
        }
        if let Some((expr, record)) = chosen_expr {
            self.set_expression(expr, record);
        }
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

            let initial_bounds = if self.pending_bounds_reset {
                Some(match &scene_opt {
                    Some(scene) => self.compute_initial_bounds(scene),
                    None => PlotBounds::from_min_max(
                        [self.settings.default_x_min, -1.0],
                        [self.settings.default_x_max, 1.0],
                    ),
                })
            } else {
                None
            };

            let mut observed_bounds = self.visible_bounds;
            let mut needs_refine_repaint = false;

            let plot_resp = plot.show(ui, |plot_ui| {
                if let Some(bounds) = initial_bounds {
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

            self.pending_bounds_reset = plot_resp.response.double_clicked();
            self.visible_bounds = observed_bounds;
            if needs_refine_repaint {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(130));
            }

            // Compact horizontal colormap bar for 2D scalar fields.
            if let Some(cached) = &self.cached_field {
                ui.add_space(4.0);
                render_color_scale_bar(ui, cached.render.z_min, cached.render.z_max);
            }
        });

        self.last_plot_rect = Some(frame_resp.response.rect);
    }

    fn render_info_window(&mut self, ctx: &egui::Context, s: &Strings) {
        if !self.show_info {
            return;
        }
        let mut open = self.show_info;
        egui::Window::new(s.info_title)
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(500.0)
            .default_height(380.0)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.info_tab, InfoTab::Syntax, s.tab_syntax);
                    ui.selectable_value(&mut self.info_tab, InfoTab::About, s.tab_about);
                    ui.selectable_value(&mut self.info_tab, InfoTab::Licenses, s.tab_licenses);
                });
                ui.separator();
                ui.add_space(6.0);

                match self.info_tab {
                    InfoTab::Syntax => {
                        egui::ScrollArea::vertical()
                            .max_height(280.0)
                            .show(ui, |ui| {
                                egui::Grid::new("syntax_grid")
                                    .num_columns(2)
                                    .spacing([16.0, 6.0])
                                    .striped(true)
                                    .show(ui, |ui| {
                                        for &(example, desc) in s.syntax_rows {
                                            ui.label(egui::RichText::new(example).monospace());
                                            ui.label(desc);
                                            ui.end_row();
                                        }
                                    });
                            });
                    }
                    InfoTab::About => {
                        ui.heading("Arithm");
                        ui.label(format!("{}: {APP_VERSION}", s.version_label));
                        ui.add_space(6.0);
                        ui.label(s.about_summary);
                        ui.add_space(8.0);
                        ui.weak(s.about_copyright);
                    }
                    InfoTab::Licenses => {
                        egui::ScrollArea::vertical()
                            .max_height(280.0)
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(THIRD_PARTY_NOTICES)
                                        .monospace()
                                        .size(11.5),
                                );
                            });
                    }
                }
            });
        self.show_info = open;
    }
}

impl eframe::App for ArithmApp {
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

        // Optional right sidebar: History, Examples (wrapping pills) and Appearance.
        // Capped so the plot on the left always remains clearly visible.
        if self.show_drawer {
            let total_w = ui.available_width();
            let max_sidebar = (total_w - 280.0).clamp(220.0, 360.0);
            let default_sidebar = (total_w * 0.34).clamp(230.0, max_sidebar);

            egui::Panel::right("arithm_sidebar")
                .resizable(true)
                .default_size(default_sidebar)
                .min_size(210.0)
                .max_size(max_sidebar)
                .show_separator_line(false)
                .frame(
                    egui::Frame::new()
                        .fill(panel_fill)
                        .inner_margin(egui::Margin {
                            left: 4,
                            right: 10,
                            top: 4,
                            bottom: 10,
                        }),
                )
                .show(ui, |ui| {
                    self.render_sidebar(ui, s, dark_mode);
                });
        }

        // Main plot area on the left (always visible, fills all remaining space).
        let right_margin = if self.show_drawer { 4 } else { 10 };
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(panel_fill)
                    .inner_margin(egui::Margin {
                        left: 10,
                        right: right_margin,
                        top: 4,
                        bottom: 10,
                    }),
            )
            .show(ui, |ui| {
                self.render_plot_card(ui, dark_mode);
            });

        self.render_info_window(&ctx, s);
    }

    fn on_exit(&mut self) {
        if let Some(hwnd) = self.cloaked_hwnd.take() {
            set_window_cloaked(hwnd, false);
        }
        if let Some(st) = &self.tracked_window {
            self.settings.window = Some(st.clone());
        }
        if self.outcome.is_ok() && !self.input.trim().is_empty() {
            self.settings.record_history(&self.input);
        }
        save_settings(&self.settings);
    }
}

fn render_color_scale_bar(ui: &mut egui::Ui, z_min: f64, z_max: f64) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(format_compact(z_min))
                .small()
                .monospace(),
        );
        let bar_w = (ui.available_width() - 60.0).clamp(60.0, 220.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(bar_w, 10.0), egui::Sense::hover());
        let painter = ui.painter();
        let steps = 24usize;
        let step_w = rect.width() / steps as f32;
        for i in 0..steps {
            let t = i as f64 / (steps - 1) as f64;
            let [r, g, b] = colormap_viridis(t);
            let seg = Rect::from_min_max(
                egui::pos2(rect.left() + i as f32 * step_w, rect.top()),
                egui::pos2(rect.left() + (i + 1) as f32 * step_w + 0.5, rect.bottom()),
            );
            painter.rect_filled(seg, CornerRadius::ZERO, Color32::from_rgb(r, g, b));
        }
        ui.label(
            egui::RichText::new(format_compact(z_max))
                .small()
                .monospace(),
        );
    });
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
