use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Pos2, Rect,
    Response, Sense, Stroke, StrokeKind, TextStyle, Ui, Vec2, Visuals, pos2, vec2,
};

use crate::i18n::ExampleKind;
use crate::storage::ThemePreference;

/// Embedded application icon shared between the Win32 window titlebar and the About dialog.
pub const APP_ICON_ICO: &[u8] = include_bytes!("../media/Arithm.ico");

/// Harmonious color palette inspired by Arithm 1.x (blue & green first, then calm accents).
pub const CURVE_PALETTE_LIGHT: [Color32; 6] = [
    Color32::from_rgb(0, 134, 214),  // Arithm blue
    Color32::from_rgb(108, 174, 42), // Arithm green
    Color32::from_rgb(218, 92, 44),  // Warm vermilion
    Color32::from_rgb(126, 82, 194), // Indigo violet
    Color32::from_rgb(0, 152, 140),  // Deep teal
    Color32::from_rgb(198, 136, 0),  // Ochre
];

pub const CURVE_PALETTE_DARK: [Color32; 6] = [
    Color32::from_rgb(64, 184, 255),  // Luminous sky blue
    Color32::from_rgb(152, 214, 84),  // Fresh lime green
    Color32::from_rgb(245, 134, 86),  // Soft coral
    Color32::from_rgb(176, 138, 238), // Soft lavender
    Color32::from_rgb(64, 206, 192),  // Bright teal
    Color32::from_rgb(242, 194, 72),  // Warm gold
];

pub fn curve_color(index: usize, dark_mode: bool) -> Color32 {
    let palette = if dark_mode {
        &CURVE_PALETTE_DARK
    } else {
        &CURVE_PALETTE_LIGHT
    };
    palette[index % palette.len()]
}

pub fn example_dot_color(kind: ExampleKind, dark_mode: bool) -> Color32 {
    match kind {
        ExampleKind::Scalar => {
            if dark_mode {
                Color32::from_rgb(160, 170, 186)
            } else {
                Color32::from_rgb(112, 122, 138)
            }
        }
        ExampleKind::Curve1D => curve_color(0, dark_mode),
        ExampleKind::ParametricPolar => curve_color(1, dark_mode),
        ExampleKind::Field2D => curve_color(3, dark_mode),
        ExampleKind::Implicit => curve_color(2, dark_mode),
    }
}

/// Load native Windows fonts (Segoe UI + Consolas + Segoe UI Symbol) as primary fonts so
/// typography stays uniform across inputs, pills, plot axes, and dialogs.
pub fn install_windows_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let windir = std::env::var_os("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let font_dir = windir.join("Fonts");

    let mut load_first = |key: &str, candidates: &[&str]| -> bool {
        for name in candidates {
            let path = font_dir.join(name);
            if let Ok(bytes) = std::fs::read(&path) {
                fonts
                    .font_data
                    .insert(key.to_owned(), Arc::new(FontData::from_owned(bytes)));
                return true;
            }
        }
        false
    };

    let has_ui = load_first("win_ui", &["segoeui.ttf", "SegUIVar.ttf"]);
    let has_mono = load_first("win_mono", &["CascadiaMono.ttf", "consola.ttf"]);
    let has_sym = load_first("win_sym", &["seguisym.ttf"]);

    if let Some(prop) = fonts.families.get_mut(&FontFamily::Proportional) {
        if has_sym {
            prop.insert(0, "win_sym".to_owned());
        }
        if has_ui {
            prop.insert(0, "win_ui".to_owned());
        }
    }
    if let Some(mono) = fonts.families.get_mut(&FontFamily::Monospace) {
        if has_sym {
            mono.insert(0, "win_sym".to_owned());
        }
        if has_mono {
            mono.insert(0, "win_mono".to_owned());
        }
    }

    ctx.set_fonts(fonts);
}

pub fn resolve_dark_mode(ctx: &egui::Context, pref: ThemePreference) -> bool {
    match pref {
        ThemePreference::Light => false,
        ThemePreference::Dark => true,
        ThemePreference::System => ctx
            .system_theme()
            .map(|t| t == egui::Theme::Dark)
            .unwrap_or(false),
    }
}

pub fn apply_theme(ctx: &egui::Context, dark_mode: bool) {
    ctx.set_theme(if dark_mode {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    });

    let mut visuals = if dark_mode {
        let mut v = Visuals::dark();
        v.override_text_color = Some(Color32::from_rgb(232, 236, 244));
        v.panel_fill = Color32::from_rgb(24, 26, 31);
        v.window_fill = Color32::from_rgb(33, 36, 43);
        v.extreme_bg_color = Color32::from_rgb(34, 37, 44);
        v.faint_bg_color = Color32::from_rgb(40, 44, 52);
        v.selection.bg_fill = Color32::from_rgb(32, 108, 178);
        v.selection.stroke = Stroke::new(1.0, Color32::from_rgb(130, 198, 255));
        v.widgets.noninteractive.bg_fill = Color32::from_rgb(34, 37, 44);
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, Color32::from_rgb(54, 58, 68));
        v.widgets.inactive.bg_fill = Color32::from_rgb(44, 48, 57);
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, Color32::from_rgb(62, 68, 80));
        v.widgets.hovered.bg_fill = Color32::from_rgb(54, 60, 72);
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(88, 96, 114));
        v.widgets.active.bg_fill = Color32::from_rgb(64, 72, 86);
        v.hyperlink_color = Color32::from_rgb(96, 190, 255);
        v.window_stroke = Stroke::new(1.0, Color32::from_rgb(58, 64, 76));
        v.popup_shadow = egui::epaint::Shadow {
            offset: [0, 4],
            blur: 14,
            spread: 0,
            color: Color32::from_black_alpha(90),
        };
        v
    } else {
        let mut v = Visuals::light();
        v.override_text_color = Some(Color32::from_rgb(28, 34, 44));
        v.panel_fill = Color32::from_rgb(243, 245, 249);
        v.window_fill = Color32::from_rgb(255, 255, 255);
        v.extreme_bg_color = Color32::from_rgb(255, 255, 255);
        v.faint_bg_color = Color32::from_rgb(246, 248, 252);
        v.selection.bg_fill = Color32::from_rgb(214, 234, 252);
        v.selection.stroke = Stroke::new(1.0, Color32::from_rgb(0, 114, 198));
        v.widgets.noninteractive.bg_fill = Color32::from_rgb(255, 255, 255);
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, Color32::from_rgb(226, 230, 238));
        v.widgets.inactive.bg_fill = Color32::from_rgb(244, 246, 250);
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, Color32::from_rgb(218, 223, 233));
        v.widgets.hovered.bg_fill = Color32::from_rgb(234, 239, 247);
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(188, 198, 214));
        v.widgets.active.bg_fill = Color32::from_rgb(222, 230, 242);
        v.hyperlink_color = Color32::from_rgb(0, 114, 198);
        v.window_stroke = Stroke::new(1.0, Color32::from_rgb(218, 224, 234));
        v.popup_shadow = egui::epaint::Shadow {
            offset: [0, 4],
            blur: 14,
            spread: 0,
            color: Color32::from_black_alpha(28),
        };
        v
    };

    let radius = CornerRadius::same(8);
    visuals.window_corner_radius = CornerRadius::same(10);
    visuals.widgets.noninteractive.corner_radius = radius;
    visuals.widgets.inactive.corner_radius = radius;
    visuals.widgets.hovered.corner_radius = radius;
    visuals.widgets.active.corner_radius = radius;

    let mut style = (*ctx.global_style()).clone();
    style.visuals = visuals;
    style.spacing.item_spacing = vec2(8.0, 6.0);
    style.spacing.button_padding = vec2(10.0, 5.0);
    style.spacing.window_margin = egui::Margin::symmetric(10, 7);
    style.text_styles.insert(
        TextStyle::Heading,
        FontId::new(17.0, FontFamily::Proportional),
    );
    style
        .text_styles
        .insert(TextStyle::Body, FontId::new(13.5, FontFamily::Proportional));
    style.text_styles.insert(
        TextStyle::Button,
        FontId::new(13.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Small,
        FontId::new(11.5, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Monospace,
        FontId::new(12.5, FontFamily::Monospace),
    );

    ctx.set_global_style(style);
}

pub fn card_frame(dark_mode: bool) -> egui::Frame {
    let fill = if dark_mode {
        Color32::from_rgb(34, 37, 44)
    } else {
        Color32::WHITE
    };
    let stroke = if dark_mode {
        Stroke::new(1.0, Color32::from_rgb(54, 58, 68))
    } else {
        Stroke::new(1.0, Color32::from_rgb(226, 230, 238))
    };
    egui::Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(12, 8))
}

pub fn modal_frame(dark_mode: bool) -> egui::Frame {
    let (fill, stroke, shadow_alpha) = if dark_mode {
        (
            Color32::from_rgb(31, 34, 41),
            Stroke::new(1.0, Color32::from_rgb(60, 66, 78)),
            135,
        )
    } else {
        (
            Color32::WHITE,
            Stroke::new(1.0, Color32::from_rgb(216, 222, 232)),
            42,
        )
    };
    egui::Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(14))
        .shadow(egui::epaint::Shadow {
            offset: [0, 12],
            blur: 32,
            spread: 0,
            color: Color32::from_black_alpha(shadow_alpha),
        })
        .inner_margin(egui::Margin {
            left: 20,
            right: 20,
            top: 16,
            bottom: 18,
        })
}

pub fn inset_card_frame(dark_mode: bool) -> egui::Frame {
    let (fill, stroke) = if dark_mode {
        (
            Color32::from_rgb(38, 42, 50),
            Stroke::new(1.0, Color32::from_rgb(56, 61, 72)),
        )
    } else {
        (
            Color32::from_rgb(248, 250, 253),
            Stroke::new(1.0, Color32::from_rgb(228, 233, 241)),
        )
    };
    egui::Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(14, 10))
}

pub fn muted_text_color(dark_mode: bool) -> Color32 {
    if dark_mode {
        Color32::from_rgb(154, 162, 178)
    } else {
        Color32::from_rgb(104, 114, 130)
    }
}

pub fn primary_text_color(dark_mode: bool) -> Color32 {
    if dark_mode {
        Color32::from_rgb(236, 240, 248)
    } else {
        Color32::from_rgb(24, 30, 40)
    }
}

pub fn subtle_divider(ui: &mut Ui, dark_mode: bool) {
    let color = if dark_mode {
        Color32::from_rgb(50, 55, 65)
    } else {
        Color32::from_rgb(232, 236, 243)
    };
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().line_segment(
            [
                pos2(rect.left(), rect.center().y),
                pos2(rect.right(), rect.center().y),
            ],
            Stroke::new(1.0, color),
        );
    }
}

/// Compact muted pill badge for versions, shortcuts, and license tags.
pub fn badge_pill(ui: &mut Ui, label: &str, monospace: bool, dark_mode: bool) -> Response {
    let font = if monospace {
        FontId::new(11.2, FontFamily::Monospace)
    } else {
        FontId::new(11.2, FontFamily::Proportional)
    };
    let (fill, stroke, fg) = if dark_mode {
        (
            Color32::from_rgb(44, 49, 59),
            Stroke::new(1.0, Color32::from_rgb(62, 68, 82)),
            Color32::from_rgb(196, 204, 218),
        )
    } else {
        (
            Color32::from_rgb(240, 243, 249),
            Stroke::new(1.0, Color32::from_rgb(220, 226, 236)),
            Color32::from_rgb(76, 86, 102),
        )
    };

    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, fg);
    let desired = vec2(galley.size().x + 14.0, (galley.size().y + 6.0).max(20.0));
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().rect(
            rect,
            CornerRadius::same(10),
            fill,
            stroke,
            StrokeKind::Inside,
        );
        let pos = pos2(rect.left() + 7.0, rect.center().y - galley.size().y * 0.5);
        ui.painter().galley(pos, galley, fg);
    }
    resp
}

/// Clickable collapsible header row with a smooth vector chevron.
pub fn disclosure_row(ui: &mut Ui, title: &str, open: bool, dark_mode: bool) -> Response {
    let desired = vec2(ui.available_width(), 32.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    if ui.is_rect_visible(rect) {
        let (fill, stroke) = if resp.hovered() {
            if dark_mode {
                (
                    Color32::from_rgb(46, 51, 61),
                    Stroke::new(1.0, Color32::from_rgb(72, 80, 96)),
                )
            } else {
                (
                    Color32::from_rgb(239, 244, 251),
                    Stroke::new(1.0, Color32::from_rgb(200, 212, 230)),
                )
            }
        } else if dark_mode {
            (
                Color32::from_rgb(38, 42, 50),
                Stroke::new(1.0, Color32::from_rgb(56, 61, 72)),
            )
        } else {
            (
                Color32::from_rgb(248, 250, 253),
                Stroke::new(1.0, Color32::from_rgb(228, 233, 241)),
            )
        };
        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(8),
            fill,
            stroke,
            StrokeKind::Inside,
        );

        let fg = primary_text_color(dark_mode);
        let chev_color = muted_text_color(dark_mode);
        let cx = rect.left() + 14.0;
        let cy = rect.center().y;
        let chev_stroke = Stroke::new(1.5, chev_color);
        if open {
            painter.line_segment([pos2(cx - 3.5, cy - 1.5), pos2(cx, cy + 2.0)], chev_stroke);
            painter.line_segment([pos2(cx, cy + 2.0), pos2(cx + 3.5, cy - 1.5)], chev_stroke);
        } else {
            painter.line_segment([pos2(cx - 1.5, cy - 3.5), pos2(cx + 2.0, cy)], chev_stroke);
            painter.line_segment([pos2(cx + 2.0, cy), pos2(cx - 1.5, cy + 3.5)], chev_stroke);
        }

        let font = FontId::new(12.8, FontFamily::Proportional);
        let max_w = (rect.width() - 36.0).max(40.0);
        let mut job = egui::text::LayoutJob::single_section(
            title.to_owned(),
            egui::TextFormat {
                font_id: font,
                color: fg,
                ..Default::default()
            },
        );
        job.wrap = egui::text::TextWrapping {
            max_width: max_w,
            max_rows: 1,
            break_anywhere: true,
            overflow_character: Some('…'),
        };
        let galley = painter.layout_job(job);
        painter.galley(
            pos2(rect.left() + 26.0, rect.center().y - galley.size().y * 0.5),
            galley,
            fg,
        );
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[derive(Debug, Clone, Copy)]
pub enum VectorIcon {
    Settings,
    Copy,
    ResetView,
    Close,
}

/// Crisp monochrome Fluent-style icon button drawn with vector strokes (never system emoji).
pub fn icon_button(
    ui: &mut Ui,
    icon: VectorIcon,
    active: bool,
    dark_mode: bool,
    tooltip: &str,
) -> Response {
    let size = Vec2::splat(28.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());

    if ui.is_rect_visible(rect) {
        let (bg, border, fg) = if active {
            if dark_mode {
                (
                    Color32::from_rgb(36, 92, 148),
                    Color32::from_rgb(68, 138, 206),
                    Color32::from_rgb(236, 245, 255),
                )
            } else {
                (
                    Color32::from_rgb(218, 236, 252),
                    Color32::from_rgb(138, 192, 238),
                    Color32::from_rgb(0, 96, 174),
                )
            }
        } else if response.is_pointer_button_down_on() {
            if dark_mode {
                (
                    Color32::from_rgb(58, 64, 78),
                    Color32::from_rgb(78, 86, 102),
                    Color32::from_rgb(235, 238, 245),
                )
            } else {
                (
                    Color32::from_rgb(226, 232, 242),
                    Color32::from_rgb(196, 204, 218),
                    Color32::from_rgb(28, 34, 44),
                )
            }
        } else if response.hovered() {
            if dark_mode {
                (
                    Color32::from_rgb(48, 53, 64),
                    Color32::from_rgb(68, 74, 88),
                    Color32::from_rgb(232, 236, 244),
                )
            } else {
                (
                    Color32::from_rgb(238, 242, 248),
                    Color32::from_rgb(212, 218, 230),
                    Color32::from_rgb(34, 40, 52),
                )
            }
        } else if dark_mode {
            (
                Color32::TRANSPARENT,
                Color32::TRANSPARENT,
                Color32::from_rgb(178, 186, 200),
            )
        } else {
            (
                Color32::TRANSPARENT,
                Color32::TRANSPARENT,
                Color32::from_rgb(86, 94, 108),
            )
        };

        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(7),
            bg,
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        );

        let c = rect.center();
        let stroke = Stroke::new(1.5, fg);
        match icon {
            VectorIcon::Settings => {
                let teeth = 6usize;
                let r_valley = 4.6_f32;
                let r_tip = 6.7_f32;
                let tooth_base_half = 0.23_f32;
                let tooth_tip_half = 0.14_f32;
                let step = std::f32::consts::TAU / teeth as f32;
                let mut pts = Vec::with_capacity(teeth * 5);
                for i in 0..teeth {
                    let a = -std::f32::consts::FRAC_PI_2 + i as f32 * step;
                    for (ang, r) in [
                        (a - tooth_base_half, r_valley),
                        (a - tooth_tip_half, r_tip),
                        (a + tooth_tip_half, r_tip),
                        (a + tooth_base_half, r_valley),
                        (a + step * 0.5, r_valley),
                    ] {
                        pts.push(pos2(c.x + r * ang.cos(), c.y + r * ang.sin()));
                    }
                }
                let gear_stroke = Stroke::new(1.4, fg);
                painter.add(egui::Shape::closed_line(pts, gear_stroke));
                painter.circle_stroke(c, 2.1, gear_stroke);
            }
            VectorIcon::Copy => {
                let back = Rect::from_min_size(pos2(c.x - 6.0, c.y - 6.5), vec2(8.5, 10.0));
                let front = Rect::from_min_size(pos2(c.x - 2.5, c.y - 3.5), vec2(8.5, 10.0));
                painter.line_segment(
                    [pos2(back.left(), back.bottom() - 2.0), back.left_top()],
                    stroke,
                );
                painter.line_segment(
                    [back.left_top(), pos2(back.right() - 2.0, back.top())],
                    stroke,
                );
                painter.rect_stroke(front, CornerRadius::same(1), stroke, StrokeKind::Middle);
            }
            VectorIcon::ResetView => {
                let r = 5.8_f32;
                let steps = 18usize;
                let start_angle = -std::f32::consts::FRAC_PI_4;
                let sweep = std::f32::consts::TAU * 0.78;
                let mut pts: Vec<Pos2> = Vec::with_capacity(steps + 1);
                for i in 0..=steps {
                    let a = start_angle + sweep * (i as f32 / steps as f32);
                    pts.push(pos2(c.x + r * a.cos(), c.y + r * a.sin()));
                }
                painter.add(egui::Shape::line(pts, stroke));
                // Arrowhead at the start of the arc
                let tip = pos2(c.x + r * start_angle.cos(), c.y + r * start_angle.sin());
                painter.line_segment([tip, pos2(tip.x - 3.8, tip.y - 0.3)], stroke);
                painter.line_segment([tip, pos2(tip.x + 0.3, tip.y - 3.8)], stroke);
            }
            VectorIcon::Close => {
                let d = 4.6;
                painter.line_segment([pos2(c.x - d, c.y - d), pos2(c.x + d, c.y + d)], stroke);
                painter.line_segment([pos2(c.x + d, c.y - d), pos2(c.x - d, c.y + d)], stroke);
            }
        }
    }

    response.on_hover_text(tooltip)
}

/// Modern Material/Fluent-style rounded pill chip with optional colored mode dot.
/// Uses `max_chip_width` (the full container width, not the remaining horizontal sliver)
/// so `horizontal_wrapped` cleanly moves chips that don't fit onto the next row.
pub fn pill_chip(
    ui: &mut Ui,
    label: &str,
    dot_color: Option<Color32>,
    monospace: bool,
    max_chip_width: f32,
    dark_mode: bool,
) -> Response {
    let font = if monospace {
        FontId::new(12.2, FontFamily::Monospace)
    } else {
        FontId::new(12.5, FontFamily::Proportional)
    };
    let text_color = if dark_mode {
        Color32::from_rgb(228, 232, 240)
    } else {
        Color32::from_rgb(32, 38, 48)
    };

    let dot_space = if dot_color.is_some() { 13.0 } else { 0.0 };
    let pad_x = 10.0;
    let pad_y = 4.0;
    let max_text_w = (max_chip_width - dot_space - pad_x * 2.0).max(48.0);

    let mut job = egui::text::LayoutJob::single_section(
        label.to_owned(),
        egui::TextFormat {
            font_id: font,
            color: text_color,
            ..Default::default()
        },
    );
    job.wrap = egui::text::TextWrapping {
        max_width: max_text_w,
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    let galley = ui.painter().layout_job(job);

    let desired = vec2(
        (galley.size().x + dot_space + pad_x * 2.0).min(max_chip_width.max(64.0)),
        (galley.size().y + pad_y * 2.0).max(24.0),
    );

    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());
    if ui.is_rect_visible(rect) {
        let (fill, stroke) = if response.is_pointer_button_down_on() {
            if dark_mode {
                (
                    Color32::from_rgb(58, 64, 78),
                    Stroke::new(1.0, Color32::from_rgb(92, 102, 122)),
                )
            } else {
                (
                    Color32::from_rgb(222, 232, 246),
                    Stroke::new(1.0, Color32::from_rgb(168, 190, 220)),
                )
            }
        } else if response.hovered() {
            if dark_mode {
                (
                    Color32::from_rgb(50, 56, 68),
                    Stroke::new(1.0, Color32::from_rgb(80, 90, 108)),
                )
            } else {
                (
                    Color32::from_rgb(235, 242, 251),
                    Stroke::new(1.0, Color32::from_rgb(186, 204, 228)),
                )
            }
        } else if dark_mode {
            (
                Color32::from_rgb(42, 46, 55),
                Stroke::new(1.0, Color32::from_rgb(60, 66, 78)),
            )
        } else {
            (
                Color32::from_rgb(245, 247, 251),
                Stroke::new(1.0, Color32::from_rgb(220, 226, 236)),
            )
        };

        let painter = ui.painter();
        painter.rect(
            rect,
            CornerRadius::same(14),
            fill,
            stroke,
            StrokeKind::Inside,
        );

        let mut x = rect.left() + pad_x;
        if let Some(dot) = dot_color {
            painter.circle_filled(pos2(x + 3.0, rect.center().y), 3.3, dot);
            x += dot_space;
        }
        let text_pos = pos2(x, rect.center().y - galley.size().y * 0.5);
        painter.galley(text_pos, galley, text_color);
    }

    response
}

/// Compact segmented pill switcher (e.g. System | Light | Dark).
pub fn segmented_control<T: Copy + PartialEq>(
    ui: &mut Ui,
    current: &mut T,
    options: &[(T, &str)],
    dark_mode: bool,
) -> bool {
    let mut changed = false;
    let track_fill = if dark_mode {
        Color32::from_rgb(26, 29, 35)
    } else {
        Color32::from_rgb(238, 241, 247)
    };
    let active_fill = if dark_mode {
        Color32::from_rgb(52, 58, 70)
    } else {
        Color32::WHITE
    };
    let active_stroke = if dark_mode {
        Stroke::new(1.0, Color32::from_rgb(76, 84, 100))
    } else {
        Stroke::new(1.0, Color32::from_rgb(212, 218, 230))
    };

    egui::Frame::new()
        .fill(track_fill)
        .corner_radius(CornerRadius::same(9))
        .inner_margin(egui::Margin::same(3))
        .show(ui, |ui| {
            let count = options.len().max(1) as f32;
            let total_w = ui.available_width();
            let seg_w = ((total_w - 4.0 * (count - 1.0)) / count).max(46.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for &(val, label) in options {
                    let selected = *current == val;
                    let (rect, resp) = ui.allocate_exact_size(vec2(seg_w, 24.0), Sense::click());
                    if ui.is_rect_visible(rect) {
                        let painter = ui.painter();
                        if selected {
                            painter.rect(
                                rect,
                                CornerRadius::same(6),
                                active_fill,
                                active_stroke,
                                StrokeKind::Inside,
                            );
                        } else if resp.hovered() {
                            let hov = if dark_mode {
                                Color32::from_rgba_unmultiplied(255, 255, 255, 14)
                            } else {
                                Color32::from_rgba_unmultiplied(0, 0, 0, 10)
                            };
                            painter.rect_filled(rect, CornerRadius::same(6), hov);
                        }
                        let fg = if selected {
                            if dark_mode {
                                Color32::from_rgb(242, 245, 250)
                            } else {
                                Color32::from_rgb(24, 30, 40)
                            }
                        } else if dark_mode {
                            Color32::from_rgb(164, 172, 186)
                        } else {
                            Color32::from_rgb(96, 104, 118)
                        };
                        painter.text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            label,
                            FontId::new(12.2, FontFamily::Proportional),
                            fg,
                        );
                    }
                    if resp.clicked() && !selected {
                        *current = val;
                        changed = true;
                    }
                }
            });
        });

    changed
}
