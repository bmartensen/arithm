use crate::math::{CompareOp, EvalEnv, Expr, Implicit2DItem};
use crate::plot::marching::extract_contour_polylines;

#[derive(Debug, Clone)]
pub struct Field2DRender {
    pub width: usize,
    pub height: usize,
    /// Top-to-bottom RGBA pixel buffer suitable for `egui::ColorImage::from_rgba_unmultiplied`.
    pub rgba: Vec<u8>,
    pub x_min: f64,
    pub x_max: f64,
    pub y_min: f64,
    pub y_max: f64,
    pub z_min: f64,
    pub z_max: f64,
    pub contours: Vec<Vec<[f64; 2]>>,
}

#[derive(Debug, Clone)]
pub struct Implicit2DRender {
    pub label: String,
    pub contours: Vec<Vec<[f64; 2]>>,
    /// Present for inequalities (`<`, `<=`, `>`, `>=`): semi-transparent shaded region.
    pub region_rgba: Option<(usize, usize, Vec<u8>)>,
    pub x_min: f64,
    pub x_max: f64,
    pub y_min: f64,
    pub y_max: f64,
}

/// Evaluate a 2D scalar field `z = f(x, y)` over the visible viewport, returning both a
/// color-mapped heatmap image and marching-squares contour polylines.
#[allow(clippy::too_many_arguments)]
pub fn evaluate_field_2d(
    env: &EvalEnv,
    expr: &Expr,
    x_min: f64,
    x_max: f64,
    y_min: f64,
    y_max: f64,
    nx: usize,
    ny: usize,
    dark_mode: bool,
) -> Field2DRender {
    let nx = nx.max(8);
    let ny = ny.max(8);
    let mut grid = vec![f64::NAN; nx * ny];
    let mut finite_vals = Vec::with_capacity(nx * ny);

    for j in 0..ny {
        let y = y_min + (j as f64) * (y_max - y_min) / (ny - 1) as f64;
        for i in 0..nx {
            let x = x_min + (i as f64) * (x_max - x_min) / (nx - 1) as f64;
            let z = env.eval_2d(expr, x, y);
            grid[j * nx + i] = z;
            if z.is_finite() {
                finite_vals.push(z);
            }
        }
    }

    let (z_min, z_max) = robust_z_range(&mut finite_vals);
    let span = (z_max - z_min).max(1e-12);
    let alpha: u8 = if dark_mode { 215 } else { 195 };

    // PlotImage expects row 0 at the top (y_max) and row ny-1 at the bottom (y_min).
    let mut rgba = vec![0u8; nx * ny * 4];
    for j in 0..ny {
        let src_row = (ny - 1 - j) * nx;
        let dst_row = j * nx;
        for i in 0..nx {
            let z = grid[src_row + i];
            let base = (dst_row + i) * 4;
            if z.is_finite() {
                let t = ((z - z_min) / span).clamp(0.0, 1.0);
                let [r, g, b] = colormap_viridis(t);
                rgba[base] = r;
                rgba[base + 1] = g;
                rgba[base + 2] = b;
                rgba[base + 3] = alpha;
            }
        }
    }

    let mut contours = Vec::new();
    if (z_max - z_min) > 1e-12 {
        let levels = 9usize;
        for k in 1..levels {
            let level = z_min + (k as f64) * (z_max - z_min) / (levels as f64);
            contours.extend(extract_contour_polylines(
                &grid, nx, ny, x_min, x_max, y_min, y_max, level,
            ));
        }
    }

    Field2DRender {
        width: nx,
        height: ny,
        rgba,
        x_min,
        x_max,
        y_min,
        y_max,
        z_min,
        z_max,
        contours,
    }
}

/// Evaluate an implicit 2D equation or inequality over the visible viewport.
#[allow(clippy::too_many_arguments)]
pub fn evaluate_implicit_2d(
    env: &EvalEnv,
    item: &Implicit2DItem,
    x_min: f64,
    x_max: f64,
    y_min: f64,
    y_max: f64,
    nx: usize,
    ny: usize,
    fill_rgb: [u8; 3],
) -> Implicit2DRender {
    let nx = nx.max(8);
    let ny = ny.max(8);
    let mut grid = vec![f64::NAN; nx * ny];

    for j in 0..ny {
        let y = y_min + (j as f64) * (y_max - y_min) / (ny - 1) as f64;
        for i in 0..nx {
            let x = x_min + (i as f64) * (x_max - x_min) / (nx - 1) as f64;
            grid[j * nx + i] = env.eval_2d(&item.diff_expr, x, y);
        }
    }

    let contours = extract_contour_polylines(&grid, nx, ny, x_min, x_max, y_min, y_max, 0.0);

    let region_rgba = if item.op == CompareOp::Eq {
        None
    } else {
        let mut rgba = vec![0u8; nx * ny * 4];
        for j in 0..ny {
            let src_row = (ny - 1 - j) * nx;
            let dst_row = j * nx;
            for i in 0..nx {
                let d = grid[src_row + i];
                if !d.is_finite() {
                    continue;
                }
                let inside = match item.op {
                    CompareOp::Lt => d < 0.0,
                    CompareOp::Le => d <= 0.0,
                    CompareOp::Gt => d > 0.0,
                    CompareOp::Ge => d >= 0.0,
                    CompareOp::Eq => false,
                };
                if inside {
                    let base = (dst_row + i) * 4;
                    rgba[base] = fill_rgb[0];
                    rgba[base + 1] = fill_rgb[1];
                    rgba[base + 2] = fill_rgb[2];
                    rgba[base + 3] = 68;
                }
            }
        }
        Some((nx, ny, rgba))
    };

    Implicit2DRender {
        label: item.label.clone(),
        contours,
        region_rgba,
        x_min,
        x_max,
        y_min,
        y_max,
    }
}

fn robust_z_range(vals: &mut [f64]) -> (f64, f64) {
    if vals.is_empty() {
        return (0.0, 1.0);
    }
    vals.sort_by(|a, b| a.total_cmp(b));
    let n = vals.len();
    let full_lo = vals[0];
    let full_hi = vals[n - 1];
    let p_lo = vals[(n * 2) / 100];
    let p_hi = vals[((n * 98) / 100).min(n - 1)];
    let central = (p_hi - p_lo).abs().max(1e-9);
    if (full_hi - full_lo) > central * 12.0 {
        (p_lo, p_hi)
    } else {
        (full_lo, full_hi)
    }
}

/// Perceptually balanced Viridis-inspired colormap stops for 2D scalar fields.
pub fn colormap_viridis(t: f64) -> [u8; 3] {
    const STOPS: [[f64; 3]; 5] = [
        [68.0, 1.0, 84.0],
        [59.0, 82.0, 139.0],
        [33.0, 145.0, 140.0],
        [94.0, 201.0, 98.0],
        [253.0, 231.0, 37.0],
    ];
    let t = t.clamp(0.0, 1.0) * (STOPS.len() - 1) as f64;
    let idx = (t.floor() as usize).min(STOPS.len() - 2);
    let frac = t - idx as f64;
    let a = STOPS[idx];
    let b = STOPS[idx + 1];
    [
        (a[0] + (b[0] - a[0]) * frac).round() as u8,
        (a[1] + (b[1] - a[1]) * frac).round() as u8,
        (a[2] + (b[2] - a[2]) * frac).round() as u8,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::{EvalOutcome, evaluate_input};

    #[test]
    fn field_2d_produces_heatmap_and_contours() {
        let EvalOutcome::Plot(scene) = evaluate_input("sin(x)*cos(y)").unwrap() else {
            panic!("expected plot");
        };
        let field = scene.field.unwrap();
        let render =
            evaluate_field_2d(&scene.env, &field.expr, -4.0, 4.0, -4.0, 4.0, 40, 40, false);
        assert_eq!(render.rgba.len(), 40 * 40 * 4);
        assert!(render.z_min <= -0.9 && render.z_max >= 0.9);
        assert!(!render.contours.is_empty());
    }

    #[test]
    fn implicit_inequality_shades_interior_and_extracts_boundary() {
        let EvalOutcome::Plot(scene) = evaluate_input("x^2 + y^2 <= 1").unwrap() else {
            panic!("expected plot");
        };
        let render = evaluate_implicit_2d(
            &scene.env,
            &scene.implicits[0],
            -2.0,
            2.0,
            -2.0,
            2.0,
            41,
            41,
            [0, 140, 220],
        );
        assert!(!render.contours.is_empty());
        let (w, h, rgba) = render.region_rgba.expect("expected shaded region");
        assert_eq!(w, 41);
        assert_eq!(h, 41);
        // Center pixel (0, 0) must be shaded.
        let center_alpha = rgba[(20 * 41 + 20) * 4 + 3];
        assert!(center_alpha > 0);
        // Corner pixel (-2, 2) must be transparent.
        assert_eq!(rgba[3], 0);
    }
}
