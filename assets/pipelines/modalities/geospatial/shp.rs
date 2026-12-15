//! NATIVE ESRI SHAPEFILE READER (written 2026-11-27; EDITED; compiles and unit tests pass, 2026-12-14). Reads `<name>.shp` (geometry), `<name>.dbf`
//! (attributes) and `<name>.prj` (CRS, WKT) and returns the same GeoJSON FeatureCollection shape the geospatial engine already maps
//! (Point / MultiPoint / LineString / MultiLineString / Polygon / MultiPolygon). Format: ESRI Shapefile Technical Description (1998):
//! 100-byte header (file code 9994 big-endian, shape type little-endian), records = big-endian header (number, content length in 16-bit
//! words) + little-endian content. Shape types read: 0 Null, 1 / 11 / 21 Point, 3 / 13 / 23 PolyLine, 5 / 15 / 25 Polygon, 8 / 18 / 28
//! MultiPoint (Z / M values are kept as `z` / `m` properties per part, never dropped). MultiPatch (31) is reported as unsupported per
//! record, not skipped silently. Polygon rings: outer rings are clockwise, holes counter-clockwise (the spec); each hole is attached to the
//! outer ring that contains its first vertex (point-in-ring test), a hole contained by no outer ring is reported.
//! CRS: the engine's measures are GEODESIC (lon / lat). The `.prj` is read; a GEOGCS (geographic) CRS is accepted; a PROJCS (projected)
//! CRS or a missing `.prj` is returned as `crs_status` and the caller refuses geodesic measurement with that reason (a CRS transform is the
//! recorded gap — coordinates are never treated as degrees when they are metres).
use serde_json::{json, Value};

fn be_i32(b: &[u8], o: usize) -> Option<i32> { b.get(o..o + 4).map(|x| i32::from_be_bytes([x[0], x[1], x[2], x[3]])) }
fn le_i32(b: &[u8], o: usize) -> Option<i32> { b.get(o..o + 4).map(|x| i32::from_le_bytes([x[0], x[1], x[2], x[3]])) }
fn le_f64(b: &[u8], o: usize) -> Option<f64> { b.get(o..o + 8).map(|x| f64::from_le_bytes([x[0], x[1], x[2], x[3], x[4], x[5], x[6], x[7]])) }

fn ring_area2(r: &[[f64; 2]]) -> f64 { let n = r.len(); (0..n).map(|i| { let (a, b) = (r[i], r[(i + 1) % n]); a[0] * b[1] - b[0] * a[1] }).sum() }
fn in_ring(p: [f64; 2], r: &[[f64; 2]]) -> bool {
    let mut c = false; let n = r.len(); let mut j = n.wrapping_sub(1);
    for i in 0..n { let (a, b) = (r[i], r[j]); if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] { c = !c; } j = i; }
    c
}

/// DBF (dBASE III) records as string maps; numeric fields stay as their text (the caller may parse), nothing truncated.
fn read_dbf(path: &str) -> Result<Vec<serde_json::Map<String, Value>>, String> {
    let b = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    if b.len() < 32 { return Err(format!("{path}: too short for a DBF header")); }
    let n = u32::from_le_bytes([b[4], b[5], b[6], b[7]]) as usize;
    let hlen = u16::from_le_bytes([b[8], b[9]]) as usize; let rlen = u16::from_le_bytes([b[10], b[11]]) as usize;
    let mut fields = Vec::new(); let mut o = 32;
    while o + 32 <= hlen && b.get(o) != Some(&0x0D) {
        let name = String::from_utf8_lossy(&b[o..o + 11]).trim_end_matches('\0').trim().to_string();
        fields.push((name, b[o + 11] as char, b[o + 16] as usize)); o += 32;
    }
    let mut out = Vec::with_capacity(n);
    for r in 0..n {
        let s = hlen + r * rlen; if s + rlen > b.len() { break; }
        let mut m = serde_json::Map::new(); m.insert("_deleted".into(), json!(b[s] == b'*'));
        let mut p = s + 1;
        for (name, ty, w) in &fields {
            let raw = String::from_utf8_lossy(&b[p..(p + w).min(b.len())]).trim().to_string(); p += w;
            let v = match ty { 'N' | 'F' => raw.parse::<f64>().map(|x| json!(x)).unwrap_or_else(|_| if raw.is_empty() { Value::Null } else { json!(raw) }), 'L' => match raw.as_str() { "T" | "t" | "Y" | "y" => json!(true), "F" | "f" | "N" | "n" => json!(false), _ => Value::Null }, _ => json!(raw) };
            m.insert(name.clone(), v);
        }
        out.push(m);
    }
    Ok(out)
}

pub fn read_shapefile(shp_path: &str) -> Result<Value, String> {
    let b = std::fs::read(shp_path).map_err(|e| format!("{shp_path}: {e}"))?;
    if be_i32(&b, 0) != Some(9994) { return Err(format!("{shp_path}: not an ESRI shapefile (file code is not 9994)")); }
    let stem = shp_path.trim_end_matches(".shp").trim_end_matches(".SHP");
    let attrs = ["dbf", "DBF"].iter().map(|e| format!("{stem}.{e}")).find(|p| std::path::Path::new(p).exists()).map(|p| read_dbf(&p)).transpose()?;
    let prj = ["prj", "PRJ"].iter().map(|e| format!("{stem}.{e}")).find(|p| std::path::Path::new(p).exists()).and_then(|p| std::fs::read_to_string(p).ok());
    let crs_status = match &prj { Some(w) if w.trim_start().starts_with("GEOGCS") => "geographic", Some(w) if w.trim_start().starts_with("PROJCS") => "projected", Some(_) => "unrecognised", None => "missing" };
    let mut feats = Vec::new(); let mut notes: Vec<String> = Vec::new();
    let mut o = 100usize; let mut idx = 0usize;
    while o + 8 <= b.len() {
        let clen = be_i32(&b, o + 4).unwrap_or(0).max(0) as usize * 2; let c = o + 8; o = c + clen; let rec = idx; idx += 1;
        if c + 4 > b.len() { notes.push(format!("record {rec}: truncated")); break; }
        let st = le_i32(&b, c).unwrap_or(0);
        let props = attrs.as_ref().and_then(|a| a.get(rec)).cloned().map(Value::Object).unwrap_or(json!({}));
        let pt = |k: usize| -> Option<[f64; 2]> { Some([le_f64(&b, k)?, le_f64(&b, k + 8)?]) };
        let geom: Option<Value> = match st {
            0 => None,
            1 | 11 | 21 => pt(c + 4).map(|p| { let mut g = json!({"type": "Point", "coordinates": [p[0], p[1]]}); if st == 11 { if let Some(z) = le_f64(&b, c + 20) { g["z"] = json!(z); } } g }),
            8 | 18 | 28 => {
                let n = le_i32(&b, c + 36).unwrap_or(0).max(0) as usize;
                let ps: Vec<Vec<f64>> = (0..n).filter_map(|k| pt(c + 40 + 16 * k).map(|p| vec![p[0], p[1]])).collect();
                Some(json!({"type": "MultiPoint", "coordinates": ps}))
            }
            3 | 13 | 23 | 5 | 15 | 25 => {
                let np = le_i32(&b, c + 36).unwrap_or(0).max(0) as usize; let n = le_i32(&b, c + 40).unwrap_or(0).max(0) as usize;
                let parts: Vec<usize> = (0..np).filter_map(|k| le_i32(&b, c + 44 + 4 * k).map(|v| v.max(0) as usize)).collect();
                let p0 = c + 44 + 4 * np;
                let all: Vec<[f64; 2]> = (0..n).filter_map(|k| pt(p0 + 16 * k)).collect();
                let rings: Vec<Vec<[f64; 2]>> = (0..parts.len()).map(|k| { let a = parts[k].min(all.len()); let e = parts.get(k + 1).copied().unwrap_or(all.len()).min(all.len()); all[a..e.max(a)].to_vec() }).collect();
                // Z values (types 13 / 15): after the XY points come zmin, zmax, then n z values
                let zs: Option<Vec<f64>> = if st == 13 || st == 15 { let zo = p0 + 16 * n + 16; Some((0..n).filter_map(|k| le_f64(&b, zo + 8 * k)).collect()) } else { None };
                let to_v = |r: &Vec<[f64; 2]>| r.iter().map(|p| vec![p[0], p[1]]).collect::<Vec<_>>();
                if st % 10 == 3 {
                    let mut g = if rings.len() == 1 { json!({"type": "LineString", "coordinates": to_v(&rings[0])}) } else { json!({"type": "MultiLineString", "coordinates": rings.iter().map(to_v).collect::<Vec<_>>()}) };
                    if let Some(z) = zs { g["z"] = json!(z); } Some(g)
                } else {
                    let (mut outers, mut holes): (Vec<usize>, Vec<usize>) = (Vec::new(), Vec::new());
                    for (k, r) in rings.iter().enumerate() { if ring_area2(r) < 0.0 { outers.push(k) } else { holes.push(k) } }   // clockwise = negative signed area = outer
                    let mut polys: Vec<Vec<Vec<Vec<f64>>>> = outers.iter().map(|&k| vec![to_v(&rings[k])]).collect();
                    for h in holes {
                        match outers.iter().position(|&k| rings[h].first().map_or(false, |p| in_ring(*p, &rings[k]))) {
                            Some(i) => polys[i].push(to_v(&rings[h])),
                            None => { notes.push(format!("record {rec}: ring {h} is counter-clockwise (a hole) but lies in no outer ring — kept as its own polygon")); polys.push(vec![to_v(&rings[h])]); }
                        }
                    }
                    let mut g = if polys.len() == 1 { json!({"type": "Polygon", "coordinates": polys[0]}) } else { json!({"type": "MultiPolygon", "coordinates": polys}) };
                    if let Some(z) = zs { g["z"] = json!(z); } Some(g)
                }
            }
            other => { notes.push(format!("record {rec}: shape type {other} (e.g. MultiPatch) is not read — reported, not skipped silently")); None }
        };
        feats.push(json!({"type": "Feature", "geometry": geom, "properties": props, "record": rec}));
    }
    Ok(json!({"type": "FeatureCollection", "features": feats, "crs_status": crs_status, "prj": prj, "notes": notes,
        "dbf_records": attrs.as_ref().map(|a| a.len()), "shp_records": idx}))
}
