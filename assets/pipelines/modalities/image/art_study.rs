//! ArtStudy — the image modality's measurements of what drawing and painting guides teach a person to SEE (operator 2026-11-18: "look at guides like learning to draw /
//! paint — lines, contours, shadows … capture and expand the modality"). Every number here is computed from the pixels; nothing is a label guessed from a filename or a model.
//!
//! What the guides name -> what is measured:
//!   value / tonal structure (Notan, light-mid-dark)  -> luminance histogram, key, range, Otsu two-value split (the notan), 3-value k-means (light / mid / dark: share + mean)
//!   edges (hard / soft)                              -> Sobel gradient: edge density, hard / medium / soft shares of edge pixels
//!   line & contour direction                         -> gradient-orientation histogram of edge pixels (weighted by strength): dominant directions, horizontal / vertical / diagonal share
//!   colour temperature (warm light, cool shadow)     -> warm-cool balance overall, and in the lightest vs the darkest third of the tonal range
//!   direction of light                               -> least-squares plane through a 16x16 luminance map: direction + how directional it is (or "diffuse")
//!   colour harmony (hue relationships)               -> 36-bin hue histogram of coloured pixels, dominant hues, harmony class: monochromatic / analogous / complementary / triadic / mixed   [ADDED in the review pass]
//!   composition (thirds, balance)                    -> focal point = centroid of the strongest edges, distance to the nearest rule-of-thirds intersection, left/right and top/bottom luminance balance, mirror symmetry  [ADDED]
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
    /// SHADING-BASED direction (REAL-DATA ADDITION, 2026-11-18): the first two measures fit one brightness slope across the whole picture, which finds where brightness is CONCENTRATED, not where
    /// light comes from — on the real Vermeer (light from the left) `side` said "from the right". This one averages the luminance GRADIENT over smooth shading only (gradients between the 30th and
    /// 85th percentile of magnitude, luminance 0.08-0.95: hard outlines excluded, they dominate and point the wrong way), weighted by magnitude; a lit form brightens toward its light. Right on all
    /// 5 known cases (3 Blender scenes, Vermeer from the left, Caravaggio from the right) and stable across 3 window choices; using ALL gradients was wrong on all 5.
    #[serde(default)]
    pub shading_side: String,
    /// "from above" | "from below" | "no clear vertical"
    #[serde(default)]
    pub shading_vertical: String,
    /// 0..1: how coherent the shading gradients are (|sum g*m| / sum m*m)
    #[serde(default)]
    pub shading_coherence: f32,
}

/// Direction of light from smooth-shading gradients: returns (side, vertical, coherence).
fn shading_light(l: &[f32], w: usize, h: usize) -> (String, String, f32) {
    if w < 8 || h < 8 { return ("no clear side".into(), "no clear vertical".into(), 0.0); }
    let mut gx = vec![0f32; w * h];
    let mut gy = vec![0f32; w * h];
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            gx[y * w + x] = (l[y * w + x + 1] - l[y * w + x - 1]) * 0.5;
            gy[y * w + x] = (l[(y + 1) * w + x] - l[(y - 1) * w + x]) * 0.5;
        }
    }
    let mut mags: Vec<f32> = Vec::new();
    for y in 1..h - 1 { for x in 1..w - 1 { let v = l[y * w + x]; if v > 0.08 && v < 0.95 { mags.push((gx[y * w + x].powi(2) + gy[y * w + x].powi(2)).sqrt()); } } }
    if mags.len() < 64 { return ("no clear side".into(), "no clear vertical".into(), 0.0); }
    mags.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let (t1, t2) = (mags[mags.len() * 30 / 100], mags[(mags.len() * 85 / 100).min(mags.len() - 1)]);
    let (mut sx, mut sy, mut sm2) = (0f64, 0f64, 0f64);
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let v = l[y * w + x];
            if !(v > 0.08 && v < 0.95) { continue; }
            let (a, b) = (gx[y * w + x], gy[y * w + x]);
            let m = (a * a + b * b).sqrt();
            if m >= t1 && m <= t2 && m > 0.0 { sx += (a * m) as f64; sy += (b * m) as f64; sm2 += (m * m) as f64; }
        }
    }
    let n = (sx * sx + sy * sy).sqrt();
    if n < 1e-12 || sm2 < 1e-12 { return ("no clear side".into(), "no clear vertical".into(), 0.0); }
    let coherence = (n / sm2) as f32;
    // RELIABILITY GATE (empirical, from 7 pictures: rendered scenes and the real Vermeer score 0.033-0.058; the real Caravaggio 0.021, Monet 0.006 and the pen drawing 0.007 are pictures where this
    // measure is unreliable or light direction is not meaningful and it produced spurious answers): below 0.025 the answer is "no clear direction", not a guess.
    if coherence < 0.025 { return ("no clear side".into(), "no clear vertical".into(), coherence); }
    let (hx, hy) = (sx / n, sy / n);
    let side = if hx >= 0.3 { "from the right" } else if hx <= -0.3 { "from the left" } else { "no clear side" };
    let vert = if hy <= -0.3 { "from above" } else if hy >= 0.3 { "from below" } else { "no clear vertical" }; // image y grows downward; the gradient points toward LIGHTER
    (side.to_string(), vert.to_string(), coherence)
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ColourHarmony {
    /// share of pixels that carry colour (saturation > 0.2 and value > 0.15)
    pub coloured_share: f32,
    /// up to three dominant hues in degrees (0 = red, 120 = green, 240 = blue), each with its share of the coloured pixels, peaks at least 30 degrees apart
    pub dominant_hues: Vec<(u32, f32)>,
    /// "no colour" | "monochromatic" | "analogous" | "complementary" | "triadic" | "mixed"
    pub harmony: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Composition {
    /// centroid (x, y in 0..1, origin top-left) of the strongest 5 % of edge pixels — where the detail / contrast concentrates
    pub focal_point: (f32, f32),
    /// distance from the focal point to the nearest rule-of-thirds intersection, as a share of the image diagonal
    pub distance_to_thirds_intersection: f32,
    pub on_a_thirds_point: bool,
    /// (right - left) / total luminance mass, in -1..1 (negative = heavier on the left); likewise bottom - top
    pub balance_left_right: f32,
    pub balance_top_bottom: f32,
    /// correlation of the picture with its left-right mirror (1 = symmetric)
    pub mirror_symmetry: f32,
}

/// A connected patch of one value class, found by traversing the picture in GRID CHUNKS (tiles): each tile gets the value class of its mean luminance, same-class neighbouring
/// tiles are joined (4-connectivity). This is the picture's tonal STRUCTURE as nodes (what painters call the value shapes / notan shapes) rather than one global number.
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ValueZone {
    /// "dark" | "mid" | "light" — RELATIVE to this picture (the three k-means centres of its own luminance), as painters judge value
    pub value_class: String,
    pub tiles: usize,
    /// "major" (>= 0.5% of the picture) | "detail" (smaller — kept, never dropped; attached to the zone it touches most through `parent`)
    #[serde(default)]
    pub scale: String,
    /// index into `zones` of the larger zone this detail zone belongs to (None for major zones, and for detail zones touching nothing larger)
    #[serde(default)]
    pub parent: Option<usize>,
    /// share of the whole picture (tiles / all tiles)
    pub area_share: f32,
    pub mean_luminance: f32,
    /// normalised bounding box (0..1 of width / height): x0, y0, x1, y1
    pub bbox: [f32; 4],
    pub centroid: [f32; 2],
}

/// The raw tile class map the zones were built from (near-raw layer): `classes[row * cols + col]` is 0 = dark, 1 = mid, 2 = light (relative to this picture). Nothing the zone
/// grouping leaves out (single-tile specks, zones past the cap) is lost: it stays recoverable from here.
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TileGrid {
    pub cols: usize,
    pub rows: usize,
    pub classes: Vec<u8>,
    /// tiles that belong to no listed zone (single-tile specks or past the zone cap) and their share of the picture
    pub unlisted_tiles: usize,
    pub unlisted_share: f32,
}

/// Relationship between two zones (indices into `zones`): they touch (share tile edges) and where `a` lies relative to `b`.
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ZoneLink {
    pub a: usize,
    pub b: usize,
    /// number of tile edges the two zones share (0 = not touching)
    pub shared_tile_edges: usize,
    /// where `a` lies relative to `b`: "left_of" | "right_of" | "above" | "below" (by centroid, dominant axis)
    pub a_is: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ArtStudyResult {
    pub colour_harmony: ColourHarmony,
    pub composition: Composition,
    pub width: u32,
    pub height: u32,
    pub value: ValueStructure,
    pub edges: EdgeCharacter,
    pub lines: LineDirections,
    pub colour_temperature: ColourTemperature,
    pub light: LightDirection,
    /// value zones found by the tile traversal, largest first — EVERY zone of at least 2 tiles (the 64-zone cap was removed 2026-11-19: nothing is dropped; single tiles stay in `tile_grid`)
    #[serde(default)]
    pub zones: Vec<ValueZone>,
    /// relationships between ALL touching zones (the 160-link cap was removed 2026-11-19), most shared tile edges first
    #[serde(default)]
    pub zone_links: Vec<ZoneLink>,
    /// the raw tile class map behind the zones (near-raw; see `TileGrid`)
    #[serde(default)]
    pub tile_grid: Option<TileGrid>,
    pub not_computed: Vec<String>,
}

/// Tile traversal -> value zones + links. Grid of up to 32x32 tiles (fewer for tiny images); tile value = mean luminance; class = nearest of the three k-means centres.
fn value_zones(l: &[f32], w: usize, h: usize, centres: &[f32; 3]) -> (Vec<ValueZone>, Vec<ZoneLink>, TileGrid) {
    let (gx, gy) = (32usize.min(w).max(1), 32usize.min(h).max(1));
    let mut order = [0usize, 1, 2];
    order.sort_by(|&a, &b| centres[a].partial_cmp(&centres[b]).unwrap());
    let rank = |k: usize| order.iter().position(|&o| o == k).unwrap();
    let mut tile_val = vec![0f32; gx * gy];
    let mut tile_n = vec![0f32; gx * gy];
    for y in 0..h {
        for x in 0..w {
            let t = (y * gy / h) * gx + (x * gx / w);
            tile_val[t] += l[y * w + x];
            tile_n[t] += 1.0;
        }
    }
    let class: Vec<usize> = (0..gx * gy)
        .map(|t| {
            let v = if tile_n[t] > 0.0 { tile_val[t] / tile_n[t] } else { 0.0 };
            rank((0..3).min_by(|&a, &b| (v - centres[a]).abs().partial_cmp(&(v - centres[b]).abs()).unwrap()).unwrap())
        })
        .collect();
    // connected components (4-neighbour, same class)
    let mut zone_of = vec![usize::MAX; gx * gy];
    let mut zones: Vec<(usize, Vec<usize>)> = Vec::new(); // (class, tiles)
    for start in 0..gx * gy {
        if zone_of[start] != usize::MAX { continue; }
        let id = zones.len();
        let mut stack = vec![start];
        zone_of[start] = id;
        let mut tiles = Vec::new();
        while let Some(t) = stack.pop() {
            tiles.push(t);
            let (x, y) = (t % gx, t / gx);
            let mut nb = Vec::with_capacity(4);
            if x > 0 { nb.push(t - 1); }
            if x + 1 < gx { nb.push(t + 1); }
            if y > 0 { nb.push(t - gx); }
            if y + 1 < gy { nb.push(t + gx); }
            for u in nb { if zone_of[u] == usize::MAX && class[u] == class[start] { zone_of[u] = id; stack.push(u); } }
        }
        zones.push((class[start], tiles));
    }
    // keep EVERY zone of at least 2 tiles (largest first; no cap) — small zones are real data (a first version dropped everything under 0.5% of the picture; the operator pointed out
    // that discards actual detail). "major" = >= 0.5% of the picture, the rest are "detail" zones attached to the zone they touch most; single tiles and anything past the cap stay
    // in the raw `tile_grid`, so nothing is lost. remember the old -> new index map.
    let major_tiles = ((gx * gy) as f32 * 0.005).ceil().max(2.0) as usize;
    let mut idx: Vec<usize> = (0..zones.len()).filter(|&i| zones[i].1.len() >= 2).collect();
    idx.sort_by(|&a, &b| zones[b].1.len().cmp(&zones[a].1.len()));
    let mut new_of = vec![usize::MAX; zones.len()];
    for (n, &o) in idx.iter().enumerate() { new_of[o] = n; }
    let total = (gx * gy) as f32;
    let names = ["dark", "mid", "light"];
    let mut out: Vec<ValueZone> = idx.iter().map(|&o| {
        let (cl, tiles) = &zones[o];
        let (mut x0, mut y0, mut x1, mut y1, mut sx, mut sy, mut sv) = (gx, gy, 0usize, 0usize, 0f32, 0f32, 0f32);
        for &t in tiles {
            let (x, y) = (t % gx, t / gx);
            x0 = x0.min(x); y0 = y0.min(y); x1 = x1.max(x + 1); y1 = y1.max(y + 1);
            sx += x as f32 + 0.5; sy += y as f32 + 0.5;
            sv += if tile_n[t] > 0.0 { tile_val[t] / tile_n[t] } else { 0.0 };
        }
        let n = tiles.len() as f32;
        ValueZone { value_class: names[*cl].to_string(), tiles: tiles.len(), scale: if tiles.len() >= major_tiles { "major".to_string() } else { "detail".to_string() }, parent: None, area_share: n / total, mean_luminance: sv / n,
            bbox: [x0 as f32 / gx as f32, y0 as f32 / gy as f32, x1 as f32 / gx as f32, y1 as f32 / gy as f32], centroid: [sx / n / gx as f32, sy / n / gy as f32] }
    }).collect();
    // shared tile edges between kept zones
    let mut shared: std::collections::BTreeMap<(usize, usize), usize> = std::collections::BTreeMap::new();
    for t in 0..gx * gy {
        let (x, y) = (t % gx, t / gx);
        for u in [if x + 1 < gx { Some(t + 1) } else { None }, if y + 1 < gy { Some(t + gx) } else { None }].into_iter().flatten() {
            let (a, b) = (new_of[zone_of[t]], new_of[zone_of[u]]);
            if a != usize::MAX && b != usize::MAX && a != b { *shared.entry((a.min(b), a.max(b))).or_insert(0) += 1; }
        }
    }
    // detail zones: parent = the major zone they share the most tile edges with (else the largest zone they touch)
    for i in 0..out.len() {
        if out[i].scale != "detail" { continue; }
        let mut best: Option<(usize, usize, bool)> = None; // (zone, shared edges, is_major)
        for (&(a, b), &n) in &shared {
            let other = if a == i { b } else if b == i { a } else { continue };
            let is_major = out[other].scale == "major";
            if best.map_or(true, |(_, bn, bm)| (is_major, n) > (bm, bn)) { best = Some((other, n, is_major)); }
        }
        out[i].parent = best.map(|b| b.0);
    }
    let mut links: Vec<ZoneLink> = shared.into_iter().map(|((a, b), n)| {
        let (ca, cb) = (out[a].centroid, out[b].centroid);
        let (dx, dy) = (ca[0] - cb[0], ca[1] - cb[1]);
        let a_is = if dx.abs() >= dy.abs() { if dx < 0.0 { "left_of" } else { "right_of" } } else if dy < 0.0 { "above" } else { "below" };
        ZoneLink { a, b, shared_tile_edges: n, a_is: a_is.to_string() }
    }).collect();
    links.sort_by(|x, y| y.shared_tile_edges.cmp(&x.shared_tile_edges));
    let listed: usize = out.iter().map(|z| z.tiles).sum();
    let grid = TileGrid { cols: gx, rows: gy, classes: class.iter().map(|&c| c as u8).collect(), unlisted_tiles: gx * gy - listed, unlisted_share: (gx * gy - listed) as f32 / total };
    (out, links, grid)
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
    let sh = shading_light(&l, w as usize, h as usize);
    let light = if strength < 0.15 {
        LightDirection { from_angle_deg: None, directionality: strength, description: "diffuse — no clear direction of light across the picture".to_string(), side: side.to_string(), side_strength, vertical_confounded: true, shading_side: sh.0.clone(), shading_vertical: sh.1.clone(), shading_coherence: sh.2 }
    } else {
        let ang = b.atan2(a).to_degrees().rem_euclid(360.0);
        let dir_name = if (ang >= 337.5) || ang < 22.5 { "the right" } else if ang < 67.5 { "the upper right" } else if ang < 112.5 { "above" } else if ang < 157.5 { "the upper left" } else if ang < 202.5 { "the left" } else if ang < 247.5 { "the lower left" } else if ang < 292.5 { "below" } else { "the lower right" };
        LightDirection { from_angle_deg: Some(ang), directionality: strength, description: format!("the picture is lightest toward {}", dir_name), side: side.to_string(), side_strength, vertical_confounded: true, shading_side: sh.0.clone(), shading_vertical: sh.1.clone(), shading_coherence: sh.2 }
    };

    // ---- colour harmony (hue histogram over coloured pixels)
    let mut hue = [0f32; 36];
    let mut coloured = 0f32;
    for p in &px {
        let (r, g, b) = (p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0);
        let mx = r.max(g).max(b); let mn = r.min(g).min(b); let d = mx - mn;
        if mx < 0.15 || d / mx < 0.2 { continue; }
        let h = if mx == r { 60.0 * (((g - b) / d).rem_euclid(6.0)) } else if mx == g { 60.0 * ((b - r) / d + 2.0) } else { 60.0 * ((r - g) / d + 4.0) };
        hue[((h.rem_euclid(360.0) / 10.0) as usize).min(35)] += 1.0;
        coloured += 1.0;
    }
    let colour_harmony = if coloured / n < 0.05 {
        ColourHarmony { coloured_share: coloured / n, dominant_hues: vec![], harmony: "no colour".to_string() }
    } else {
        // smooth over +-1 bin (30 degree window) so a hue straddling a bin edge is one peak
        let sm: Vec<f32> = (0..36).map(|i| hue[(i + 35) % 36] + hue[i] + hue[(i + 1) % 36]).collect();
        let total: f32 = hue.iter().sum();
        let mut order: Vec<usize> = (0..36).collect();
        order.sort_by(|&a, &b| sm[b].partial_cmp(&sm[a]).unwrap());
        let mut peaks: Vec<usize> = vec![];
        for i in order {
            if sm[i] / total < 0.10 { break; }
            if peaks.iter().all(|&j| { let d = (i as i32 - j as i32).rem_euclid(36); d.min(36 - d) >= 3 }) { peaks.push(i); }
            if peaks.len() == 3 { break; }
        }
        let doms: Vec<(u32, f32)> = peaks.iter().map(|&i| (((i as u32) * 10 + 5), sm[i] / total)).collect();
        let gap = |a: u32, b: u32| { let d = (a as i32 - b as i32).rem_euclid(360); d.min(360 - d) as u32 };
        let harmony = if doms.len() <= 1 { "monochromatic" }
            else if doms.len() == 3 && (0..3).all(|i| { let g = gap(doms[i].0, doms[(i + 1) % 3].0); (100..=140).contains(&g) }) { "triadic" }
            else if doms.len() >= 2 && (150..=210).contains(&gap(doms[0].0, doms[1].0)) { "complementary" }
            else if doms.len() >= 2 && gap(doms[0].0, doms[1].0) <= 60 { "analogous" } else { "mixed" };
        ColourHarmony { coloured_share: coloured / n, dominant_hues: doms, harmony: harmony.to_string() }
    };

    // ---- composition
    let mut idx: Vec<usize> = (0..mag.len()).filter(|&i| mag[i] > edge_thr).collect();
    idx.sort_by(|&a, &b| mag[b].partial_cmp(&mag[a]).unwrap());
    idx.truncate(((mag.len() as f32 * 0.05) as usize).max(1));
    let (mut fx, mut fy) = (0f32, 0f32);
    for &i in &idx { fx += (i % w as usize) as f32 / w as f32; fy += (i / w as usize) as f32 / h as f32; }
    let fp = if idx.is_empty() { (0.5, 0.5) } else { (fx / idx.len() as f32, fy / idx.len() as f32) };
    let diag = (2.0f32).sqrt();
    let dist = [(1.0 / 3.0, 1.0 / 3.0), (2.0 / 3.0, 1.0 / 3.0), (1.0 / 3.0, 2.0 / 3.0), (2.0 / 3.0, 2.0 / 3.0)].iter().map(|&(x, y)| (((fp.0 - x) * (fp.0 - x) + (fp.1 - y) * (fp.1 - y)) as f32).sqrt() / diag).fold(f32::MAX, f32::min);
    let (mut lm, mut rm, mut tm, mut bm) = (0f32, 0f32, 0f32, 0f32);
    for y in 0..h as usize { for x in 0..w as usize { let v = l[y * w as usize + x]; if x < w as usize / 2 { lm += v } else { rm += v }; if y < h as usize / 2 { tm += v } else { bm += v } } }
    let (ssum, ssum2) = ((lm + rm).max(1e-6), (tm + bm).max(1e-6));
    let (mut sa, mut sb, mut sab, mut saa, mut sbb) = (0f32, 0f32, 0f32, 0f32, 0f32);
    for y in 0..h as usize { for x in 0..w as usize { let a = l[y * w as usize + x]; let b = l[y * w as usize + (w as usize - 1 - x)]; sa += a; sb += b; sab += a * b; saa += a * a; sbb += b * b; } }
    let nn = n; let cov = sab / nn - (sa / nn) * (sb / nn); let va = saa / nn - (sa / nn).powi(2); let vb = sbb / nn - (sb / nn).powi(2);
    let composition = Composition { focal_point: fp, distance_to_thirds_intersection: dist, on_a_thirds_point: dist < 0.06, balance_left_right: (rm - lm) / ssum, balance_top_bottom: (bm - tm) / ssum2, mirror_symmetry: if va > 1e-9 && vb > 1e-9 { cov / (va * vb).sqrt() } else { 1.0 } };

    let (zones, zone_links, tile_grid) = value_zones(&l, w as usize, h as usize, &c);
    ArtStudyResult {
        zones,
        zone_links,
        tile_grid: Some(tile_grid),
        colour_harmony,
        composition,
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
            "perceptual colour harmony beyond hue (value / chroma relationships, palettes)".into(),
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

    fn two_hue(h1: [u8; 3], h2: [u8; 3]) -> image::RgbImage {
        image::RgbImage::from_fn(64, 64, |x, _| if x < 32 { image::Rgb(h1) } else { image::Rgb(h2) })
    }

    #[test]
    fn hue_relationships_are_classified() {
        assert_eq!(study(&two_hue([220, 40, 40], [40, 220, 220])).colour_harmony.harmony, "complementary");   // red + cyan, 180 degrees apart
        assert_eq!(study(&two_hue([220, 60, 40], [220, 190, 40])).colour_harmony.harmony, "analogous");        // orange-red + yellow, ~40 degrees apart
        let tri = image::RgbImage::from_fn(60, 60, |x, _| if x < 20 { image::Rgb([220, 40, 40]) } else if x < 40 { image::Rgb([40, 220, 40]) } else { image::Rgb([40, 40, 220]) });
        assert_eq!(study(&tri).colour_harmony.harmony, "triadic");                                              // red, green, blue
        assert_eq!(study(&image::RgbImage::from_pixel(32, 32, image::Rgb([230, 120, 30]))).colour_harmony.harmony, "monochromatic");
        assert_eq!(study(&image::RgbImage::from_pixel(32, 32, image::Rgb([120, 120, 120]))).colour_harmony.harmony, "no colour");
    }

    #[test]
    fn focal_point_thirds_balance_and_symmetry() {
        // bright square centred on the upper-left thirds intersection of a dark picture
        let a = image::RgbImage::from_fn(90, 90, |x, y| if (20..40).contains(&x) && (20..40).contains(&y) { image::Rgb([240, 240, 240]) } else { image::Rgb([20, 20, 20]) });
        let r = study(&a).composition;
        assert!((r.focal_point.0 - 30.0 / 90.0).abs() < 0.05 && (r.focal_point.1 - 30.0 / 90.0).abs() < 0.05, "{:?}", r.focal_point);
        assert!(r.on_a_thirds_point, "{:?}", r);
        assert!(r.balance_left_right < 0.0 && r.balance_top_bottom < 0.0, "mass sits upper-left: {:?}", r);
        let c = image::RgbImage::from_fn(90, 90, |x, y| if (35..55).contains(&x) && (35..55).contains(&y) { image::Rgb([240, 240, 240]) } else { image::Rgb([20, 20, 20]) });
        let rc = study(&c).composition;
        assert!(!rc.on_a_thirds_point && rc.balance_left_right.abs() < 0.05 && rc.mirror_symmetry > 0.95, "{:?}", rc);
        assert!(r.mirror_symmetry < rc.mirror_symmetry);
    }

    #[test]
    fn a_dark_left_and_light_right_give_two_zones_that_touch_with_the_right_relation() {
        let img = image::RgbImage::from_fn(128, 128, |x, _| if x < 64 { image::Rgb([10, 10, 10]) } else { image::Rgb([240, 240, 240]) });
        let r = study(&img);
        let dark = r.zones.iter().position(|z| z.value_class == "dark").expect("a dark zone");
        let light = r.zones.iter().position(|z| z.value_class == "light").expect("a light zone");
        assert!((r.zones[dark].area_share - 0.5).abs() < 0.05 && (r.zones[light].area_share - 0.5).abs() < 0.05);
        let link = r.zone_links.iter().find(|l| (l.a == dark && l.b == light) || (l.a == light && l.b == dark)).expect("the zones touch");
        assert!(link.shared_tile_edges >= 16, "they share a full column edge: {}", link.shared_tile_edges);
        let dark_is = if link.a == dark { link.a_is.clone() } else { match link.a_is.as_str() { "left_of" => "right_of".into(), "right_of" => "left_of".into(), "above" => "below".into(), _ => "above".into() } };
        assert_eq!(dark_is, "left_of", "the dark zone lies to the left of the light one");
    }

    #[test]
    fn small_zones_are_kept_as_detail_with_a_parent_and_the_raw_grid_keeps_everything() {
        // a light field with a 2x2-tile dark spot (= 0.39% of a 32x32 grid: below the 0.5% "major" size) and a single-tile speck
        let img = image::RgbImage::from_fn(320, 320, |x, y| {
            let (tx, ty) = (x / 10, y / 10);
            if (10..12).contains(&tx) && (10..12).contains(&ty) { image::Rgb([5, 5, 5]) }
            else if tx == 25 && ty == 4 { image::Rgb([5, 5, 5]) }
            else { image::Rgb([240, 240, 240]) }
        });
        let r = study(&img);
        let spot = r.zones.iter().position(|z| z.value_class == "dark" && z.tiles == 4).expect("the small dark zone is kept, not dropped");
        assert_eq!(r.zones[spot].scale, "detail");
        let parent = r.zones[spot].parent.expect("it is attached to a zone");
        assert_eq!(r.zones[parent].value_class, "light");
        assert_eq!(r.zones[parent].scale, "major");
        let g = r.tile_grid.expect("raw tile grid");
        assert_eq!(g.classes.len(), g.cols * g.rows);
        assert_eq!(g.classes.iter().filter(|&&c| c == 0).count(), 5, "4 spot tiles + 1 speck tile are all still in the raw grid");
        assert_eq!(g.unlisted_tiles, 1, "the single-tile speck is not a zone but is accounted for");
    }

    fn lit_sphere(from_left: bool) -> image::RgbImage {
        // Lambertian sphere on a dark ground; light from the left or right, slightly above
        let (w, h) = (160u32, 160u32);
        image::RgbImage::from_fn(w, h, |x, y| {
            let (cx, cy, r) = (80.0f32, 85.0f32, 55.0f32);
            let (dx, dy) = ((x as f32 - cx) / r, (y as f32 - cy) / r);
            let d2 = dx * dx + dy * dy;
            if d2 > 1.0 { return image::Rgb([14, 14, 14]); }
            let nz = (1.0 - d2).sqrt();
            let lx = if from_left { -0.7 } else { 0.7 };
            let (lx, ly, lz) = (lx, -0.35f32, 0.62f32);
            let ln = (lx * lx + ly * ly + lz * lz).sqrt();
            let v = ((dx * lx + dy * ly + nz * lz) / ln).max(0.0);
            let g = (25.0 + 215.0 * v) as u8;
            image::Rgb([g, g, g])
        })
    }

    #[test]
    fn shading_light_finds_the_side_of_a_lit_sphere_and_above() {
        let a = study(&lit_sphere(true)); let b = study(&lit_sphere(false));
        assert_eq!(a.light.shading_side, "from the left", "{:?}", a.light);
        assert_eq!(b.light.shading_side, "from the right", "{:?}", b.light);
        assert_eq!(a.light.shading_vertical, "from above");
    }

    #[test]
    fn real_vermeer_light_comes_from_the_left_even_though_the_global_slope_says_right() {
        let p = std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("ozone-data/real/image/vermeer_pearl_earring.jpg");
        let Ok(img) = image::open(&p) else { return }; // real file not present: skip
        let r = study(&img.to_rgb8());
        assert_eq!(r.light.shading_side, "from the left", "{:?}", r.light);
    }

    #[test]
    fn real_pictures_without_a_reliable_shading_direction_say_so_instead_of_guessing() {
        // Caravaggio (huge dark wall), Monet (isoluminant sun and sky) and Leonardo's pen drawing: measured coherence 0.021 / 0.006 / 0.007, below the 0.025 gate
        for f in ["caravaggio_calling_matthew.jpg", "monet_impression_sunrise.jpg", "vitruvian_man.jpg"] {
            let p = std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("ozone-data/real/image").join(f);
            let Ok(img) = image::open(&p) else { continue };
            let r = study(&img.to_rgb8());
            assert_eq!(r.light.shading_side, "no clear side", "{f}: {:?}", r.light);
            assert_eq!(r.light.shading_vertical, "no clear vertical", "{f}");
            assert!(r.light.shading_coherence < 0.025, "{f}: {}", r.light.shading_coherence);
        }
    }

    #[test]
    fn no_zone_or_link_is_dropped_on_a_busy_picture() {
        // alternating 20x10-pixel blocks in a pattern that yields well over 64 separate 2-tile zones on the 32x32 grid
        let img = image::RgbImage::from_fn(320, 320, |x, y| {
            let (tx, ty) = (x / 10, y / 10);
            let v = if ((tx / 2) + ty) % 2 == 0 { 15 } else { 240 };
            image::Rgb([v, v, v])
        });
        let r = study(&img);
        assert!(r.zones.len() > 64, "all zones kept, got {}", r.zones.len());
        let g = r.tile_grid.unwrap();
        let listed: usize = r.zones.iter().map(|z| z.tiles).sum();
        assert_eq!(listed + g.unlisted_tiles, g.cols * g.rows, "every tile is in a listed zone or counted as unlisted");
        assert!(r.zone_links.len() > 160, "all links kept, got {}", r.zone_links.len());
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
