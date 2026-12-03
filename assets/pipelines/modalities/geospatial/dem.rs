//! NATIVE DEM reader (ESRI ASCII grid) and 3×3 terrain derivatives (written 2026-12-03; EDITED, not compiled, not tested).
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
