//! Native readers for WKT, delimited point tables and GeoPackage (SQLite) → the same GeoJSON structure every other vector source maps through.
//! Only what the source states is produced; a row or geometry that cannot be read is an error, never skipped.

use serde_json::{json, Value};

/// One WKT geometry (POINT … GEOMETRYCOLLECTION; Z / M ordinates are read and Z kept).
pub fn wkt_geometry(text: &str) -> Result<Value, String> {
    let mut p = Wkt { s: text.as_bytes(), i: 0 };
    let g = p.geometry()?;
    p.space();
    if p.i < p.s.len() { return Err(format!("WKT: unread text after the geometry at byte {}", p.i)); }
    Ok(g)
}

/// Several geometries: one per line, or separated by `;`. A leading `SRID=n;` is returned as the stated CRS.
pub fn wkt_collection(text: &str) -> Result<(Value, Option<u32>), String> {
    let mut srid = None;
    let mut features = Vec::new();
    for part in text.split(['\n', ';']).map(str::trim).filter(|p| !p.is_empty()) {
        if let Some(n) = part.to_ascii_uppercase().strip_prefix("SRID=") { srid = Some(n.parse().map_err(|_| format!("WKT: bad SRID '{n}'"))?); continue; }
        features.push(json!({"type": "Feature", "geometry": wkt_geometry(part)?, "properties": {}}));
    }
    if features.is_empty() { return Err("WKT: no geometry".into()); }
    Ok((json!({"type": "FeatureCollection", "features": features}), srid))
}

struct Wkt<'a> { s: &'a [u8], i: usize }

impl Wkt<'_> {
    fn space(&mut self) { while self.i < self.s.len() && self.s[self.i].is_ascii_whitespace() { self.i += 1; } }
    fn word(&mut self) -> String {
        self.space();
        let a = self.i;
        while self.i < self.s.len() && self.s[self.i].is_ascii_alphabetic() { self.i += 1; }
        String::from_utf8_lossy(&self.s[a..self.i]).to_ascii_uppercase()
    }
    fn eat(&mut self, c: u8) -> bool { self.space(); if self.s.get(self.i) == Some(&c) { self.i += 1; true } else { false } }
    fn need(&mut self, c: u8) -> Result<(), String> { if self.eat(c) { Ok(()) } else { Err(format!("WKT: expected '{}' at byte {}", c as char, self.i)) } }
    fn list(&mut self, f: &mut dyn FnMut(&mut Self) -> Result<Value, String>) -> Result<Value, String> {
        self.need(b'(')?;
        let mut v = Vec::new();
        loop { v.push(f(self)?); if !self.eat(b',') { break; } }
        self.need(b')')?;
        Ok(Value::Array(v))
    }
    fn position(&mut self, has_z: bool) -> Result<Value, String> {
        let mut n = Vec::new();
        loop {
            self.space();
            let a = self.i;
            while self.i < self.s.len() && (self.s[self.i].is_ascii_digit() || b"+-.eE".contains(&self.s[self.i])) { self.i += 1; }
            if a == self.i { break; }
            n.push(std::str::from_utf8(&self.s[a..self.i]).ok().and_then(|t| t.parse::<f64>().ok()).ok_or_else(|| format!("WKT: bad number at byte {a}"))?);
        }
        if n.len() < 2 { return Err(format!("WKT: a position needs two numbers at byte {}", self.i)); }
        n.truncate(if has_z || n.len() == 3 { 3.min(n.len()) } else { 2 });
        Ok(json!(n))
    }
    fn geometry(&mut self) -> Result<Value, String> {
        let kind = self.word();
        let mut modifier = self.word();
        let has_z = modifier.starts_with('Z');
        if modifier == "Z" || modifier == "M" || modifier == "ZM" { modifier = self.word(); }
        if modifier == "EMPTY" { return Err(format!("WKT: {kind} EMPTY states no geometry")); }
        let (name, coords) = match kind.as_str() {
            "POINT" => { self.need(b'(')?; let p = self.position(has_z)?; self.need(b')')?; ("Point", p) }
            "LINESTRING" => ("LineString", self.list(&mut |w| w.position(has_z))?),
            "POLYGON" => ("Polygon", self.list(&mut |w| w.list(&mut |w| w.position(has_z)))?),
            "MULTIPOINT" => ("MultiPoint", self.list(&mut |w| { if w.eat(b'(') { let p = w.position(has_z)?; w.need(b')')?; Ok(p) } else { w.position(has_z) } })?),
            "MULTILINESTRING" => ("MultiLineString", self.list(&mut |w| w.list(&mut |w| w.position(has_z)))?),
            "MULTIPOLYGON" => ("MultiPolygon", self.list(&mut |w| w.list(&mut |w| w.list(&mut |w| w.position(has_z))))?),
            "GEOMETRYCOLLECTION" => { let g = self.list(&mut |w| w.geometry())?; return Ok(json!({"type": "GeometryCollection", "geometries": g})); }
            other => return Err(format!("WKT: unknown geometry '{other}'")),
        };
        Ok(json!({"type": name, "coordinates": coords}))
    }
}

/// Cells of one delimited line; double quotes protect the delimiter and are doubled inside.
fn cells(line: &str, delimiter: char) -> Vec<String> {
    let (mut out, mut cur, mut quoted) = (Vec::new(), String::new(), false);
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted { if c == '"' { if chars.peek() == Some(&'"') { cur.push('"'); chars.next(); } else { quoted = false; } } else { cur.push(c); } }
        else if c == '"' { quoted = true; }
        else if c == delimiter { out.push(std::mem::take(&mut cur)); }
        else { cur.push(c); }
    }
    out.push(cur);
    out
}

pub fn csv_points(text: &str, lat: &str, lon: &str, alt: Option<&str>, delimiter: char) -> Result<Value, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    // a quoted cell may hold line breaks: join until the quotes balance
    let mut records = Vec::new();
    let mut pending = String::new();
    for line in text.lines() {
        if !pending.is_empty() { pending.push('\n'); }
        pending.push_str(line);
        if pending.matches('"').count() % 2 == 0 { if !pending.trim().is_empty() { records.push(std::mem::take(&mut pending)); } else { pending.clear(); } }
    }
    if !pending.is_empty() { return Err("CSV: a quoted cell is never closed".into()); }
    let header = cells(records.first().ok_or("CSV: empty")?, delimiter);
    let col = |n: &str| header.iter().position(|h| h.trim() == n).ok_or_else(|| format!("CSV: no column '{n}' (columns: {})", header.join(", ")));
    let (a, o) = (col(lat)?, col(lon)?);
    let z = alt.map(col).transpose()?;
    let mut features = Vec::new();
    for (n, r) in records.iter().enumerate().skip(1) {
        let v = cells(r, delimiter);
        let get = |i: usize| v.get(i).and_then(|x| x.trim().parse::<f64>().ok()).filter(|x| x.is_finite());
        let (y, x) = (get(a).ok_or_else(|| format!("CSV: record {n} has no latitude"))?, get(o).ok_or_else(|| format!("CSV: record {n} has no longitude"))?);
        if y.abs() > 90.0 || x.abs() > 180.0 { return Err(format!("CSV: record {n} ({y}, {x}) is not a latitude / longitude")); }
        let mut pos = vec![x, y];
        if let Some(h) = z.and_then(get) { pos.push(h); }
        let props: serde_json::Map<String, Value> = header.iter().zip(&v).enumerate().filter(|(i, _)| *i != a && *i != o).map(|(_, (k, x))| (k.trim().to_string(), x.trim().parse::<f64>().ok().filter(|n| n.is_finite()).map(|n| json!(n)).unwrap_or_else(|| json!(x)))).collect();
        features.push(json!({"type": "Feature", "geometry": {"type": "Point", "coordinates": pos}, "properties": props}));
    }
    Ok(json!({"type": "FeatureCollection", "features": features}))
}

// ---------------------------------------------------------------- SQLite (read only) + GeoPackage

#[derive(Debug, Clone)]
enum Cell { Null, Int(i64), Real(f64), Text(String), Blob(Vec<u8>) }

struct Db { b: Vec<u8>, page: usize, usable: usize }

impl Db {
    fn open(path: &str) -> Result<Db, String> {
        let b = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
        if !b.starts_with(b"SQLite format 3\0") { return Err(format!("{path}: not an SQLite database")); }
        let page = match u16::from_be_bytes([b[16], b[17]]) { 1 => 65536, n => n as usize };
        let usable = page - b[20] as usize;
        if std::path::Path::new(&format!("{path}-wal")).metadata().is_ok_and(|m| m.len() > 0) { return Err(format!("{path}: has an unapplied write-ahead log; checkpoint it first")); }
        Ok(Db { b, page, usable })
    }
    fn varint(&self, at: &mut usize) -> u64 {
        let mut v = 0u64;
        for i in 0..9 {
            let c = self.b.get(*at).copied().unwrap_or(0);
            *at += 1;
            if i == 8 { return (v << 8) | c as u64; }
            v = (v << 7) | (c & 0x7f) as u64;
            if c < 0x80 { break; }
        }
        v
    }
    /// Every record of the table b-tree rooted at `page` as (rowid, cells).
    fn rows(&self, root: usize, out: &mut Vec<(i64, Vec<Cell>)>) -> Result<(), String> {
        let mut stack = vec![root];
        let mut seen = 0usize;
        while let Some(n) = stack.pop() {
            seen += 1;
            if n == 0 || n * self.page > self.b.len() || seen > self.b.len() / self.page + 1 { return Err("SQLite: broken page tree".into()); }
            let base = (n - 1) * self.page;
            let h = base + if n == 1 { 100 } else { 0 };
            let kind = self.b[h];
            let count = u16::from_be_bytes([self.b[h + 3], self.b[h + 4]]) as usize;
            let pointers = h + if kind == 0x05 { 12 } else { 8 };
            let cell = |i: usize| base + u16::from_be_bytes([self.b[pointers + 2 * i], self.b[pointers + 2 * i + 1]]) as usize;
            let child = |at: usize| u32::from_be_bytes([self.b[at], self.b[at + 1], self.b[at + 2], self.b[at + 3]]) as usize;
            match kind {
                0x05 => { stack.push(child(h + 8)); for i in (0..count).rev() { stack.push(child(cell(i))); } }
                0x0d => for i in 0..count {
                    let mut at = cell(i);
                    let size = self.varint(&mut at) as usize;
                    let rowid = self.varint(&mut at) as i64;
                    let max_local = self.usable - 35;
                    let local = if size <= max_local { size } else { let min = (self.usable - 12) * 32 / 255 - 23; let k = min + (size - min) % (self.usable - 4); if k <= max_local { k } else { min } };
                    let mut payload = self.b.get(at..at + local).ok_or("SQLite: cell outside the file")?.to_vec();
                    if local < size {
                        let mut next = child(at + local);
                        while payload.len() < size {
                            if next == 0 || next * self.page > self.b.len() { return Err("SQLite: broken overflow chain".into()); }
                            let o = (next - 1) * self.page;
                            let take = (size - payload.len()).min(self.usable - 4);
                            payload.extend_from_slice(&self.b[o + 4..o + 4 + take]);
                            next = child(o);
                        }
                    }
                    out.push((rowid, record(&payload)?));
                },
                other => return Err(format!("SQLite: page {n} is not a table page (type {other})")),
            }
        }
        Ok(())
    }
}

fn record(p: &[u8]) -> Result<Vec<Cell>, String> {
    let db = Db { b: p.to_vec(), page: 0, usable: 0 };
    let mut at = 0;
    let header = db.varint(&mut at) as usize;
    let mut types = Vec::new();
    while at < header { types.push(db.varint(&mut at)); }
    let mut body = header;
    let mut out = Vec::new();
    for t in types {
        let len = match t { 0 | 8 | 9 => 0, 1 => 1, 2 => 2, 3 => 3, 4 => 4, 5 => 6, 6 | 7 => 8, n if n >= 12 => ((n - 12) / 2) as usize, _ => return Err("SQLite: reserved column type".into()) };
        let d = p.get(body..body + len).ok_or("SQLite: record shorter than its header states")?;
        body += len;
        let int = || d.iter().fold(if d.first().is_some_and(|x| x & 0x80 != 0) { -1i64 } else { 0 }, |v, &c| (v << 8) | c as i64);
        out.push(match t { 0 => Cell::Null, 8 => Cell::Int(0), 9 => Cell::Int(1), 1..=6 => Cell::Int(int()), 7 => Cell::Real(f64::from_bits(int() as u64)), n if n % 2 == 0 => Cell::Blob(d.to_vec()), _ => Cell::Text(String::from_utf8_lossy(d).into_owned()) });
    }
    Ok(out)
}

/// Column names of a `CREATE TABLE` statement, and which one is the rowid alias (INTEGER PRIMARY KEY).
fn columns(sql: &str) -> (Vec<String>, Option<usize>) {
    let inner = sql.find('(').and_then(|a| sql.rfind(')').map(|z| &sql[a + 1..z])).unwrap_or("");
    let (mut parts, mut depth, mut cur) = (Vec::new(), 0i32, String::new());
    for c in inner.chars() {
        match c { '(' => depth += 1, ')' => depth -= 1, ',' if depth == 0 => { parts.push(std::mem::take(&mut cur)); continue; } _ => {} }
        cur.push(c);
    }
    parts.push(cur);
    let (mut names, mut rowid) = (Vec::new(), None);
    for part in parts {
        let t = part.trim();
        let upper = t.to_ascii_uppercase();
        if ["CONSTRAINT", "PRIMARY KEY", "UNIQUE", "CHECK", "FOREIGN KEY"].iter().any(|k| upper.starts_with(k)) { continue; }
        let name = match t.chars().next() { Some(q @ ('"' | '`' | '\'')) => t[1..].split(q).next(), Some('[') => t[1..].split(']').next(), _ => t.split_whitespace().next() };
        if let Some(n) = name.filter(|n| !n.is_empty()) {
            if upper.contains("INTEGER") && upper.contains("PRIMARY KEY") { rowid = Some(names.len()); }
            names.push(n.to_string());
        }
    }
    (names, rowid)
}

/// GeoPackage geometry blob → GeoJSON geometry (header: "GP", version, flags, srs_id, optional envelope; then WKB).
fn gpkg_geometry(b: &[u8]) -> Result<Option<Value>, String> {
    if b.len() < 8 || &b[..2] != b"GP" { return Err("GeoPackage: a geometry blob does not start with 'GP'".into()); }
    let flags = b[3];
    if flags & 0x10 != 0 { return Ok(None); }   // empty geometry
    let envelope = match (flags >> 1) & 7 { 0 => 0, 1 => 32, 2 | 3 => 48, 4 => 64, _ => return Err("GeoPackage: invalid envelope code".into()) };
    let mut at = 8 + envelope;
    Ok(Some(wkb(b, &mut at)?))
}

fn wkb(b: &[u8], at: &mut usize) -> Result<Value, String> {
    let little = *b.get(*at).ok_or("WKB: truncated")? == 1;
    *at += 1;
    let u = |b: &[u8], at: &mut usize| -> Result<u32, String> { let w: [u8; 4] = b.get(*at..*at + 4).ok_or("WKB: truncated")?.try_into().map_err(|_| "WKB")?; *at += 4; Ok(if little { u32::from_le_bytes(w) } else { u32::from_be_bytes(w) }) };
    let code = u(b, at)?;
    let (kind, dims) = if code & 0xe000_0000 != 0 { (code & 0xff, 2 + (code >> 31 & 1) + (code >> 30 & 1)) } else { (code % 1000, match code / 1000 { 0 => 2, 1 | 2 => 3, _ => 4 }) };
    if code & 0x2000_0000 != 0 { u(b, at)?; }
    let z_present = code & 0x8000_0000 != 0 || matches!(code / 1000, 1 | 3);
    let position = |b: &[u8], at: &mut usize| -> Result<Value, String> {
        let mut n = Vec::new();
        for _ in 0..dims { let w: [u8; 8] = b.get(*at..*at + 8).ok_or("WKB: truncated")?.try_into().map_err(|_| "WKB")?; *at += 8; n.push(if little { f64::from_le_bytes(w) } else { f64::from_be_bytes(w) }); }
        n.truncate(if z_present { 3 } else { 2 });
        Ok(json!(n))
    };
    let line = |b: &[u8], at: &mut usize| -> Result<Value, String> { let n = u(b, at)?; Ok(Value::Array((0..n).map(|_| position(b, at)).collect::<Result<_, _>>()?)) };
    let (name, coords) = match kind {
        1 => ("Point", position(b, at)?),
        2 => ("LineString", line(b, at)?),
        3 => { let n = u(b, at)?; ("Polygon", Value::Array((0..n).map(|_| line(b, at)).collect::<Result<_, _>>()?)) }
        4..=7 => {
            let n = u(b, at)?;
            let parts: Vec<Value> = (0..n).map(|_| wkb(b, at)).collect::<Result<_, _>>()?;
            if kind == 7 { return Ok(json!({"type": "GeometryCollection", "geometries": parts})); }
            (match kind { 4 => "MultiPoint", 5 => "MultiLineString", _ => "MultiPolygon" }, Value::Array(parts.into_iter().map(|p| p["coordinates"].clone()).collect()))
        }
        other => return Err(format!("WKB: geometry type {other} is not read")),
    };
    Ok(json!({"type": name, "coordinates": coords}))
}

/// Feature tables of a GeoPackage (all, or the named layers) as one FeatureCollection with `layer` on every feature, and the one srs_id used.
pub fn geopackage(path: &str, layers: &[String]) -> Result<(Value, i64), String> {
    let db = Db::open(path)?;
    let mut master = Vec::new();
    db.rows(1, &mut master)?;
    let text = |c: &Cell| match c { Cell::Text(t) => t.clone(), _ => String::new() };
    let int = |c: &Cell| match c { Cell::Int(i) => *i, _ => 0 };
    let table = |name: &str| -> Result<(Vec<String>, Vec<Vec<Cell>>), String> {
        let m = master.iter().find(|(_, r)| r.len() >= 5 && text(&r[0]) == "table" && text(&r[1]) == name).ok_or_else(|| format!("GeoPackage: no table '{name}'"))?;
        let (names, alias) = columns(&text(&m.1[4]));
        let mut rows = Vec::new();
        db.rows(int(&m.1[3]) as usize, &mut rows)?;
        Ok((names, rows.into_iter().map(|(rowid, mut r)| { r.resize(r.len().max(alias.map_or(0, |a| a + 1)), Cell::Null); if let Some(a) = alias { r[a] = Cell::Int(rowid); } r }).collect()))
    };
    let (cn, cr) = table("gpkg_geometry_columns")?;
    let at = |names: &[String], n: &str| names.iter().position(|x| x.eq_ignore_ascii_case(n)).ok_or_else(|| format!("GeoPackage: no column {n}"));
    let (t, g, s) = (at(&cn, "table_name")?, at(&cn, "column_name")?, at(&cn, "srs_id")?);
    let (mut features, mut srs) = (Vec::new(), None);
    let mut found: Vec<String> = Vec::new();
    for r in &cr {
        let layer = text(&r[t]);
        if !layers.is_empty() && !layers.contains(&layer) { continue; }
        found.push(layer.clone());
        let id = int(&r[s]);
        if srs.replace(id).is_some_and(|p| p != id) { return Err("GeoPackage: the layers use different reference systems; read them one at a time".into()); }
        let (names, rows) = table(&layer)?;
        let geom = at(&names, &text(&r[g]))?;
        for row in rows {
            let geometry = match row.get(geom) { Some(Cell::Blob(b)) => gpkg_geometry(b)?, _ => None };
            let mut props = serde_json::Map::new();
            for (i, name) in names.iter().enumerate() {
                if i == geom { continue; }
                props.insert(name.clone(), match row.get(i) { Some(Cell::Int(v)) => json!(v), Some(Cell::Real(v)) => json!(v), Some(Cell::Text(v)) => json!(v), Some(Cell::Blob(v)) => json!({"binary_bytes": v.len()}), _ => Value::Null });
            }
            props.insert("layer".into(), json!(layer));
            features.push(json!({"type": "Feature", "geometry": geometry, "properties": props}));
        }
    }
    if let Some(missing) = layers.iter().find(|l| !found.contains(l)) { return Err(format!("GeoPackage: no feature layer '{missing}'")); }
    Ok((json!({"type": "FeatureCollection", "features": features}), srs.ok_or("GeoPackage: no feature layer")?))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wkt_and_csv() {
        let g = wkt_geometry("POLYGON Z ((0 0 1, 1 0 1, 1 1 1, 0 0 1), (0.2 0.2 1, 0.3 0.2 1, 0.3 0.3 1, 0.2 0.2 1))").unwrap();
        assert_eq!(g["coordinates"][1][0], json!([0.2, 0.2, 1.0]));
        assert_eq!(wkt_geometry("MULTIPOINT (1 2, (3 4))").unwrap()["coordinates"], json!([[1.0, 2.0], [3.0, 4.0]]));
        assert!(wkt_geometry("POINT (1)").is_err());
        let f = csv_points("name,lat,lon\n\"a, \"\"b\"\"\",10.5,-3\n", "lat", "lon", None, ',').unwrap();
        assert_eq!(f["features"][0]["geometry"]["coordinates"], json!([-3.0, 10.5]));
        assert_eq!(f["features"][0]["properties"]["name"], "a, \"b\"");
        assert!(csv_points("lat,lon\n1,\n", "lat", "lon", None, ',').is_err());
    }
}
