//! ArtStudy — the image modality's measurements of what drawing and painting guides teach a person to SEE (operator 2026-11-18: "look at guides like learning to draw /
//! paint — lines, contours, shadows … capture and expand the modality"). Every number here is computed from the pixels; nothing is a label guessed from a filename or a model.
//!
//! What the guides name -> what is measured:
//!   value / tonal structure (Notan, light-mid-dark)  -> luminance histogram, key, range, Otsu two-value split (the notan), 3-value k-means (light / mid / dark: share + mean)
//!   edges (hard / soft)                              -> Sobel gradient: edge density, hard / medium / soft shares of edge pixels
//!   line & contour direction                         -> gradient-orientation histogram of edge pixels (weighted by strength): dominant directions, horizontal / vertical / diagonal share
//!   colour temperature (warm light, cool shadow)     -> warm-cool balance overall, and in the lightest vs the darkest third of the tonal range
//!   direction of light                               -> least-squares plane through a 16x16 luminance map: direction + how directional it is (or "diffuse")
//! NOT computed here (listed in `not_computed`, never faked): lost-and-found edges, vanishing points / perspective, gesture, proportion, form (3D) — they need
//! contour tracing / line-segment fitting / object structure that this action does not do yet (the YOLO / depth / pose tools of visual-mcp cover parts of form).

use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ValueStructure {
    /// 16-bin luminance histogram, shares sum to 1 (dark -> light)
    pub histogram: Vec<f32>,
    pub mean: f32,
    /// 2nd to 98th percentile spread (0..1): how much of the tonal range the picture uses
    pub range: f32,
    /// "high-key" (light overall) | "mid-key" | "low-key" (dark overall)
    pub key: String,
    /// Otsu threshold (0..1) and the share of the picture on the dark side — the NOTAN
    pub notan_threshold: f32,
    pub notan_dark_share: f32,
    /// three average values from 3-class k-means: (mean luminance, area share) for dark, mid, light
    pub three_values: Vec<(f32, f32)>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct EdgeCharacter {
    /// share of pixels whose gradient is an edge
    pub edge_density: f32,
    pub hard_share: f32,
    pub medium_share: f32,
    pub soft_share: f32,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct LineDirections {
    /// top directions in degrees (0 = horizontal line, 90 = vertical), with their share of edge strength
    pub dominant: Vec<(u32, f32)>,
    pub horizontal_share: f32,
    pub vertical_share: f32,
    pub diagonal_share: f32,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ColourTemperature {
    /// (mean R - mean B) / 255 over coloured pixels: >0 warm, <0 cool
    pub overall: f32,
    pub in_lights: f32,
    pub in_shadows: f32,
    /// "warm light / cool shadow" | "cool light / warm shadow" | "uniform" | "neutral (little colour)"
    pub relationship: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct LightDirection {
    /// where the light comes FROM, as an angle in degrees on the image plane (0 = from the right, 90 = from the top), or None when diffuse
    pub from_angle_deg: Option<f32>,
    /// 0..1: luminance change across the picture relative to its range
    pub directionality: f32,
    pub description: String,
    /// LEFT/RIGHT side only, measured after removing each row's mean (the usual ground / sky gradient that swamps the vertical component, found by testing on rendered scenes):
    /// "from the left" | "from the right" | "no clear side"
    pub side: String,
    pub side_strength: f32,
    /// the vertical component of `from_angle_deg` is confounded by large backgrounds (ground planes, skies); trust `side` more than the full angle
    pub vertical_confounded: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ArtStudyResult {
    pub width: u32,
    pub height: u32,
    pub value: ValueStructure,
    pub edges: EdgeCharacter,
    pub lines: LineDirections,
    pub colour_temperature: ColourTemperature,
    pub light: LightDirection,
    pub not_computed: Vec<String>,
}

fn luminance(r: u8, g: u8, b: u8) -> f32 {
    (0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32) / 255.0
}

fn otsu(hist: &[f32; 256]) -> usize {
    let total: f32 = hist.iter().sum();
    let sum_all: f32 = hist.iter().enumerate().map(|(i, h)| i as f32 * h).sum();
    let (mut w_b, mut sum_b, mut best, mut best_t) = (0.0f32, 0.0f32, -1.0f32, 128usize);
    for t in 0..256 {
        w_b += hist[t];
        if w_b == 0.0 {
            continue;
        }
        let w_f = total - w_b;
        if w_f == 0.0 {
            break;
        }
        sum_b += t as f32 * hist[t];
        let m_b = sum_b / w_b;
        let m_f = (sum_all - sum_b) / w_f;
        let between = w_b * w_f * (m_b - m_f) * (m_b - m_f);
        if between > best {
            best = between;
            best_t = t;
        }
    }
    best_t
}

fn percentile(sorted: &[f32], p: f32) -> f32 {
    if sorted.is_empty() {
        return 0.0;
    }
    sorted[((sorted.len() - 1) as f32 * p).round() as usize]
}

/// Analyse decoded RGB bytes (any size; downscaled to <= 512 px on the long side, nearest-neighbour, so cost is bounded).
pub fn study(rgb: &image::RgbImage) -> ArtStudyResult {
    let (ow, oh) = rgb.dimensions();
    let scale = (512.0 / ow.max(oh) as f32).min(1.0);
    let (w, h) = (((ow as f32 * scale) as u32).max(1), ((oh as f32 * scale) as u32).max(1));
    let mut px: Vec<[u8; 3]> = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        for x in 0..w {
            let p = rgb.get_pixel(((x as f32 / scale) as u32).min(ow - 1), ((y as f32 / scale) as u32).min(oh - 1));
            px.push(p.0);
        }
    }
    let l: Vec<f32> = px.iter().map(|p| luminance(p[0], p[1], p[2])).collect();
    let n = l.len() as f32;

    // ---- value structure
    let mut hist16 = vec![0f32; 16];
    let mut hist256 = [0f32; 256];
    for &v in &l {
        hist16[((v * 15.999) as usize).min(15)] += 1.0 / n;
        hist256[((v * 255.0) as usize).min(255)] += 1.0;
    }
    let mean = l.iter().sum::<f32>() / n;
    let mut sorted = l.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let (p2, p98) = (percentile(&sorted, 0.02), percentile(&sorted, 0.98));
    let thr = otsu(&hist256);
    let dark_share = l.iter().filter(|&&v| ((v * 255.0) as usize) <= thr).count() as f32 / n;
    // 3-class k-means on luminance
    let mut c = [0.2f32, 0.5, 0.8];
    let mut assign = vec![0u8; l.len()];
    for _ in 0..12 {
        let (mut s, mut k) = ([0f32; 3], [0f32; 3]);
        for (i, &v) in l.iter().enumerate() {
            let a = (0..3).min_by(|&x, &y| (v - c[x]).abs().partial_cmp(&(v - c[y]).abs()).unwrap()).unwrap();
            assign[i] = a as u8;
            s[a] += v;
            k[a] += 1.0;
        }
        for j in 0..3 {
            if k[j] > 0.0 {
                c[j] = s[j] / k[j];
            }
        }
    }
    let mut counts = [0f32; 3];
    for &a in &assign {
        counts[a as usize] += 1.0;
    }
    let mut three: Vec<(f32, f32)> = (0..3).map(|j| (c[j], counts[j] / n)).collect();
    three.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    let key = if mean > 0.62 { "high-key" } else if mean < 0.38 { "low-key" } else { "mid-key" };
    let value = ValueStructure { histogram: hist16, mean, range: p98 - p2, key: key.to_string(), notan_threshold: thr as f32 / 255.0, notan_dark_share: dark_share, three_values: three };

    // ---- gradients (Sobel on luminance)
    let at = |x: i64, y: i64| -> f32 { l[(y.clamp(0, h as i64 - 1) as usize) * w as usize + x.clamp(0, w as i64 - 1) as usize] };
    let mut mag = vec![0f32; l.len()];
    let mut ang = vec![0f32; l.len()];
    for y in 0..h as i64 {
        for x in 0..w as i64 {
            let gx = -at(x - 1, y - 1) - 2.0 * at(x - 1, y) - at(x - 1, y + 1) + at(x + 1, y - 1) + 2.0 * at(x + 1, y) + at(x + 1, y + 1);
            let gy = -at(x - 1, y - 1) - 2.0 * at(x, y - 1) - at(x + 1, y - 1) + at(x - 1, y + 1) + 2.0 * at(x, y + 1) + at(x + 1, y + 1);
            let i = (y as usize) * w as usize + x as usize;
            mag[i] = (gx * gx + gy * gy).sqrt();
            // the LINE runs perpendicular to the gradient; fold into 0..180
            let a = (gy.atan2(gx).to_degrees() + 90.0).rem_euclid(180.0);
            ang[i] = a;
        }
    }
    let edge_thr = 0.25f32; // Sobel magnitude on 0..1 luminance (max ~4): a clear step
    let mut edge_mags: Vec<f32> = mag.iter().cloned().filter(|&m| m > edge_thr).collect();
    edge_mags.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let (hard, medium, soft) = if edge_mags.is_empty() {
        (0.0, 0.0, 0.0)
    } else {
        let en = edge_mags.len() as f32;
        (
            edge_mags.iter().filter(|&&m| m >= 1.2).count() as f32 / en,
            edge_mags.iter().filter(|&&m| m >= 0.6 && m < 1.2).count() as f32 / en,
            edge_mags.iter().filter(|&&m| m < 0.6).count() as f32 / en,
        )
    };
    let edges = EdgeCharacter { edge_density: edge_mags.len() as f32 / n, hard_share: hard, medium_share: medium, soft_share: soft };

    // ---- line directions: 18 bins of 10 degrees weighted by edge strength
    let mut bins = [0f32; 18];
    let mut total = 0f32;
    for i in 0..l.len() {
        if mag[i] > edge_thr {
            bins[((ang[i] / 10.0) as usize).min(17)] += mag[i];
            total += mag[i];
        }
    }
    let share = |lo: f32, hi: f32| -> f32 {
        if total == 0.0 {
            return 0.0;
        }
        (0..18).filter(|&b| { let c = b as f32 * 10.0 + 5.0; c >= lo && c < hi }).map(|b| bins[b]).sum::<f32>() / total
    };
    let horiz = (share(0.0, 15.0) * 15.0 + share(165.0, 180.0) * 15.0) / 15.0; // bins within 15 deg of horizontal
    let vert = share(75.0, 105.0);
    let mut ranked: Vec<(usize, f32)> = bins.iter().enumerate().map(|(i, &v)| (i, if total > 0.0 { v / total } else { 0.0 })).collect();
    ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    let lines = LineDirections {
        dominant: ranked.iter().take(3).filter(|(_, s)| *s > 0.0).map(|(i, s)| ((*i as u32) * 10 + 5, *s)).collect(),
        horizontal_share: horiz.min(1.0),
        vertical_share: vert,
        diagonal_share: (1.0 - horiz.min(1.0) - vert).max(0.0),
    };

    // ---- colour temperature (warm = more red than blue), over coloured pixels only
    let sat = |p: &[u8; 3]| -> f32 { let mx = p[0].max(p[1]).max(p[2]) as f32; let mn = p[0].min(p[1]).min(p[2]) as f32; if mx == 0.0 { 0.0 } else { (mx - mn) / mx } };
    let (lo_t, hi_t) = (percentile(&sorted, 0.33), percentile(&sorted, 0.67));
    let (mut all, mut lights, mut shadows) = ((0f32, 0f32), (0f32, 0f32), (0f32, 0f32));
    for (i, p) in px.iter().enumerate() {
        if sat(p) < 0.15 {
            continue;
        }
        let t = p[0] as f32 - p[2] as f32;
        all.0 += t; all.1 += 1.0;
        if l[i] >= hi_t { lights.0 += t; lights.1 += 1.0; }
        if l[i] <= lo_t { shadows.0 += t; shadows.1 += 1.0; }
    }
    let avg = |a: (f32, f32)| if a.1 > 0.0 { a.0 / a.1 / 255.0 } else { 0.0 };
    let (overall, in_l, in_s) = (avg(all), avg(lights), avg(shadows));
    let relationship = if all.1 / n < 0.05 { "neutral (little colour)" } else if in_l - in_s > 0.05 { "warm light / cool shadow" } else if in_s - in_l > 0.05 { "cool light / warm shadow" } else { "uniform" };
    let colour_temperature = ColourTemperature { overall, in_lights: in_l, in_shadows: in_s, relationship: relationship.to_string() };

    // ---- light direction: plane fit to a 16x16 luminance map
    let g = 16usize;
    let mut cell = vec![0f32; g * g];
    let mut cnt = vec![0f32; g * g];
    for y in 0..h as usize {
        for x in 0..w as usize {
            let (cx, cy) = (x * g / w as usize, y * g / h as usize);
            cell[cy * g + cx] += l[y * w as usize + x];
            cnt[cy * g + cx] += 1.0;
        }
    }
    for i in 0..g * g { if cnt[i] > 0.0 { cell[i] /= cnt[i]; } }
    // normalised coordinates -1..1, y up; slope = d(luminance)/d(coordinate) by least squares (centred, so independent terms)
    let (mut sxx, mut sxy_l, mut syy, mut syl) = (0f32, 0f32, 0f32, 0f32);
    let mean_c = cell.iter().sum::<f32>() / (g * g) as f32;
    for cy in 0..g {
        for cx in 0..g {
            let x = (cx as f32 + 0.5) / g as f32 * 2.0 - 1.0;
            let y = 1.0 - (cy as f32 + 0.5) / g as f32 * 2.0;
            let d = cell[cy * g + cx] - mean_c;
            sxx += x * x; syy += y * y; sxy_l += x * d; syl += y * d;
        }
    }
    let (a, b) = (sxy_l / sxx, syl / syy);
    let strength = ((a * a + b * b).sqrt() * 2.0 / (p98 - p2).max(0.05)).min(1.0);
    // row-detrended horizontal slope: subtract each row's mean luminance, then fit x only
    let (mut sx_d, mut sxx_d) = (0f32, 0f32);
    for cy in 0..g {
        let row_mean = (0..g).map(|cx| cell[cy * g + cx]).sum::<f32>() / g as f32;
        for cx in 0..g {
            let x = (cx as f32 + 0.5) / g as f32 * 2.0 - 1.0;
            sx_d += x * (cell[cy * g + cx] - row_mean);
            sxx_d += x * x;
        }
    }
    let a_h = sx_d / sxx_d;
    let side_strength = (a_h.abs() * 2.0 / (p98 - p2).max(0.05)).min(1.0);
    let side = if side_strength < 0.1 { "no clear side" } else if a_h > 0.0 { "from the right" } else { "from the left" };
    let light = if strength < 0.15 {
        LightDirection { from_angle_deg: None, directionality: strength, description: "diffuse — no clear direction of light across the picture".to_string(), side: side.to_string(), side_strength, vertical_confounded: true }
    } else {
        let ang = b.atan2(a).to_degrees().rem_euclid(360.0);
        let dir_name = if (ang >= 337.5) || ang < 22.5 { "the right" } else if ang < 67.5 { "the upper right" } else if ang < 112.5 { "above" } else if ang < 157.5 { "the upper left" } else if ang < 202.5 { "the left" } else if ang < 247.5 { "the lower left" } else if ang < 292.5 { "below" } else { "the lower right" };
        LightDirection { from_angle_deg: Some(ang), directionality: strength, description: format!("the picture is lightest toward {}", dir_name), side: side.to_string(), side_strength, vertical_confounded: true }
    };

    ArtStudyResult {
        width: ow,
        height: oh,
        value,
        edges,
        lines,
        colour_temperature,
        light,
        not_computed: vec![
            "lost-and-found edges (needs contour tracing)".into(),
            "vanishing points / perspective (needs line-segment fitting)".into(),
            "gesture, proportion and form (need object/structure analysis — see yolo / pose / depth tools)".into(),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gradient_h() -> image::RgbImage {
        image::RgbImage::from_fn(128, 64, |x, _| { let v = (x * 2) as u8; image::Rgb([v, v, v]) })
    }

    #[test]
    fn dark_to_light_gradient_is_directional_and_midkey() {
        let r = study(&gradient_h());
        assert!(r.light.from_angle_deg.is_some(), "a left-to-right ramp has a direction");
        let a = r.light.from_angle_deg.unwrap();
        assert!(a < 30.0 || a > 330.0, "lightest toward the right, got {a}");
        assert_eq!(r.value.key, "mid-key");
        assert!(r.value.range > 0.8);
    }

    #[test]
    fn side_ignores_a_strong_vertical_background_gradient() {
        // strong top-to-bottom ramp (ground/sky) plus a weak left-to-right ramp: the side must come from the horizontal part
        let img = image::RgbImage::from_fn(128, 128, |x, y| { let v = (y as f32 * 1.4 + (127 - x) as f32 * 0.35).min(255.0) as u8; image::Rgb([v, v, v]) });
        let r = study(&img);
        assert_eq!(r.light.side, "from the left", "got {:?}", r.light);
    }

    #[test]
    fn flat_grey_is_diffuse_with_no_edges() {
        let r = study(&image::RgbImage::from_pixel(64, 64, image::Rgb([128, 128, 128])));
        assert!(r.light.from_angle_deg.is_none());
        assert!(r.edges.edge_density < 0.001);
        assert_eq!(r.colour_temperature.relationship, "neutral (little colour)");
    }

    #[test]
    fn black_and_white_halves_give_a_hard_vertical_edge_and_a_balanced_notan() {
        let img = image::RgbImage::from_fn(64, 64, |x, _| if x < 32 { image::Rgb([0, 0, 0]) } else { image::Rgb([255, 255, 255]) });
        let r = study(&img);
        assert!((r.value.notan_dark_share - 0.5).abs() < 0.05);
        assert!(r.edges.hard_share > 0.9, "a black/white step is a hard edge");
        assert!(r.lines.vertical_share > 0.9, "the edge line runs vertically");
    }

    #[test]
    fn warm_light_cool_shadow_is_detected() {
        // light pixels orange, dark pixels blue
        let img = image::RgbImage::from_fn(64, 64, |x, _| if x < 32 { image::Rgb([20, 30, 90]) } else { image::Rgb([250, 190, 120]) });
        let r = study(&img);
        assert_eq!(r.colour_temperature.relationship, "warm light / cool shadow");
    }
}
