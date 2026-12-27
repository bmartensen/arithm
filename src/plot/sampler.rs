use crate::math::{EvalEnv, Expr, Parametric2DItem, Polar2DItem};

pub const DEFAULT_X_MIN: f64 = -6.0;
pub const DEFAULT_X_MAX: f64 = 6.0;
pub const DEFAULT_T_MIN: f64 = 0.0;
pub const DEFAULT_T_MAX: f64 = std::f64::consts::TAU;

/// Sample an explicit 1D curve `y = f(x)` over `[x_min, x_max]`, splitting segments
/// across non-finite values and sharp vertical asymptotes (such as `tan(x)` or `1/x`).
pub fn sample_explicit_1d(
    env: &EvalEnv,
    expr: &Expr,
    x_min: f64,
    x_max: f64,
    visible_y_span: Option<f64>,
    samples: usize,
) -> Vec<Vec<[f64; 2]>> {
    let samples = samples.max(16);
    if !x_min.is_finite() || !x_max.is_finite() || x_max <= x_min {
        return Vec::new();
    }

    let mut raw = Vec::with_capacity(samples);
    let denom = (samples - 1) as f64;
    for i in 0..samples {
        let x = x_min + (i as f64) * (x_max - x_min) / denom;
        let y = env.eval_1d(expr, "x", x);
        raw.push([x, y]);
    }

    let y_scale = visible_y_span
        .filter(|s| s.is_finite() && *s > 0.0)
        .unwrap_or_else(|| robust_span(&raw));
    let jump_limit = (y_scale * 2.5).max(10.0);

    let mut segments: Vec<Vec<[f64; 2]>> = Vec::new();
    let mut current: Vec<[f64; 2]> = Vec::new();

    for pt in raw {
        let y = pt[1];
        if !y.is_finite() {
            if !current.is_empty() {
                segments.push(std::mem::take(&mut current));
            }
            continue;
        }

        if let Some(&prev) = current.last() {
            let dy = (y - prev[1]).abs();
            // Break across opposite-sign huge jumps (classic vertical asymptote) or extreme spikes.
            let sign_flip = (prev[1] > 0.0 && y < 0.0) || (prev[1] < 0.0 && y > 0.0);
            if (sign_flip && dy > jump_limit) || dy > jump_limit * 6.0 {
                segments.push(std::mem::take(&mut current));
            }
        }
        current.push(pt);
    }

    if !current.is_empty() {
        segments.push(current);
    }

    segments
}

/// Sample a parametric curve `(x(t), y(t))` over `[t_min, t_max]`.
pub fn sample_parametric(
    env: &EvalEnv,
    item: &Parametric2DItem,
    t_min: f64,
    t_max: f64,
    samples: usize,
) -> Vec<Vec<[f64; 2]>> {
    let samples = samples.max(32);
    if !t_min.is_finite() || !t_max.is_finite() || t_max <= t_min {
        return Vec::new();
    }

    let mut segments = Vec::new();
    let mut current = Vec::new();
    let denom = (samples - 1) as f64;

    for i in 0..samples {
        let t = t_min + (i as f64) * (t_max - t_min) / denom;
        let x = env.eval_1d(&item.x_expr, &item.param, t);
        let y = env.eval_1d(&item.y_expr, &item.param, t);
        if x.is_finite() && y.is_finite() {
            current.push([x, y]);
        } else if !current.is_empty() {
            segments.push(std::mem::take(&mut current));
        }
    }

    if !current.is_empty() {
        segments.push(current);
    }
    segments
}

/// Sample a polar curve `r(theta)` over `[t_min, t_max]` and convert to Cartesian `(x, y)`.
pub fn sample_polar(
    env: &EvalEnv,
    item: &Polar2DItem,
    t_min: f64,
    t_max: f64,
    samples: usize,
) -> Vec<Vec<[f64; 2]>> {
    let samples = samples.max(32);
    if !t_min.is_finite() || !t_max.is_finite() || t_max <= t_min {
        return Vec::new();
    }

    let mut segments = Vec::new();
    let mut current = Vec::new();
    let denom = (samples - 1) as f64;

    for i in 0..samples {
        let theta = t_min + (i as f64) * (t_max - t_min) / denom;
        let r = env.eval_1d(&item.r_expr, &item.param, theta);
        let x = r * theta.cos();
        let y = r * theta.sin();
        if x.is_finite() && y.is_finite() {
            current.push([x, y]);
        } else if !current.is_empty() {
            segments.push(std::mem::take(&mut current));
        }
    }

    if !current.is_empty() {
        segments.push(current);
    }
    segments
}

/// Compute robust default `(y_min, y_max)` bounds for a set of 1D curve segments.
pub fn estimate_y_bounds(all_segments: &[Vec<Vec<[f64; 2]>>]) -> (f64, f64) {
    let mut ys: Vec<f64> = all_segments
        .iter()
        .flat_map(|s| s.iter())
        .flat_map(|seg| seg.iter())
        .map(|p| p[1])
        .filter(|y| y.is_finite())
        .collect();

    if ys.is_empty() {
        return (-1.0, 1.0);
    }

    ys.sort_by(|a, b| a.total_cmp(b));
    let n = ys.len();
    let full_min = ys[0];
    let full_max = ys[n - 1];

    // If extreme spikes (like `tan(x)` or `1/x`) dwarf the central 96% of points, clamp to
    // the central range so the curve remains legible on initial framing.
    let p_low = ys[(n * 2) / 100];
    let p_high = ys[((n * 98) / 100).min(n - 1)];
    let central_span = (p_high - p_low).abs().max(1e-6);

    let (mut lo, mut hi) = if (full_max - full_min) > central_span * 10.0 {
        (p_low, p_high)
    } else {
        (full_min, full_max)
    };

    if (hi - lo).abs() < 1e-6 {
        lo -= 1.0;
        hi += 1.0;
    } else {
        let pad = (hi - lo) * 0.1;
        lo -= pad;
        hi += pad;
    }

    (lo, hi)
}

fn robust_span(points: &[[f64; 2]]) -> f64 {
    let mut ys: Vec<f64> = points
        .iter()
        .map(|p| p[1])
        .filter(|y| y.is_finite())
        .collect();
    if ys.len() < 4 {
        return 2.0;
    }
    ys.sort_by(|a, b| a.total_cmp(b));
    let lo = ys[ys.len() / 20];
    let hi = ys[(ys.len() * 19) / 20];
    (hi - lo).abs().max(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::{EvalOutcome, evaluate_input};

    #[test]
    fn tan_splits_across_asymptotes() {
        let EvalOutcome::Plot(scene) = evaluate_input("tan(x)").unwrap() else {
            panic!("expected plot");
        };
        let segs = sample_explicit_1d(&scene.env, &scene.curves_1d[0].expr, -6.0, 6.0, None, 1024);
        // On [-6, 6], tan(x) has asymptotes at -3pi/2, -pi/2, pi/2, 3pi/2 => at least 5 branches.
        assert!(
            segs.len() >= 5,
            "expected tan(x) to split into >= 5 segments, got {}",
            segs.len()
        );
    }

    #[test]
    fn reciprocal_splits_at_zero() {
        let EvalOutcome::Plot(scene) = evaluate_input("1/x").unwrap() else {
            panic!("expected plot");
        };
        let segs = sample_explicit_1d(&scene.env, &scene.curves_1d[0].expr, -5.0, 5.0, None, 1000);
        assert!(segs.len() >= 2, "expected 1/x to split at x=0");
    }

    #[test]
    fn parametric_unit_circle_stays_on_radius_one() {
        let EvalOutcome::Plot(scene) = evaluate_input("(cos(t), sin(t))").unwrap() else {
            panic!("expected plot");
        };
        let segs = sample_parametric(
            &scene.env,
            &scene.parametrics[0],
            DEFAULT_T_MIN,
            DEFAULT_T_MAX,
            256,
        );
        assert_eq!(segs.len(), 1);
        for [x, y] in &segs[0] {
            assert!((x * x + y * y - 1.0).abs() < 1e-12);
        }
    }

    #[test]
    fn polar_cardioid_samples_cleanly() {
        let EvalOutcome::Plot(scene) = evaluate_input("r = 1 + cos(theta)").unwrap() else {
            panic!("expected plot");
        };
        let segs = sample_polar(
            &scene.env,
            &scene.polars[0],
            DEFAULT_T_MIN,
            DEFAULT_T_MAX,
            256,
        );
        assert_eq!(segs.len(), 1);
        assert_eq!(segs[0].len(), 256);
        assert!((segs[0][0][0] - 2.0).abs() < 1e-12);
    }
}
