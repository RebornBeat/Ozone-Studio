//! Composition measured from the PIXELS (2026-12-16): the analysis used to report `composition: absent` because nothing produced it. What a pixel array decides is measured here, with the definition stated beside each number;
//! what needs a model (depth layers, which object a focal point belongs to) stays absent and the analysis says so.
//!
//! Working grid: the image is reduced to at most 256 pixels on its long side (triangle filter) and read as luminance Y = 0.299 R + 0.587 G + 0.114 B in [0, 1]. The gradient is the central difference
//! |grad Y| = sqrt((Y(x+1,y)-Y(x-1,y))^2 + (Y(x,y+1)-Y(x,y-1))^2); "visual weight" is gradient (edge) energy, the stated proxy: no saliency model is used.
//! * symmetry.horizontal / vertical: 1 - mean |Y - Y mirrored left-right / top-bottom|; symmetry.radial: the same for the 180 degree rotation about the centre (point symmetry). `axis` stays None (no detection criterion is stated).
//! * visual_weight.quadrants: share of the total gradient energy in [top-left, top-right, bottom-left, bottom-right]; centre = the energy-weighted centroid in 0..1; balance_score = 1 - distance(centre, (0.5, 0.5)) / 0.70711.
//! * focal point: ONE point, the energy-weighted centroid of the 10 % of pixels with the highest gradient; strength = that group's share of the total energy; no object is associated.
//! * rule of thirds: `score` = the share of that top-10 % energy lying within 1/12 of the frame of one of the four thirds intersections; `compliant` = the focal point itself is within 1/12 (both axes) of an intersection;
//!   `intersection_points` = the intersections whose box holds more than twice its area share (the box is (1/6)^2 = 1/36 of the frame) of that energy.
//! * leading lines: straight segments at least a quarter of the short side long, found by Canny (50 / 150 on 8-bit luminance, after a 5 px Gaussian) and a Hough transform with the crate's own `vision` primitives; end points in 0..1,
//!   strength = length / diagonal, type by angle (within 10 degrees of an axis = Horizontal or Vertical, otherwise Diagonal). Curved and converging lines are not detected.
use crate::{CompositionAnalysis, FocalPoint, LeadingLine, LineType, RuleOfThirds, SymmetryAnalysis, VisualWeight};

fn leading_lines(y: &[f64], w: usize, h: usize) -> Vec<LeadingLine> {
    let g: Vec<f32> = y.iter().map(|v| (*v * 255.0) as f32).collect();
    let edges = crate::vision::canny(&crate::vision::gauss(&g, w, h, 5, None), w, h, 50.0, 150.0);
    let short = w.min(h);
    let diagonal = ((w * w + h * h) as f32).sqrt();
    crate::vision::hough_segments(&edges, w, h, 180, (short / 4).max(8), short as f32 / 4.0, 3.0).into_iter().map(|[x1, y1, x2, y2]| {
        let angle = (y2 - y1).atan2(x2 - x1).to_degrees().abs();
        let off_horizontal = angle.min(180.0 - angle);
        LeadingLine { start: (x1 / w as f32, y1 / h as f32), end: (x2 / w as f32, y2 / h as f32), strength: ((x2 - x1).powi(2) + (y2 - y1).powi(2)).sqrt() / diagonal,
            line_type: if off_horizontal <= 10.0 { LineType::Horizontal } else if off_horizontal >= 80.0 { LineType::Vertical } else { LineType::Diagonal } }
    }).collect()
}

pub const BASIS: &str = "composition measured from pixels on a grid of at most 256 px (luminance gradient energy as visual weight; mirror similarity for symmetry; thirds = top-10 % gradient energy within 1/12 of an intersection); straight leading lines by Canny + Hough; depth layers and object association are absent (they need a model)";

pub fn measure(img: &image::RgbImage) -> Option<CompositionAnalysis> {
    let (w0, h0) = (img.width(), img.height());
    if w0 < 8 || h0 < 8 { return None; }
    let scale = (256.0 / w0.max(h0) as f64).min(1.0);
    let (w, h) = (((w0 as f64 * scale).round() as u32).max(8), ((h0 as f64 * scale).round() as u32).max(8));
    let small = if (w, h) == (w0, h0) { img.clone() } else { image::imageops::resize(img, w, h, image::imageops::FilterType::Triangle) };
    let (wu, hu) = (w as usize, h as usize);
    let y: Vec<f64> = small.pixels().map(|p| (0.299 * p[0] as f64 + 0.587 * p[1] as f64 + 0.114 * p[2] as f64) / 255.0).collect();
    let at = |x: usize, yy: usize| y[yy * wu + x];
    let mirror = |f: &dyn Fn(usize, usize) -> (usize, usize)| -> f64 { let mut s = 0.0; for yy in 0..hu { for x in 0..wu { let (mx, my) = f(x, yy); s += (at(x, yy) - at(mx, my)).abs(); } } 1.0 - s / (wu * hu) as f64 };
    let symmetry = SymmetryAnalysis { horizontal: mirror(&|x, yy| (wu - 1 - x, yy)) as f32, vertical: mirror(&|x, yy| (x, hu - 1 - yy)) as f32, radial: mirror(&|x, yy| (wu - 1 - x, hu - 1 - yy)) as f32, axis: None };
    // gradient energy on the interior (the central difference needs both neighbours)
    let mut g: Vec<(f64, usize, usize)> = Vec::with_capacity((wu - 2) * (hu - 2));
    for yy in 1..hu - 1 { for x in 1..wu - 1 { let gx = at(x + 1, yy) - at(x - 1, yy); let gy = at(x, yy + 1) - at(x, yy - 1); g.push(((gx * gx + gy * gy).sqrt(), x, yy)); } }
    let total: f64 = g.iter().map(|v| v.0).sum();
    if !(total > 1e-12) { return None; } // a perfectly flat image has no gradient: nothing is measurable (not zero-filled)
    let norm = |x: usize, yy: usize| ((x as f64 + 0.5) / wu as f64, (yy as f64 + 0.5) / hu as f64);
    let (mut q, mut cx, mut cy) = ([0.0f64; 4], 0.0f64, 0.0f64);
    for &(e, x, yy) in &g { let (nx, ny) = norm(x, yy); q[(if ny >= 0.5 { 2 } else { 0 }) + if nx >= 0.5 { 1 } else { 0 }] += e; cx += e * nx; cy += e * ny; }
    let centre = (cx / total, cy / total);
    let visual_weight = VisualWeight { quadrants: [(q[0] / total) as f32, (q[1] / total) as f32, (q[2] / total) as f32, (q[3] / total) as f32], center: (centre.0 as f32, centre.1 as f32),
        balance_score: (1.0 - ((centre.0 - 0.5).powi(2) + (centre.1 - 0.5).powi(2)).sqrt() / std::f64::consts::FRAC_1_SQRT_2).clamp(0.0, 1.0) as f32 };
    let mut order: Vec<&(f64, usize, usize)> = g.iter().collect();
    order.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    let top = &order[..(order.len() / 10).max(1)];
    let top_total: f64 = top.iter().map(|v| v.0).sum::<f64>().max(1e-12);
    let (fx, fy) = (top.iter().map(|v| v.0 * norm(v.1, v.2).0).sum::<f64>() / top_total, top.iter().map(|v| v.0 * norm(v.1, v.2).1).sum::<f64>() / top_total);
    let third = [1.0 / 3.0, 2.0 / 3.0];
    let near = |px: f64, py: f64, tx: f64, ty: f64| (px - tx).abs() <= 1.0 / 12.0 && (py - ty).abs() <= 1.0 / 12.0;
    let mut in_box = 0.0f64; let mut points = Vec::new();
    for &tx in &third { for &ty in &third {
        let share: f64 = top.iter().filter(|v| { let (nx, ny) = norm(v.1, v.2); near(nx, ny, tx, ty) }).map(|v| v.0).sum::<f64>() / top_total;
        in_box += share;
        if share > 2.0 / 36.0 { points.push((tx as f32, ty as f32)); }
    } }
    let compliant = third.iter().any(|&tx| third.iter().any(|&ty| near(fx, fy, tx, ty)));
    Some(CompositionAnalysis {
        rule_of_thirds: RuleOfThirds { compliant, score: in_box.clamp(0.0, 1.0) as f32, intersection_points: points },
        symmetry, focal_points: vec![FocalPoint { x: fx as f32, y: fy as f32, strength: (top_total / total) as f32, object_id: None }], visual_weight,
        leading_lines: leading_lines(&y, wu, hu), depth_layers: Vec::new(), composition_score: 0.0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn img(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 3]) -> image::RgbImage { image::RgbImage::from_fn(w, h, |x, y| image::Rgb(f(x, y))) }
    #[test] fn a_left_right_mirror_image_is_horizontally_symmetric_and_a_gradient_is_not() {
        let m = img(64, 64, |x, y| { let d = (x as i32 - 31).abs() as u8 * 4; [d, d, (y * 2) as u8] });
        let c = measure(&m).unwrap(); assert!(c.symmetry.horizontal > 0.97, "{}", c.symmetry.horizontal);
        let ramp = img(64, 64, |x, _| [(x * 4) as u8; 3]);
        let r = measure(&ramp).unwrap(); assert!(r.symmetry.horizontal < 0.6, "{}", r.symmetry.horizontal);
    }
    #[test] fn a_bright_block_on_a_thirds_intersection_is_compliant_and_one_at_the_centre_is_not() {
        let at = |cx: u32, cy: u32| img(96, 96, move |x, y| if (x as i32 - cx as i32).abs() < 5 && (y as i32 - cy as i32).abs() < 5 { [255; 3] } else { [0; 3] });
        let thirds = measure(&at(32, 32)).unwrap(); assert!(thirds.rule_of_thirds.compliant && thirds.rule_of_thirds.score > 0.5, "{:?}", thirds.rule_of_thirds);
        let centre = measure(&at(48, 48)).unwrap(); assert!(!centre.rule_of_thirds.compliant);
        assert!((centre.visual_weight.center.0 - 0.5).abs() < 0.05 && centre.visual_weight.balance_score > 0.9);
    }
    #[test] fn a_flat_image_has_nothing_to_measure_and_a_tiny_one_is_refused() { assert!(measure(&img(32, 32, |_, _| [90; 3])).is_none()); assert!(measure(&img(4, 4, |x, _| [x as u8; 3])).is_none()); }
}
