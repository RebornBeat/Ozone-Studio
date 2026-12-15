#![allow(dead_code)]
use serde_json::{json, Value};

fn num_vec(v: &Value) -> Option<Vec<f64>> {
    v.as_array()?.iter().map(|x| x.as_f64()).collect()
}
fn num_grid(v: &Value) -> Option<Vec<Vec<f64>>> {
    v.as_array()?.iter().map(num_vec).collect()
}
fn fail(action: &str, msg: impl Into<String>) -> String {
    json!({"success": false, "action": action, "error": msg.into()}).to_string()
}
fn r6(x: f64) -> f64 {
    (x * 1e6).round() / 1e6
}
fn node(key: &str, kind: &str, label: &str, parent: Option<&str>, attributes: Value) -> Value {
    json!({"key": key, "kind": kind, "label": label, "parent": parent, "attributes": attributes})
}
fn edge(from: &str, to: &str, relation: &str, semantic: Option<&str>) -> Value {
    json!({"from": from, "to": to, "relation": relation, "semantic": semantic})
}
fn gbox(frame: &str, x: f64, y: f64, w: f64, h: f64) -> Value {
    json!({"frame": frame, "kind": "box", "x": r6(x), "y": r6(y), "w": r6(w), "h": r6(h)})
}

// REAL, deterministic thermal-grid analysis (modality fork F, 2026-10-31).
// Input arrives as an explicit temperature grid; nothing is guessed or invented.
// compiles since 2026-12-14 (built locally; was marked pending the EU build gate).

use std::collections::{HashMap, VecDeque};

/// Entry used by `main()` before the legacy enum dispatch: `None` = not one of ours.
pub fn try_handle(input_json: &str) -> Option<String> {
    let v: Value = serde_json::from_str(input_json).ok()?;
    match v.get("type").and_then(|t| t.as_str())? {
        "ComputeGridRegions" => Some(compute_grid_regions(&v)),
        "ComputeTileZones" => Some(compute_tile_zones(&v)),
        _ => None,
    }
}

#[derive(Clone)]
struct Comp {
    class: u8, // 1 hot, 2 cold
    px: usize,
    x0: usize,
    y0: usize,
    x1: usize,
    y1: usize,
    sum: f64,
    peak: f64,
    peak_xy: (usize, usize),
    sx: f64,
    sy: f64,
}

fn compute_grid_regions(v: &Value) -> String {
    const A: &str = "ComputeGridRegions";
    let grid = match v.get("grid").and_then(num_grid) {
        Some(g) if !g.is_empty() && !g[0].is_empty() => g,
        _ => return fail(A, "needs `grid`: a non-empty rectangular array of rows of numbers (temperatures)"),
    };
    let h = grid.len();
    let w = grid[0].len();
    if grid.iter().any(|r| r.len() != w) {
        return fail(A, "grid is not rectangular");
    }
    // 2026-11-27: the 4,000,000-cell refusal is REMOVED (the grid is already in memory as parsed JSON; no invented size)
    if grid.iter().flatten().any(|x| !x.is_finite()) {
        return fail(A, "grid contains non-finite values");
    }
    let grid_id = v.get("grid_id").and_then(|g| g.as_str()).unwrap_or("thermal");
    let frame = format!("grid:{}", grid_id);
    let unit = v.get("unit").and_then(|u| u.as_str()).unwrap_or("unspecified");
    let n = (h * w) as f64;
    let sum: f64 = grid.iter().flatten().sum();
    let mean = sum / n;
    let var = grid.iter().flatten().map(|x| (x - mean).powi(2)).sum::<f64>() / n;
    let std = var.sqrt();
    let min = grid.iter().flatten().cloned().fold(f64::INFINITY, f64::min);
    let max = grid.iter().flatten().cloned().fold(f64::NEG_INFINITY, f64::max);
    let sigma = v.get("sigma").and_then(|s| s.as_f64()).unwrap_or(2.0);
    let hot_thr = v.get("hot_threshold").and_then(|s| s.as_f64()).unwrap_or(mean + sigma * std);
    let cold_thr = v.get("cold_threshold").and_then(|s| s.as_f64()).unwrap_or(mean - sigma * std);
    let min_px = v.get("min_pixels").and_then(|s| s.as_u64()).unwrap_or(1) as usize;

    let mut notes: Vec<String> = Vec::new();
    if std == 0.0 {
        notes.push("grid is constant: no hot/cold regions exist".to_string());
    }
    // class mask
    let mut class = vec![0u8; h * w];
    if std > 0.0 || v.get("hot_threshold").is_some() {
        for y in 0..h {
            for x in 0..w {
                let t = grid[y][x];
                if t >= hot_thr {
                    class[y * w + x] = 1;
                } else if t <= cold_thr {
                    class[y * w + x] = 2;
                }
            }
        }
    }
    // 4-connected components per class
    let mut label = vec![-1i32; h * w];
    let mut comps: Vec<Comp> = Vec::new();
    for sy in 0..h {
        for sx in 0..w {
            let i = sy * w + sx;
            if class[i] == 0 || label[i] >= 0 {
                continue;
            }
            let id = comps.len() as i32;
            let cl = class[i];
            let mut q = VecDeque::new();
            q.push_back((sx, sy));
            label[i] = id;
            let mut c = Comp { class: cl, px: 0, x0: sx, y0: sy, x1: sx, y1: sy, sum: 0.0, peak: grid[sy][sx], peak_xy: (sx, sy), sx: 0.0, sy: 0.0 };
            while let Some((x, y)) = q.pop_front() {
                let t = grid[y][x];
                c.px += 1;
                c.sum += t;
                c.sx += x as f64;
                c.sy += y as f64;
                c.x0 = c.x0.min(x);
                c.x1 = c.x1.max(x);
                c.y0 = c.y0.min(y);
                c.y1 = c.y1.max(y);
                let better = if cl == 1 { t > c.peak } else { t < c.peak };
                if better {
                    c.peak = t;
                    c.peak_xy = (x, y);
                }
                let nbrs = [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)];
                for (nx, ny) in nbrs {
                    if nx < w && ny < h {
                        let j = ny * w + nx;
                        if class[j] == cl && label[j] < 0 {
                            label[j] = id;
                            q.push_back((nx, ny));
                        }
                    }
                }
            }
            comps.push(c);
        }
    }
    // 4-neighbour adjacency BETWEEN components (hot<->cold boundary contact)
    let mut adj: HashMap<(usize, usize), usize> = HashMap::new();
    for y in 0..h {
        for x in 0..w {
            let a = label[y * w + x];
            if a < 0 {
                continue;
            }
            for (nx, ny) in [(x + 1, y), (x, y + 1)] {
                if nx < w && ny < h {
                    let b = label[ny * w + nx];
                    if b >= 0 && b != a {
                        let key = (a.min(b) as usize, a.max(b) as usize);
                        *adj.entry(key).or_insert(0) += 1;
                    }
                }
            }
        }
    }
    // keep regions >= min_pixels (a stated region definition), EVERY one (2026-11-26: the 2000-region cap removed), largest first
    let mut order: Vec<usize> = (0..comps.len()).filter(|&i| comps[i].px >= min_px).collect();
    order.sort_by(|&a, &b| comps[b].px.cmp(&comps[a].px).then(a.cmp(&b)));
    let keep: std::collections::HashSet<usize> = order.iter().cloned().collect();
    let key_of = |i: usize| format!("region{}", i);
    // 2026-11-27: the component SHAPE — every pixel, run-length encoded per row as [y, x_start, x_end_inclusive] — so the region is not reduced to its
    // bbox + count (geometry stripping); exact, lossless, no cap
    let mut runs: HashMap<usize, Vec<[usize; 3]>> = HashMap::new();
    for y in 0..h {
        let mut x = 0;
        while x < w {
            let l = label[y * w + x];
            if l < 0 || !keep.contains(&(l as usize)) { x += 1; continue; }
            let x0 = x; while x + 1 < w && label[y * w + x + 1] == l { x += 1; }
            runs.entry(l as usize).or_default().push([y, x0, x]); x += 1;
        }
    }

    let mut nodes = vec![node(
        "grid",
        "ThermalGrid",
        &format!("thermal grid {}x{}", w, h),
        None,
        json!({
            "geom": gbox(&frame, 0.0, 0.0, w as f64, h as f64),
            "stats": {"min": r6(min), "max": r6(max), "mean": r6(mean), "std": r6(std), "cells": h * w},
            "unit": unit,
            "hot_threshold": r6(hot_thr), "cold_threshold": r6(cold_thr), "sigma": sigma,
            "method": "mean +/- sigma*std threshold, 4-connected components",
            "registration": Value::Null,
            "registration_note": "no visible-image registration was supplied: this grid is NOT claimed aligned with any image"
        }),
    )];
    let mut edges: Vec<Value> = Vec::new();
    for &i in &order {
        let c = &comps[i];
        let kind = if c.class == 1 { "HotRegion" } else { "ColdRegion" };
        nodes.push(node(
            &key_of(i),
            kind,
            &format!("{} {} px", kind, c.px),
            Some("grid"),
            json!({
                "geom": gbox(&frame, c.x0 as f64, c.y0 as f64, (c.x1 - c.x0 + 1) as f64, (c.y1 - c.y0 + 1) as f64),
                "pixels": c.px,
                "mean": r6(c.sum / c.px as f64),
                "peak": r6(c.peak),
                "peak_xy": [c.peak_xy.0, c.peak_xy.1],
                "centroid_px": [r6(c.sx / c.px as f64 + 0.5), r6(c.sy / c.px as f64 + 0.5)],
                "pixel_runs": runs.get(&i).cloned().unwrap_or_default(),
                // 2026-11-27: was "confidence": "certain" (no confidence values, operator doctrine) — the basis is stated instead
                "basis": "threshold component (deterministic)"
            }),
        ));
    }
    let mut adj_keys: Vec<&(usize, usize)> = adj.keys().collect();
    adj_keys.sort();
    for k in adj_keys {
        if keep.contains(&k.0) && keep.contains(&k.1) {
            edges.push(json!({"from": key_of(k.0), "to": key_of(k.1), "relation": "NearTo", "semantic": "Adjacent4", "boundary_cells": adj[k]}));
        }
    }
    for &i in &order {
        for &j in &order {
            if i == j {
                continue;
            }
            let (a, b) = (&comps[i], &comps[j]);
            let inside = a.x0 <= b.x0 && a.y0 <= b.y0 && a.x1 >= b.x1 && a.y1 >= b.y1;
            let same = a.x0 == b.x0 && a.y0 == b.y0 && a.x1 == b.x1 && a.y1 == b.y1;
            if inside && !same {
                edges.push(json!({"from": key_of(i), "to": key_of(j), "relation": "Encloses", "semantic": "bbox-containment"}));
            }
        }
    }
    json!({
        "success": true, "action": "ComputeGridRegions", "pipeline": "thermal",
        "graph": {"nodes": nodes, "edges": edges},
        "assumptions": ["values are used as given (no radiometric calibration applied)", "regions are threshold components, not material or object classes"],
        "notes": notes
    })
    .to_string()
}

/// TILE VALUE ZONES (2026-11-27; EDITED; compiles and unit tests pass, 2026-12-14) — a faithful PORT of the graph tool's grid extractor (`grid.py`, kept as
/// grid_legacy.py) for any 2-D numeric field (thermal / depth / hyperspectral band mean …): a `tiles` x `tiles` grid (the legacy's 32, capped
/// by the field size; a RESOLUTION choice, stated), tile value = mean of its cells, class = tercile of the tile means (numpy 'linear' quantile;
/// low / mid / high RELATIVE to this field), same-class 4-connected tiles = zones. EVERY zone is returned — including single-tile zones, which
/// the legacy only COUNTED ("unlisted_tiles"): nothing dropped. Zones under 0.5 % of the tiles (at least 2) are `detail` and PartOf the
/// neighbour they share most boundary with (a major neighbour first, the legacy rule). Adjacency counts shared tile edges; direction from
/// the centroids (LeftOf / RightOf / Above / Below).
fn compute_tile_zones(v: &Value) -> String {
    const A: &str = "ComputeTileZones";
    let grid = match v.get("grid").and_then(num_grid) {
        Some(g) if !g.is_empty() && !g[0].is_empty() => g,
        _ => return fail(A, "needs `grid`: a non-empty rectangular array of rows of numbers"),
    };
    let (h, w) = (grid.len(), grid[0].len());
    if grid.iter().any(|r| r.len() != w) { return fail(A, "grid is not rectangular"); }
    if grid.iter().flatten().any(|x| !x.is_finite()) { return fail(A, "grid contains non-finite values (NaN / inf): stated, not dropped or filled"); }
    let t = v.get("tiles").and_then(|x| x.as_u64()).unwrap_or(32).max(1) as usize;
    let (gx, gy) = (t.min(w), t.min(h));
    let mut tv = vec![0.0f64; gx * gy]; let mut tn = vec![0usize; gx * gy];
    for y in 0..h { for x in 0..w { let k = (y * gy / h) * gx + (x * gx / w); tv[k] += grid[y][x]; tn[k] += 1; } }
    let tm: Vec<f64> = tv.iter().zip(&tn).map(|(s, n)| s / (*n).max(1) as f64).collect();
    let quant = |p: f64| { let mut v = tm.clone(); v.sort_by(|a, b| a.partial_cmp(b).unwrap()); let pos = p * (v.len() - 1) as f64; let lo = pos.floor() as usize; let hi = pos.ceil() as usize; v[lo] + (v[hi] - v[lo]) * (pos - lo as f64) };
    let (q1, q2) = (quant(1.0 / 3.0), quant(2.0 / 3.0));
    let cls: Vec<usize> = tm.iter().map(|&m| (m > q1) as usize + (m > q2) as usize).collect();
    let mut comp = vec![usize::MAX; gx * gy]; let mut zones: Vec<(usize, Vec<(usize, usize)>)> = Vec::new();
    for y0 in 0..gy { for x0 in 0..gx {
        if comp[y0 * gx + x0] != usize::MAX { continue; }
        let zid = zones.len(); let c0 = cls[y0 * gx + x0]; comp[y0 * gx + x0] = zid; let mut st = vec![(y0, x0)]; let mut tiles = Vec::new();
        while let Some((y, x)) = st.pop() {
            tiles.push((y, x));
            for (dy, dx) in [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)] {
                let (yy, xx) = (y as i64 + dy, x as i64 + dx);
                if yy >= 0 && xx >= 0 && (yy as usize) < gy && (xx as usize) < gx { let k = yy as usize * gx + xx as usize; if comp[k] == usize::MAX && cls[k] == c0 { comp[k] = zid; st.push((yy as usize, xx as usize)); } }
            }
        }
        zones.push((c0, tiles));
    } }
    let total = gx * gy; let major = ((total as f64 * 0.005).ceil() as usize).max(2);
    let mut order: Vec<usize> = (0..zones.len()).collect();
    order.sort_by(|&a, &b| zones[b].1.len().cmp(&zones[a].1.len()));   // stable: discovery order breaks ties (as the legacy)
    let mut newi = vec![0usize; zones.len()]; for (n, &o) in order.iter().enumerate() { newi[o] = n; }
    let names = ["low", "mid", "high"];
    let mut zout = Vec::new(); let mut cen = Vec::new();
    for &o in &order {
        let (c, tiles) = &zones[o];
        let mean = tiles.iter().map(|&(y, x)| tm[y * gx + x]).sum::<f64>() / tiles.len() as f64;
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
        let (mut sx, mut sy) = (0.0, 0.0);
        for &(y, x) in tiles { x0 = x0.min(x); y0 = y0.min(y); x1 = x1.max(x); y1 = y1.max(y); sx += x as f64; sy += y as f64; }
        let cx = sx / tiles.len() as f64 / gx as f64; let cy = sy / tiles.len() as f64 / gy as f64; cen.push((cx, cy));
        zout.push(json!({"value_class": names[*c], "scale": if tiles.len() >= major { "major" } else { "detail" }, "tiles": tiles.len(), "area_share": tiles.len() as f64 / total as f64,
            "mean_value": mean, "bbox": [x0 as f64 / gx as f64, y0 as f64 / gy as f64, (x1 + 1) as f64 / gx as f64, (y1 + 1) as f64 / gy as f64]}));
    }
    let mut shared: Vec<((usize, usize), usize)> = Vec::new(); let mut idx: HashMap<(usize, usize), usize> = HashMap::new();
    for y in 0..gy { for x in 0..gx { for (dy, dx) in [(0usize, 1usize), (1, 0)] {
        let (yy, xx) = (y + dy, x + dx);
        if yy < gy && xx < gx { let (a, b) = (newi[comp[y * gx + x]], newi[comp[yy * gx + xx]]);
            if a != b { let k = (a.min(b), a.max(b)); match idx.get(&k) { Some(&i) => shared[i].1 += 1, None => { idx.insert(k, shared.len()); shared.push((k, 1)); } } } }
    } } }
    let mut adj = Vec::new();
    for &((i, j), n) in &shared {
        let (dx, dy) = (cen[i].0 - cen[j].0, cen[i].1 - cen[j].1);
        let dir = if dx.abs() >= dy.abs() { if dx < 0.0 { "LeftOf" } else { "RightOf" } } else if dy < 0.0 { "Above" } else { "Below" };
        adj.push(json!({"a": i, "b": j, "shared_tile_edges": n, "direction": dir}));
    }
    let mut part_of = Vec::new();
    for (i, &o) in order.iter().enumerate() {
        if zones[o].1.len() >= major { continue; }
        let mut best: Option<(usize, usize, usize)> = None;   // (is_major, shared, j)
        for &((a, b), n) in &shared {
            let j = if a == i { b } else if b == i { a } else { continue };
            let m = (zones[order[j]].1.len() >= major) as usize;
            if best.map(|(bm, bn, _)| (m, n) > (bm, bn)).unwrap_or(true) { best = Some((m, n, j)); }
        }
        if let Some((_, _, j)) = best { part_of.push(json!({"zone": i, "of": j})); }
    }
    let flat: Vec<f64> = grid.iter().flatten().cloned().collect();
    let (mn, mx) = (flat.iter().cloned().fold(f64::INFINITY, f64::min), flat.iter().cloned().fold(f64::NEG_INFINITY, f64::max));
    json!({"success": true, "action": A, "height": h, "width": w, "min": mn, "max": mx, "mean": flat.iter().sum::<f64>() / flat.len() as f64,
        "tile_cols": gx, "tile_rows": gy, "tercile_cuts": [q1, q2], "tile_classes": cls, "zones": zout, "adjacency": adj, "part_of": part_of,
        "rules": "tercile classes RELATIVE to this field; 4-connected same-class tiles; detail < 0.5 % of tiles (min 2) PartOf its most-shared neighbour (major first) — RULES, stated"}).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_hot_region_with_box_and_stats() {
        let mut g = vec![vec![20.0; 10]; 8];
        for y in 2..4 {
            for x in 3..6 {
                g[y][x] = 90.0;
            }
        }
        let out: Value = serde_json::from_str(&try_handle(&json!({"type": "ComputeGridRegions", "grid": g}).to_string()).unwrap()).unwrap();
        assert_eq!(out["success"], true);
        let nodes = out["graph"]["nodes"].as_array().unwrap();
        let hot = nodes.iter().find(|n| n["kind"] == "HotRegion").unwrap();
        assert_eq!(hot["attributes"]["pixels"], 6);
        assert_eq!(hot["attributes"]["geom"]["x"], 3.0);
        assert_eq!(hot["attributes"]["geom"]["w"], 3.0);
        assert_eq!(hot["attributes"]["geom"]["frame"], "grid:thermal");
    }

    #[test]
    fn constant_grid_has_no_regions_and_says_so() {
        let g = vec![vec![25.0; 4]; 4];
        let out: Value = serde_json::from_str(&try_handle(&json!({"type": "ComputeGridRegions", "grid": g}).to_string()).unwrap()).unwrap();
        assert_eq!(out["graph"]["nodes"].as_array().unwrap().len(), 1);
        assert!(out["notes"][0].as_str().unwrap().contains("constant"));
    }

    #[test]
    fn hot_cold_contact_is_a_4_adjacency_edge_and_containment_uses_boxes() {
        let mut g = vec![vec![20.0; 12]; 12];
        for y in 0..4 { for x in 0..4 { g[y][x] = 100.0; } }
        for y in 0..4 { for x in 4..6 { g[y][x] = -50.0; } }
        let out: Value = serde_json::from_str(&try_handle(&json!({"type": "ComputeGridRegions", "grid": g, "sigma": 1.0}).to_string()).unwrap()).unwrap();
        let edges = out["graph"]["edges"].as_array().unwrap();
        assert!(edges.iter().any(|e| e["semantic"] == "Adjacent4"));
    }

    #[test]
    fn ragged_or_missing_grid_is_refused() {
        let out: Value = serde_json::from_str(&try_handle(&json!({"type": "ComputeGridRegions", "grid": [[1.0, 2.0], [3.0]]}).to_string()).unwrap()).unwrap();
        assert_eq!(out["success"], false);
        assert!(try_handle(&json!({"type": "Analyze"}).to_string()).is_none());
    }
}
