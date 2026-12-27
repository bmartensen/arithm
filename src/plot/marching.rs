use std::collections::HashMap;

/// Extract contour polylines at `level` from a row-major `nx × ny` scalar grid where
/// row `0` corresponds to `y_min` and row `ny - 1` corresponds to `y_max`.
#[allow(clippy::too_many_arguments)]
pub fn extract_contour_polylines(
    values: &[f64],
    nx: usize,
    ny: usize,
    x_min: f64,
    x_max: f64,
    y_min: f64,
    y_max: f64,
    level: f64,
) -> Vec<Vec<[f64; 2]>> {
    if nx < 2 || ny < 2 || values.len() != nx * ny {
        return Vec::new();
    }

    let dx = (x_max - x_min) / (nx - 1) as f64;
    let dy = (y_max - y_min) / (ny - 1) as f64;
    let mut segments: Vec<([f64; 2], [f64; 2])> = Vec::new();

    for j in 0..(ny - 1) {
        let y0 = y_min + j as f64 * dy;
        let y1 = y0 + dy;
        let row0 = j * nx;
        let row1 = (j + 1) * nx;

        for i in 0..(nx - 1) {
            let v00 = values[row0 + i] - level; // bottom-left
            let v10 = values[row0 + i + 1] - level; // bottom-right
            let v11 = values[row1 + i + 1] - level; // top-right
            let v01 = values[row1 + i] - level; // top-left

            if !(v00.is_finite() && v10.is_finite() && v11.is_finite() && v01.is_finite()) {
                continue;
            }

            let mask = (usize::from(v00 >= 0.0))
                | (usize::from(v10 >= 0.0) << 1)
                | (usize::from(v11 >= 0.0) << 2)
                | (usize::from(v01 >= 0.0) << 3);

            if mask == 0 || mask == 15 {
                continue;
            }

            let x0 = x_min + i as f64 * dx;
            let x1 = x0 + dx;

            // Edge indices: 0 = bottom (v00-v10), 1 = right (v10-v11),
            //               2 = top    (v01-v11), 3 = left  (v00-v01)
            let edge_pt = |edge: u8| -> [f64; 2] {
                match edge {
                    0 => [lerp_pos(x0, x1, v00, v10), y0],
                    1 => [x1, lerp_pos(y0, y1, v10, v11)],
                    2 => [lerp_pos(x0, x1, v01, v11), y1],
                    3 => [x0, lerp_pos(y0, y1, v00, v01)],
                    _ => unreachable!(),
                }
            };

            let pairs: &[(u8, u8)] = match mask {
                1 | 14 => &[(3, 0)],
                2 | 13 => &[(0, 1)],
                3 | 12 => &[(3, 1)],
                4 | 11 => &[(1, 2)],
                5 => {
                    let center = 0.25 * (v00 + v10 + v11 + v01);
                    if center >= 0.0 {
                        &[(3, 2), (0, 1)]
                    } else {
                        &[(3, 0), (1, 2)]
                    }
                }
                6 | 9 => &[(0, 2)],
                7 | 8 => &[(3, 2)],
                10 => {
                    let center = 0.25 * (v00 + v10 + v11 + v01);
                    if center >= 0.0 {
                        &[(3, 0), (1, 2)]
                    } else {
                        &[(3, 2), (0, 1)]
                    }
                }
                _ => &[],
            };

            for &(e0, e1) in pairs {
                segments.push((edge_pt(e0), edge_pt(e1)));
            }
        }
    }

    chain_segments(segments, (dx.abs().min(dy.abs()) * 1e-4).max(1e-9))
}

fn lerp_pos(a: f64, b: f64, va: f64, vb: f64) -> f64 {
    let denom = va - vb;
    if denom.abs() < 1e-15 {
        0.5 * (a + b)
    } else {
        let t = (va / denom).clamp(0.0, 1.0);
        a + t * (b - a)
    }
}

/// Stitch disconnected marching-squares segments into contiguous polylines so plotting stays fast.
fn chain_segments(segments: Vec<([f64; 2], [f64; 2])>, eps: f64) -> Vec<Vec<[f64; 2]>> {
    if segments.is_empty() {
        return Vec::new();
    }

    let quant =
        |p: [f64; 2]| -> (i64, i64) { ((p[0] / eps).round() as i64, (p[1] / eps).round() as i64) };

    let mut adjacency: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (idx, &(a, b)) in segments.iter().enumerate() {
        adjacency.entry(quant(a)).or_default().push(idx);
        adjacency.entry(quant(b)).or_default().push(idx);
    }

    let mut used = vec![false; segments.len()];
    let mut polylines = Vec::new();

    for start_idx in 0..segments.len() {
        if used[start_idx] {
            continue;
        }
        used[start_idx] = true;
        let (a, b) = segments[start_idx];
        let mut chain = vec![a, b];

        // Extend forward from the tail.
        loop {
            let tail = *chain.last().unwrap();
            let key = quant(tail);
            let next = adjacency
                .get(&key)
                .and_then(|list| list.iter().copied().find(|&i| !used[i]));
            let Some(seg_idx) = next else { break };
            used[seg_idx] = true;
            let (sa, sb) = segments[seg_idx];
            if quant(sa) == key {
                chain.push(sb);
            } else {
                chain.push(sa);
            }
        }

        // Extend backward from the head.
        chain.reverse();
        loop {
            let tail = *chain.last().unwrap();
            let key = quant(tail);
            let next = adjacency
                .get(&key)
                .and_then(|list| list.iter().copied().find(|&i| !used[i]));
            let Some(seg_idx) = next else { break };
            used[seg_idx] = true;
            let (sa, sb) = segments[seg_idx];
            if quant(sa) == key {
                chain.push(sb);
            } else {
                chain.push(sa);
            }
        }

        polylines.push(chain);
    }

    polylines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_circle_zero_contour_points_lie_on_radius_one() {
        let nx = 65;
        let ny = 65;
        let mut values = vec![0.0; nx * ny];
        for j in 0..ny {
            let y = -2.0 + 4.0 * (j as f64) / (ny - 1) as f64;
            for i in 0..nx {
                let x = -2.0 + 4.0 * (i as f64) / (nx - 1) as f64;
                values[j * nx + i] = x * x + y * y - 1.0;
            }
        }

        let lines = extract_contour_polylines(&values, nx, ny, -2.0, 2.0, -2.0, 2.0, 0.0);
        assert!(!lines.is_empty());
        let total_pts: usize = lines.iter().map(Vec::len).sum();
        assert!(total_pts > 40);
        for line in &lines {
            for &[x, y] in line {
                let r = (x * x + y * y).sqrt();
                assert!((r - 1.0).abs() < 0.02, "expected r≈1, got {r}");
            }
        }
    }

    #[test]
    fn nan_and_constant_fields_do_not_panic() {
        let nan_grid = vec![f64::NAN; 16];
        assert!(extract_contour_polylines(&nan_grid, 4, 4, -1.0, 1.0, -1.0, 1.0, 0.0).is_empty());

        let const_grid = vec![5.0; 16];
        assert!(extract_contour_polylines(&const_grid, 4, 4, -1.0, 1.0, -1.0, 1.0, 0.0).is_empty());
    }
}
