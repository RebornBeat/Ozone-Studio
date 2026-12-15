//! NATIVE OSM XML READER (written 2026-11-27; EDITED; compiles and unit tests pass, 2026-12-14). OpenStreetMap XML (`<osm>`: `<node id lat lon>` with `<tag k v>`,
//! `<way>` with `<nd ref>` + tags, `<relation>` with `<member type ref role>` + tags) → the GeoJSON FeatureCollection shape the engine maps.
//!   * a TAGGED node → Point (untagged nodes are way vertices; they are counted, not features);
//!   * a way → LineString, or Polygon when it is CLOSED (first ref = last ref, ≥ 4 refs) and AREA-tagged — the OSM area convention (RULE, stated):
//!     `area=yes`, or one of building / landuse / leisure / amenity / place / man_made / shop / tourism / water / natural (except coastline,
//!     cliff, ridge, tree_row, arete) / waterway=riverbank, and not `area=no`;
//!   * a `type=multipolygon` (or `type=boundary`) relation → Polygon / MultiPolygon: member ways are joined end-to-end into rings by role
//!     (outer / inner); each inner ring goes to the outer ring containing its first vertex; rings that do not close are REPORTED, not forced;
//!   * other relations → a feature with no geometry and its member list (nothing dropped).
//! A way whose referenced nodes are not in the file (common in extracts) keeps its tags, has no geometry and states why — partial geometry is
//! never drawn. PBF (protobuf) is NOT read here (stated).
use serde_json::{json, Value};
use std::collections::HashMap;

use crate::xml as xml_osm;

fn tags(e: &xml_osm::El) -> serde_json::Map<String, Value> { e.all("tag").filter_map(|t| Some((t.attr("k")?.to_string(), json!(t.attr("v")?)))).collect() }

fn is_area(t: &serde_json::Map<String, Value>) -> bool {
    let g = |k: &str| t.get(k).and_then(|v| v.as_str());
    if g("area") == Some("no") { return false; }
    if g("area") == Some("yes") { return true; }
    if ["building", "landuse", "leisure", "amenity", "place", "man_made", "shop", "tourism", "water"].iter().any(|k| t.contains_key(*k)) { return true; }
    if let Some(n) = g("natural") { return !matches!(n, "coastline" | "cliff" | "ridge" | "tree_row" | "arete"); }
    g("waterway") == Some("riverbank")
}

fn in_ring(p: &[f64; 2], r: &[[f64; 2]]) -> bool {
    let mut c = false; let n = r.len(); let mut j = n.wrapping_sub(1);
    for i in 0..n { let (a, b) = (r[i], r[j]); if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] { c = !c; } j = i; }
    c
}

/// join way coordinate lists end-to-end into closed rings; returns (rings, leftover open chains)
fn join_rings(mut parts: Vec<Vec<[f64; 2]>>) -> (Vec<Vec<[f64; 2]>>, usize) {
    let mut rings = Vec::new(); let mut open = 0usize;
    while let Some(mut cur) = parts.pop() {
        loop {
            if cur.len() >= 4 && cur.first() == cur.last() { rings.push(cur); break; }
            let end = *cur.last().unwrap();
            match parts.iter().position(|p| p.first() == Some(&end) || p.last() == Some(&end)) {
                Some(k) => { let mut nx = parts.swap_remove(k); if nx.first() != Some(&end) { nx.reverse(); } cur.extend(nx.into_iter().skip(1)); }
                None => { open += 1; break; }
            }
        }
    }
    (rings, open)
}

pub fn read_osm_xml(path: &str) -> Result<Value, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let root = xml_osm::parse_xml(&text).map_err(|e| format!("{path}: {e}"))?;
    if root.name != "osm" { return Err(format!("{path}: not OSM XML (root is <{}>)", root.name)); }
    let mut coord: HashMap<String, [f64; 2]> = HashMap::new(); let mut feats = Vec::new(); let mut untagged = 0usize;
    for n in root.all("node") {
        let (Some(id), Some(lat), Some(lon)) = (n.attr("id"), n.attr("lat").and_then(|v| v.parse::<f64>().ok()), n.attr("lon").and_then(|v| v.parse::<f64>().ok())) else { continue };
        coord.insert(id.to_string(), [lon, lat]);
        let t = tags(n);
        if t.is_empty() { untagged += 1; } else { feats.push(json!({"type": "Feature", "id": format!("node/{id}"), "geometry": {"type": "Point", "coordinates": [lon, lat]}, "properties": t})); }
    }
    let mut way_coords: HashMap<String, Vec<[f64; 2]>> = HashMap::new(); let mut missing_ways = 0usize;
    for w in root.all("way") {
        let Some(id) = w.attr("id") else { continue };
        let refs: Vec<&str> = w.all("nd").filter_map(|n| n.attr("ref")).collect();
        let pts: Vec<Option<[f64; 2]>> = refs.iter().map(|r| coord.get(*r).copied()).collect();
        let t = tags(w);
        if pts.iter().any(|p| p.is_none()) {
            missing_ways += 1;
            feats.push(json!({"type": "Feature", "id": format!("way/{id}"), "geometry": Value::Null, "properties": t, "geometry_absent": format!("{} of {} referenced nodes are not in this file", pts.iter().filter(|p| p.is_none()).count(), pts.len())}));
            continue;
        }
        let c: Vec<[f64; 2]> = pts.into_iter().flatten().collect();
        way_coords.insert(id.to_string(), c.clone());
        if t.is_empty() { continue; }   // an untagged way is relation geometry (used below), not a feature of its own
        if c.len() < 2 { feats.push(json!({"type": "Feature", "id": format!("way/{id}"), "geometry": Value::Null, "properties": t, "geometry_absent": format!("a way needs at least two nodes to be a line; this one lists {}", c.len())})); continue; }
        let closed = c.len() >= 4 && c.first() == c.last();
        let g = if closed && is_area(&t) { json!({"type": "Polygon", "coordinates": [c]}) } else { json!({"type": "LineString", "coordinates": c}) };
        feats.push(json!({"type": "Feature", "id": format!("way/{id}"), "geometry": g, "properties": t}));
    }
    let mut notes = Vec::new();
    for r in root.all("relation") {
        let Some(id) = r.attr("id") else { continue };
        let t = tags(r);
        let members: Vec<Value> = r.all("member").map(|m| json!({"type": m.attr("type"), "ref": m.attr("ref"), "role": m.attr("role")})).collect();
        let kind = t.get("type").and_then(|v| v.as_str()).unwrap_or("");
        if kind == "multipolygon" || kind == "boundary" {
            let by_role = |role: &str| -> (Vec<Vec<[f64; 2]>>, usize) {
                let mut parts = Vec::new(); let mut miss = 0;
                // an empty role counts as outer (common in older data)
                for m in r.all("member").filter(|m| m.attr("type") == Some("way") && { let ro = m.attr("role").unwrap_or("").trim(); (if ro.is_empty() { "outer" } else { ro }) == role }) {
                    match m.attr("ref").and_then(|x| way_coords.get(x)) { Some(c) => parts.push(c.clone()), None => miss += 1 }
                }
                (parts, miss)
            };
            let ((op, om), (ip, im)) = (by_role("outer"), by_role("inner"));
            let ((outers, oo), (inners, io)) = (join_rings(op), join_rings(ip));
            if om + im + oo + io > 0 { notes.push(format!("relation/{id}: {} member ways not in the file, {} rings did not close — geometry built from what closes", om + im, oo + io)); }
            if outers.is_empty() {
                feats.push(json!({"type": "Feature", "id": format!("relation/{id}"), "geometry": Value::Null, "properties": t, "members": members, "geometry_absent": "no closed outer ring"}));
                continue;
            }
            let mut polys: Vec<Vec<Vec<[f64; 2]>>> = outers.into_iter().map(|o| vec![o]).collect();
            for inn in inners { match polys.iter().position(|p| inn.first().map_or(false, |q| in_ring(q, &p[0]))) { Some(k) => polys[k].push(inn), None => { notes.push(format!("relation/{id}: an inner ring lies in no outer ring — kept as its own polygon")); polys.push(vec![inn]); } } }
            let g = if polys.len() == 1 { json!({"type": "Polygon", "coordinates": polys[0]}) } else { json!({"type": "MultiPolygon", "coordinates": polys}) };
            feats.push(json!({"type": "Feature", "id": format!("relation/{id}"), "geometry": g, "properties": t, "members": members}));
        } else {
            feats.push(json!({"type": "Feature", "id": format!("relation/{id}"), "geometry": Value::Null, "properties": t, "members": members, "geometry_absent": format!("relation type '{kind}' carries membership, not a geometry of its own")}));
        }
    }
    Ok(json!({"type": "FeatureCollection", "features": feats, "untagged_nodes": untagged, "ways_with_missing_nodes": missing_ways, "notes": notes,
        "rules": "area = closed way with an area tag (OSM convention, listed in osm.rs); multipolygon rings joined end-to-end by role"}))
}
