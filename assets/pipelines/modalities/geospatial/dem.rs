//! NATIVE DEM reader (ESRI ASCII grid) and 3×3 terrain derivatives (written 2026-12-03; EDITED; compiles and unit tests pass, 2026-12-14).
//! Rows are stored north → south, as the file states them. Every derivative uses the eight neighbours of a cell; a cell on the edge, or with a NODATA cell in its window,
//! has NO value (never filled). Definitions: slope / aspect / hillshade = Horn's 3×3 gradient; TRI = mean absolute difference to the 8 neighbours; TPI = cell − mean of the
//! 8 neighbours; roughness = max − min of the window. The horizontal unit must be the vertical unit (a projected grid in metres); a geographic grid is refused by the caller.

#[derive(Debug, Clone, PartialEq)]
pub struct Grid { pub ncols: usize, pub nrows: usize, pub x_corner: f64, pub y_corner: f64, pub cell: f64, pub nodata: Option<f64>, pub values: Vec<f64> }

pub fn parse_ascii_grid(text: &str) -> Result<Grid, String> {
    let mut tokens = text.split_whitespace().peekable();
    let (mut ncols, mut nrows, mut cell, mut nodata) = (None, None, None, None);
    let (mut x, mut y): (Option<(f64, bool)>, Option<(f64, bool)>) = (None, None); // (value, is cell centre)
    while let Some(t) = tokens.peek().copied() {
        if t.parse::<f64>().is_ok() { break; }
        tokens.next();
        let key = t.to_ascii_lowercase();
        let value: f64 = tokens.next().and_then(|v| v.parse().ok()).ok_or_else(|| format!("header `{key}` has no number"))?;
        match key.as_str() {
            "ncols" => ncols = Some(value as usize),
            "nrows" => nrows = Some(value as usize),
            "cellsize" => cell = Some(value),
            "xllcorner" => x = Some((value, false)),
            "yllcorner" => y = Some((value, false)),
            "xllcenter" => x = Some((value, true)),
            "yllcenter" => y = Some((value, true)),
            "nodata_value" => nodata = Some(value),
            other => return Err(format!("unknown ASCII grid header `{other}`")),
        }
    }
    let (Some(ncols), Some(nrows), Some(cell), Some(x), Some(y)) = (ncols, nrows, cell, x, y) else { return Err("not an ESRI ASCII grid: ncols, nrows, cellsize and the lower-left position are needed".to_string()) };
    if ncols == 0 || nrows == 0 || !(cell > 0.0) { return Err("ncols, nrows and cellsize must be positive".to_string()); }
    let values: Vec<f64> = tokens.map(|v| v.parse::<f64>().map_err(|_| format!("`{v}` is not a number"))).collect::<Result<_, _>>()?;
    if Some(values.len()) != ncols.checked_mul(nrows) { return Err(format!("the header states {ncols} x {nrows} cells, the file holds {}", values.len())); }
    let corner = |(v, centre): (f64, bool)| if centre { v - cell / 2.0 } else { v };
    Ok(Grid { ncols, nrows, x_corner: corner(x), y_corner: corner(y), cell, nodata, values })
}

/// NATIVE GeoTIFF elevation reader (2026-12-03): one band, uncompressed strips, 16 / 32-bit integers or 32 / 64-bit floats, square cells placed by ModelPixelScale +
/// ModelTiepoint, GDAL_NODATA honoured. Anything else (compression, tiles, several bands, a transformation matrix, a GEOGRAPHIC model) is refused with the reason — never read approximately.
pub fn parse_geotiff(b: &[u8]) -> Result<Grid, String> {
    let le = match b.get(0..4) { Some([0x49, 0x49, 42, 0]) => true, Some([0x4d, 0x4d, 0, 42]) => false, _ => return Err("not a classic TIFF file (BigTIFF is not read)".to_string()) };
    let u16_at = |i: usize| -> Option<u16> { let a: [u8; 2] = b.get(i..i + 2)?.try_into().ok()?; Some(if le { u16::from_le_bytes(a) } else { u16::from_be_bytes(a) }) };
    let u32_at = |i: usize| -> Option<u32> { let a: [u8; 4] = b.get(i..i + 4)?.try_into().ok()?; Some(if le { u32::from_le_bytes(a) } else { u32::from_be_bytes(a) }) };
    let f64_at = |i: usize| -> Option<f64> { let a: [u8; 8] = b.get(i..i + 8)?.try_into().ok()?; Some(if le { f64::from_le_bytes(a) } else { f64::from_be_bytes(a) }) };
    let ifd = u32_at(4).ok_or("short file")? as usize;
    let entries = u16_at(ifd).ok_or("short image directory")? as usize;
    // tag → (type, count, offset of the values)
    let mut tags: std::collections::BTreeMap<u16, (u16, usize, usize)> = Default::default();
    for k in 0..entries {
        let at = ifd + 2 + 12 * k;
        let (Some(tag), Some(kind), Some(count)) = (u16_at(at), u16_at(at + 2), u32_at(at + 4)) else { return Err("short image directory".to_string()) };
        let size = match kind { 1 | 2 | 6 | 7 => 1, 3 | 8 => 2, 4 | 9 | 11 => 4, 5 | 10 | 12 => 8, _ => continue };
        let total = size * count as usize;
        let place = if total <= 4 { at + 8 } else { u32_at(at + 8).ok_or("short image directory")? as usize };
        tags.insert(tag, (kind, count as usize, place));
    }
    let ints = |tag: u16| -> Vec<u64> {
        let Some(&(kind, count, place)) = tags.get(&tag) else { return Vec::new() };
        (0..count).filter_map(|i| match kind { 3 => u16_at(place + 2 * i).map(u64::from), 4 => u32_at(place + 4 * i).map(u64::from), 1 => b.get(place + i).map(|&v| v as u64), _ => None }).collect()
    };
    let doubles = |tag: u16| -> Vec<f64> { match tags.get(&tag) { Some(&(12, count, place)) => (0..count).filter_map(|i| f64_at(place + 8 * i)).collect(), _ => Vec::new() } };
    let one = |tag: u16, default: u64| ints(tag).first().copied().unwrap_or(default);
    let (ncols, nrows) = (one(256, 0) as usize, one(257, 0) as usize);
    if ncols == 0 || nrows == 0 { return Err("the image size is not stated".to_string()); }
    if one(259, 1) != 1 { return Err(format!("compressed TIFF (compression {}) is not read", one(259, 1))); }
    if one(277, 1) != 1 { return Err("only a single-band elevation image is read".to_string()); }
    if tags.contains_key(&322) { return Err("tiled TIFF is not read (strips only)".to_string()); }
    if tags.contains_key(&34264) { return Err("a ModelTransformation matrix (rotated grid) is not read".to_string()); }
    let (bits, format) = (one(258, 1), one(339, 1));
    let width = (bits / 8) as usize;
    if !matches!((format, bits), (1, 16) | (1, 32) | (2, 16) | (2, 32) | (3, 32) | (3, 64)) { return Err(format!("sample format {format} with {bits} bits is not read")); }
    let scale = doubles(33550);
    let tie = doubles(33922);
    if scale.len() < 2 || tie.len() < 6 { return Err("no ModelPixelScale / ModelTiepoint: the grid is not placed".to_string()); }
    if !(scale[0] > 0.0) || (scale[0] - scale[1]).abs() > 1e-9 * scale[0] { return Err("cells are not square".to_string()); }
    // GeoKeys: model type 2 = geographic (degrees); raster type 2 = pixel is point
    let keys = ints(34735);
    let key = |id: u64| keys.chunks(4).skip(1).find(|k| k.len() == 4 && k[0] == id).map(|k| k[3]);
    if key(1024) == Some(2) { return Err("the grid is geographic (degrees): a projected grid in the elevation's unit is needed".to_string()); }
    let cell = scale[0];
    let shift = if key(1025) == Some(2) { cell / 2.0 } else { 0.0 };
    let x_corner = tie[3] - tie[0] * cell - shift;
    let top = tie[4] + tie[1] * cell + shift;
    let nodata = tags.get(&42113).and_then(|&(_, count, place)| b.get(place..place + count)).and_then(|t| std::str::from_utf8(t).ok()).and_then(|t| t.trim_matches(|c: char| c == '\0' || c.is_whitespace()).parse::<f64>().ok());
    let offsets = ints(273);
    let counts = ints(279);
    if offsets.is_empty() || offsets.len() != counts.len() { return Err("the strip table is missing or inconsistent".to_string()); }
    let mut values = Vec::new();
    for (&offset, &count) in offsets.iter().zip(&counts) {
        let strip = b.get(offset as usize..offset as usize + count as usize).ok_or("a strip lies outside the file")?;
        for s in strip.chunks_exact(width) {
            let mut a = [0u8; 8];
            // little-endian copy of the sample whatever the file order
            for (i, byte) in s.iter().enumerate() { a[if le { i } else { width - 1 - i }] = *byte; }
            values.push(match (format, bits) {
                (1, 16) => u16::from_le_bytes([a[0], a[1]]) as f64,
                (1, 32) => u32::from_le_bytes([a[0], a[1], a[2], a[3]]) as f64,
                (2, 16) => i16::from_le_bytes([a[0], a[1]]) as f64,
                (2, 32) => i32::from_le_bytes([a[0], a[1], a[2], a[3]]) as f64,
                (3, 32) => f32::from_le_bytes([a[0], a[1], a[2], a[3]]) as f64,
                _ => f64::from_le_bytes(a),
            });
        }
    }
    if Some(values.len()) != ncols.checked_mul(nrows) { return Err(format!("the strips hold {} samples, the image states {ncols} x {nrows}", values.len())); }
    Ok(Grid { ncols, nrows, x_corner, y_corner: top - nrows as f64 * cell, cell, nodata, values })
}

impl Grid {
    /// The 3×3 window around (row, col), north row first; None at an edge or next to a missing value.
    fn window(&self, row: usize, col: usize) -> Option<[f64; 9]> {
        if row == 0 || col == 0 || row + 1 >= self.nrows || col + 1 >= self.ncols { return None; }
        let mut w = [0.0; 9];
        for dr in 0..3 {
            for dc in 0..3 {
                let v = self.values[(row + dr - 1) * self.ncols + (col + dc - 1)];
                if !v.is_finite() || self.nodata == Some(v) { return None; }
                w[dr * 3 + dc] = v;
            }
        }
        Some(w)
    }
}

/// (dz/deast, dz/dnorth) by Horn's method.
fn gradient(w: &[f64; 9], cell: f64, z_factor: f64) -> (f64, f64) {
    let [a, b, c, d, _, f, g, h, i] = *w;
    (z_factor * ((c + 2.0 * f + i) - (a + 2.0 * d + g)) / (8.0 * cell), z_factor * ((a + 2.0 * b + c) - (g + 2.0 * h + i)) / (8.0 * cell))
}

#[derive(Debug, Clone, Copy)]
pub enum Measure { Slope, Aspect, Hillshade { sun_azimuth_deg: f64, sun_altitude_deg: f64 }, Tri, Tpi, Roughness }

/// One value per cell (north row first). Slope and aspect in degrees (aspect = compass bearing of the downslope direction; a flat cell has none), hillshade 0–255.
pub fn terrain_values(grid: &Grid, measure: Measure, z_factor: f64) -> Vec<Option<f64>> {
    let mut out = Vec::with_capacity(grid.values.len());
    for row in 0..grid.nrows {
        for col in 0..grid.ncols {
            let Some(w) = grid.window(row, col) else { out.push(None); continue };
            let (east, north) = gradient(&w, grid.cell, z_factor);
            let slope = (east * east + north * north).sqrt().atan();
            let aspect = (east != 0.0 || north != 0.0).then(|| (-east).atan2(-north).to_degrees().rem_euclid(360.0));
            let centre = w[4];
            let others = || w.iter().enumerate().filter(|(i, _)| *i != 4).map(|(_, v)| *v);
            out.push(match measure {
                Measure::Slope => Some(slope.to_degrees()),
                Measure::Aspect => aspect,
                Measure::Hillshade { sun_azimuth_deg, sun_altitude_deg } => {
                    let zenith = (90.0 - sun_altitude_deg).to_radians();
                    let facing = aspect.map(|a| (sun_azimuth_deg - a).to_radians().cos()).unwrap_or(0.0);
                    Some(255.0 * (zenith.cos() * slope.cos() + zenith.sin() * slope.sin() * facing).max(0.0))
                }
                Measure::Tri => Some(others().map(|v| (v - centre).abs()).sum::<f64>() / 8.0),
                Measure::Tpi => Some(centre - others().sum::<f64>() / 8.0),
                Measure::Roughness => Some(w.iter().copied().fold(f64::NEG_INFINITY, f64::max) - w.iter().copied().fold(f64::INFINITY, f64::min)),
            });
        }
    }
    out
}

/// Total curvature per cell: minus the sum of the second derivatives along east and north (Zevenbergen & Thorne's 3×3 terms), positive on ridges. None at edges / next to NODATA.
pub fn curvature(grid: &Grid, z_factor: f64) -> Vec<Option<f64>> {
    let l2 = grid.cell * grid.cell;
    (0..grid.values.len()).map(|i| grid.window(i / grid.ncols, i % grid.ncols).map(|w| {
        let d = ((w[3] + w[5]) / 2.0 - w[4]) / l2;
        let e = ((w[1] + w[7]) / 2.0 - w[4]) / l2;
        -2.0 * (d + e) * z_factor
    })).collect()
}

fn known(grid: &Grid, i: usize) -> bool { grid.values[i].is_finite() && grid.nodata != Some(grid.values[i]) }
fn neighbours(grid: &Grid, i: usize) -> impl Iterator<Item = (usize, f64)> + '_ {
    let (r, c) = ((i / grid.ncols) as isize, (i % grid.ncols) as isize);
    [(-1, -1), (-1, 0), (-1, 1), (0, -1), (0, 1), (1, -1), (1, 0), (1, 1)].into_iter().filter_map(move |(dr, dc): (isize, isize)| {
        let (y, x) = (r + dr, c + dc);
        (y >= 0 && x >= 0 && (y as usize) < grid.nrows && (x as usize) < grid.ncols).then(|| (y as usize * grid.ncols + x as usize, if dr != 0 && dc != 0 { std::f64::consts::SQRT_2 } else { 1.0 }))
    })
}

/// Depression filling by priority flood: every cell is raised to the lowest level at which water leaves the grid (through an edge or a NODATA neighbour). NODATA stays absent.
pub fn fill_depressions(grid: &Grid) -> Vec<Option<f64>> {
    use std::cmp::Reverse;
    let n = grid.values.len();
    let mut out: Vec<Option<f64>> = vec![None; n];
    let mut queue = std::collections::BinaryHeap::new();
    for i in 0..n {
        if !known(grid, i) { continue; }
        let (r, c) = (i / grid.ncols, i % grid.ncols);
        let outlet = r == 0 || c == 0 || r + 1 == grid.nrows || c + 1 == grid.ncols || neighbours(grid, i).any(|(j, _)| !known(grid, j));
        if outlet { out[i] = Some(grid.values[i]); queue.push((Reverse(grid.values[i].to_bits() ^ sign_mask(grid.values[i])), i)); }
    }
    while let Some((_, i)) = queue.pop() {
        let level = out[i].unwrap_or(grid.values[i]);
        for (j, _) in neighbours(grid, i) {
            if out[j].is_some() || !known(grid, j) { continue; }
            let v = grid.values[j].max(level);
            out[j] = Some(v);
            queue.push((Reverse(v.to_bits() ^ sign_mask(v)), j));
        }
    }
    out
}
/// Maps a finite f64's bits to an order-preserving u64 key.
fn sign_mask(v: f64) -> u64 { if v.to_bits() >> 63 == 1 { u64::MAX } else { 1u64 << 63 } }

/// D8 watershed of the cell at `pour` on the depression-filled grid: every cell whose steepest-descent path reaches it. Flat cells with no lower neighbour drain nowhere.
pub fn watershed(grid: &Grid, pour: usize) -> Vec<bool> {
    let filled = fill_depressions(grid);
    let n = grid.values.len();
    let down: Vec<Option<usize>> = (0..n).map(|i| {
        let z = filled[i]?;
        neighbours(grid, i).filter_map(|(j, d)| filled[j].map(|v| (j, (z - v) / d))).filter(|(_, s)| *s > 0.0).max_by(|a, b| a.1.total_cmp(&b.1)).map(|(j, _)| j)
    }).collect();
    let mut upstream: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (i, d) in down.iter().enumerate() { if let Some(d) = d { upstream[*d].push(i); } }
    let mut member = vec![false; n];
    if pour >= n || filled[pour].is_none() { return member; }
    let mut stack = vec![pour];
    while let Some(x) = stack.pop() {
        if member[x] { continue; }
        member[x] = true;
        stack.extend(upstream[x].iter().copied());
    }
    member
}

impl Grid {
    /// Index of the cell holding a position given in the grid's own units (x east, y north); None outside the grid.
    pub fn cell_at(&self, x: f64, y: f64) -> Option<usize> {
        let col = ((x - self.x_corner) / self.cell).floor();
        let from_bottom = ((y - self.y_corner) / self.cell).floor();
        if col < 0.0 || from_bottom < 0.0 || col >= self.ncols as f64 || from_bottom >= self.nrows as f64 { return None; }
        Some((self.nrows - 1 - from_bottom as usize) * self.ncols + col as usize)
    }
}

/// Line-of-sight visibility from a cell, `height` above its ground: a cell is visible when no cell on the straight line to it stands above the sight line (sampled at every
/// half cell). Flat earth, no refraction. `max_distance` (grid units) limits the search when the caller gives one. NODATA cells are not visible and do not block.
pub fn viewshed(grid: &Grid, observer: usize, height: f64, max_distance: Option<f64>) -> Vec<bool> {
    let n = grid.values.len();
    let mut out = vec![false; n];
    if observer >= n || !known(grid, observer) { return out; }
    let (or, oc) = ((observer / grid.ncols) as f64, (observer % grid.ncols) as f64);
    let eye = grid.values[observer] + height;
    for i in 0..n {
        if !known(grid, i) { continue; }
        let (r, c) = ((i / grid.ncols) as f64, (i % grid.ncols) as f64);
        let dist = ((r - or).powi(2) + (c - oc).powi(2)).sqrt();
        if max_distance.map_or(false, |m| dist * grid.cell > m) { continue; }
        let steps = (dist * 2.0).ceil() as usize;
        let blocked = (1..steps).any(|s| {
            let t = s as f64 / steps as f64;
            let j = (or + (r - or) * t).round() as usize * grid.ncols + (oc + (c - oc) * t).round() as usize;
            j != i && j != observer && known(grid, j) && grid.values[j] > eye + (grid.values[i] - eye) * t
        });
        out[i] = !blocked;
    }
    out
}

#[cfg(test)]
mod analysis_tests {
    use super::*;
    #[test]
    fn pit_filled_wall_hides_and_watershed_collects() {
        let pit = parse_ascii_grid("ncols 3\nnrows 3\nxllcorner 0\nyllcorner 0\ncellsize 1\n5 5 5\n5 1 5\n5 4 5\n").unwrap();
        assert_eq!(fill_depressions(&pit)[4], Some(4.0), "filled to the lowest outlet");
        let wall = parse_ascii_grid("ncols 5\nnrows 1\nxllcorner 0\nyllcorner 0\ncellsize 1\n0 0 9 0 0\n").unwrap();
        assert_eq!(viewshed(&wall, 0, 1.0, None), vec![true, true, true, false, false]);
        assert_eq!(wall.cell_at(2.5, 0.5), Some(2));
        let slope = parse_ascii_grid("ncols 3\nnrows 1\nxllcorner 0\nyllcorner 0\ncellsize 1\n1 2 3\n").unwrap();
        assert_eq!(watershed(&slope, 1), vec![false, true, true]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plane_rising_to_the_east() {
        let g = parse_ascii_grid("ncols 4\nnrows 3\nxllcorner 0\nyllcorner 0\ncellsize 2\nNODATA_value -9999\n0 2 4 6\n0 2 4 6\n0 2 4 -9999\n").unwrap();
        let slope = terrain_values(&g, Measure::Slope, 1.0);
        assert!((slope[5].unwrap() - 45.0).abs() < 1e-9);
        assert_eq!(slope[6], None, "a NODATA neighbour gives no value");
        assert_eq!(slope[0], None, "edge");
        assert!((terrain_values(&g, Measure::Aspect, 1.0)[5].unwrap() - 270.0).abs() < 1e-9, "downslope is west");
        assert_eq!(terrain_values(&g, Measure::Tpi, 1.0)[5], Some(0.0));
        assert_eq!(terrain_values(&g, Measure::Roughness, 1.0)[5], Some(4.0));
        assert!(parse_ascii_grid("ncols 2\nnrows 2\nxllcorner 0\nyllcorner 0\ncellsize 1\n1 2 3\n").is_err());
    }
}

#[cfg(test)]
mod geotiff_tests {
    use super::*;

    /// A 2 x 2 little-endian float32 GeoTIFF: pixel size 10, upper-left corner (100, 200), NODATA -9999.
    fn tiff(model_type: u16) -> Vec<u8> {
        let mut data: Vec<u8> = vec![0x49, 0x49, 42, 0, 0, 0, 0, 0];
        let put = |data: &mut Vec<u8>, bytes: &[u8]| -> u32 { let at = data.len() as u32; data.extend_from_slice(bytes); at };
        let pixels: Vec<u8> = [1.0f32, 2.0, -9999.0, 4.0].iter().flat_map(|v| v.to_le_bytes()).collect();
        let strip = put(&mut data, &pixels);
        let scale: Vec<u8> = [10.0f64, 10.0, 0.0].iter().flat_map(|v| v.to_le_bytes()).collect();
        let scale_at = put(&mut data, &scale);
        let tie: Vec<u8> = [0.0f64, 0.0, 0.0, 100.0, 200.0, 0.0].iter().flat_map(|v| v.to_le_bytes()).collect();
        let tie_at = put(&mut data, &tie);
        let keys: Vec<u8> = [1u16, 1, 0, 1, 1024, 0, 1, model_type].iter().flat_map(|v| v.to_le_bytes()).collect();
        let keys_at = put(&mut data, &keys);
        let nodata_at = put(&mut data, b"-9999\0");
        let entries: [(u16, u16, u32, u32); 10] = [(256, 3, 1, 2), (257, 3, 1, 2), (258, 3, 1, 32), (273, 4, 1, strip), (279, 4, 1, 16), (339, 3, 1, 3), (33550, 12, 3, scale_at), (33922, 12, 6, tie_at), (34735, 3, 8, keys_at), (42113, 2, 6, nodata_at)];
        let ifd = data.len() as u32;
        data.extend((entries.len() as u16).to_le_bytes());
        for (tag, kind, count, value) in entries {
            data.extend(tag.to_le_bytes());
            data.extend(kind.to_le_bytes());
            data.extend(count.to_le_bytes());
            data.extend(value.to_le_bytes());
        }
        data[4..8].copy_from_slice(&ifd.to_le_bytes());
        data
    }

    #[test]
    fn a_projected_float_grid_is_placed_and_a_geographic_one_refused() {
        let g = parse_geotiff(&tiff(1)).unwrap();
        assert_eq!((g.ncols, g.nrows, g.cell, g.x_corner, g.y_corner, g.nodata), (2, 2, 10.0, 100.0, 180.0, Some(-9999.0)));
        assert_eq!(g.values, vec![1.0, 2.0, -9999.0, 4.0]);
        assert!(parse_geotiff(&tiff(2)).is_err());
        assert!(parse_geotiff(b"nope").is_err());
    }
}
