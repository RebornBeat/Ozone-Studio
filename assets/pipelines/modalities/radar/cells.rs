//! 2026-12-16: PEAK CELLS of a range-Doppler map. The map is a grid and stays ONE node carrying the array; a cell becomes a node only where it is a PEAK: its power is at or above the threshold the map states, and no
//! neighbour (8-connected) is stronger. On a plateau only the first cell in raster order counts. A ragged grid, a non-finite power or a non-finite threshold yields no cell.

pub struct Peak { pub range_bin: usize, pub doppler_bin: usize, pub power_db: f32 }

pub fn peaks(grid: &[Vec<f32>], threshold_db: f32) -> Vec<Peak> {
    if !threshold_db.is_finite() || grid.is_empty() { return Vec::new(); }
    let w = grid[0].len();
    if w == 0 || grid.iter().any(|r| r.len() != w) { return Vec::new(); }
    let mut out = Vec::new();
    for (r, row) in grid.iter().enumerate() {
        for (d, &v) in row.iter().enumerate() {
            if !v.is_finite() || v < threshold_db { continue; }
            let mut is_peak = true;
            'n: for dr in -1i64..=1 {
                for dd in -1i64..=1 {
                    if dr == 0 && dd == 0 { continue; }
                    let (nr, nd) = (r as i64 + dr, d as i64 + dd);
                    if nr < 0 || nd < 0 || nr as usize >= grid.len() || nd as usize >= w { continue; }
                    let u = grid[nr as usize][nd as usize];
                    // stronger neighbour: not a peak; an EQUAL neighbour earlier in raster order: not the first of its plateau
                    if u.is_finite() && (u > v || (u == v && (nr, nd) < (r as i64, d as i64))) { is_peak = false; break 'n; }
                }
            }
            if is_peak { out.push(Peak { range_bin: r, doppler_bin: d, power_db: v }); }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::peaks;
    #[test]
    fn one_strong_cell_is_one_peak() {
        let mut g = vec![vec![0.0f32; 5]; 5];
        g[2][3] = 20.0; g[2][2] = 15.0; g[1][3] = 12.0;
        let p = peaks(&g, 10.0);
        assert_eq!(p.len(), 1);
        assert_eq!((p[0].range_bin, p[0].doppler_bin, p[0].power_db), (2, 3, 20.0));
    }
    #[test]
    fn nothing_above_the_threshold_gives_no_cell() { assert!(peaks(&vec![vec![1.0f32; 4]; 4], 10.0).is_empty()); }
    #[test]
    fn two_separate_peaks_are_two_cells() {
        let mut g = vec![vec![0.0f32; 7]; 3];
        g[1][1] = 30.0; g[1][5] = 25.0;
        assert_eq!(peaks(&g, 10.0).len(), 2);
    }
    #[test]
    fn a_plateau_counts_once() {
        let mut g = vec![vec![0.0f32; 5]; 3];
        g[1][1] = 20.0; g[1][2] = 20.0;
        let p = peaks(&g, 10.0);
        assert_eq!((p.len(), p[0].doppler_bin), (1, 1));
    }
    #[test]
    fn a_ragged_grid_or_a_nan_threshold_gives_none() {
        assert!(peaks(&[vec![1.0, 2.0], vec![3.0]], 0.0).is_empty());
        assert!(peaks(&[vec![50.0]], f32::NAN).is_empty());
    }
}
