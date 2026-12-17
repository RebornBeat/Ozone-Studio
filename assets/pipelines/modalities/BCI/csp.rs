//! Common spatial patterns for two classes (2026-12-17; Ramoser, Mueller-Gerking and Pfurtscheller 2000, written from the method, not checked against the paper's data).
//!
//! Each trial is band-passed, its covariance is normalised by its trace, the two class means C1 and C2 are formed and the filters are the solutions of
//! C1 w = lambda (C1 + C2) w, obtained by whitening C1 + C2 and diagonalising with cyclic Jacobi rotations (symmetric matrices only; no QR). The feature of a
//! trial is the log of each kept filter's share of the variance. Filters are kept from both ends of the spectrum, where one class has the most variance and
//! the other the least. Nothing here sees a label it is later asked to predict: the caller fits on training trials only.

pub type Trial = Vec<Vec<f64>>; // channel-major

/// Second-order Butterworth section (bilinear transform), run forward and then backward so the result has no phase shift.
fn butterworth(x: &[f64], fs: f64, cutoff: f64, highpass: bool) -> Vec<f64> {
    let k = (std::f64::consts::PI * cutoff / fs).tan();
    let norm = 1.0 / (1.0 + std::f64::consts::SQRT_2 * k + k * k);
    let (b0, b1, b2) = if highpass { (norm, -2.0 * norm, norm) } else { (k * k * norm, 2.0 * k * k * norm, k * k * norm) };
    let (a1, a2) = (2.0 * (k * k - 1.0) * norm, (1.0 - std::f64::consts::SQRT_2 * k + k * k) * norm);
    let pass = |input: &[f64]| -> Vec<f64> {
        let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
        input.iter().map(|&v| { let y = b0 * v + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2; x2 = x1; x1 = v; y2 = y1; y1 = y; y }).collect()
    };
    let mut y = pass(x);
    y.reverse();
    let mut z = pass(&y);
    z.reverse();
    z
}

/// 8-30 Hz (mu and beta), mean removed first. None when the sampling rate does not reach the band or a sample is not finite.
pub fn band_pass(trial: &Trial, fs: f64) -> Option<Trial> {
    if fs <= 62.0 || trial.iter().any(|c| c.len() < 16 || c.iter().any(|v| !v.is_finite())) { return None; }
    Some(trial.iter().map(|c| {
        let mean = c.iter().sum::<f64>() / c.len() as f64;
        let centred: Vec<f64> = c.iter().map(|v| v - mean).collect();
        butterworth(&butterworth(&centred, fs, 8.0, true), fs, 30.0, false)
    }).collect())
}

fn covariance(t: &Trial) -> Option<Vec<Vec<f64>>> {
    let n = t.len();
    let len = t.iter().map(Vec::len).min()?;
    let mut c = vec![vec![0.0; n]; n];
    for i in 0..n {
        for j in i..n {
            let s: f64 = (0..len).map(|k| t[i][k] * t[j][k]).sum();
            c[i][j] = s;
            c[j][i] = s;
        }
    }
    let trace: f64 = (0..n).map(|i| c[i][i]).sum();
    if !(trace > 0.0) { return None; }
    for row in &mut c { for v in row.iter_mut() { *v /= trace; } }
    Some(c)
}

/// Eigenvalues and eigenvectors (as columns) of a symmetric matrix by cyclic Jacobi rotations.
pub fn jacobi(mut a: Vec<Vec<f64>>) -> (Vec<f64>, Vec<Vec<f64>>) {
    let n = a.len();
    let mut v = vec![vec![0.0; n]; n];
    for (i, row) in v.iter_mut().enumerate() { row[i] = 1.0; }
    for _ in 0..100 {
        let off: f64 = (0..n).map(|i| (0..n).filter(|j| *j != i).map(|j| a[i][j] * a[i][j]).sum::<f64>()).sum();
        let scale: f64 = (0..n).map(|i| a[i][i] * a[i][i]).sum::<f64>().max(f64::MIN_POSITIVE);
        if off <= 1e-24 * scale { break; }
        for p in 0..n {
            for q in (p + 1)..n {
                if a[p][q].abs() < f64::MIN_POSITIVE { continue; }
                let theta = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
                let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for k in 0..n { let (x, y) = (a[k][p], a[k][q]); a[k][p] = c * x - s * y; a[k][q] = s * x + c * y; }
                for k in 0..n { let (x, y) = (a[p][k], a[q][k]); a[p][k] = c * x - s * y; a[q][k] = s * x + c * y; }
                for row in v.iter_mut() { let (x, y) = (row[p], row[q]); row[p] = c * x - s * y; row[q] = s * x + c * y; }
            }
        }
    }
    ((0..n).map(|i| a[i][i]).collect(), v)
}

pub struct Filter {
    pub weights: Vec<f64>,
    /// share of the composite variance this filter gives to the first class: near 1 or near 0 separates the classes
    pub lambda: f64,
}

/// Filters from trials of two classes (`first` = true for the first class). Up to `per_end` from each end.
pub fn fit(trials: &[(&Trial, bool)], per_end: usize) -> Result<Vec<Filter>, String> {
    let n = trials.first().map(|t| t.0.len()).unwrap_or(0);
    if n < 2 { return Err("CSP needs at least 2 channels".to_string()); }
    let mut mean = [vec![vec![0.0; n]; n], vec![vec![0.0; n]; n]];
    let mut count = [0usize; 2];
    for (t, first) in trials {
        if t.len() != n { return Err("every trial needs the same channels".to_string()); }
        let Some(c) = covariance(t) else { continue };
        let k = usize::from(!*first);
        for i in 0..n { for j in 0..n { mean[k][i][j] += c[i][j]; } }
        count[k] += 1;
    }
    if count[0] < 2 || count[1] < 2 { return Err(format!("CSP needs 2 or more usable trials of each class (have {} and {})", count[0], count[1])); }
    for k in 0..2 { for row in mean[k].iter_mut() { for x in row.iter_mut() { *x /= count[k] as f64; } } }
    let composite: Vec<Vec<f64>> = (0..n).map(|i| (0..n).map(|j| mean[0][i][j] + mean[1][i][j]).collect()).collect();
    let (d, u) = jacobi(composite);
    // directions with no variance (an average reference removes one) cannot be whitened and are left out
    let top = d.iter().cloned().fold(0.0, f64::max);
    let keep: Vec<usize> = (0..n).filter(|&i| d[i] > 1e-10 * top).collect();
    if keep.len() < 2 { return Err("the trials span fewer than 2 independent channels".to_string()); }
    let white: Vec<Vec<f64>> = keep.iter().map(|&e| (0..n).map(|ch| u[ch][e] / d[e].sqrt()).collect()).collect();
    let r = keep.len();
    let mut s = vec![vec![0.0; r]; r];
    for a in 0..r {
        for b in 0..r {
            s[a][b] = (0..n).map(|i| (0..n).map(|j| white[a][i] * mean[0][i][j] * white[b][j]).sum::<f64>()).sum();
        }
    }
    let (lambda, vecs) = jacobi(s);
    let mut order: Vec<usize> = (0..r).collect();
    order.sort_by(|&x, &y| lambda[y].total_cmp(&lambda[x]));
    let m = per_end.min(r / 2).max(1);
    let chosen: Vec<usize> = order.iter().take(m).chain(order.iter().skip(r - m)).cloned().collect();
    Ok(chosen.into_iter().map(|col| Filter {
        weights: (0..n).map(|ch| (0..r).map(|k| vecs[k][col] * white[k][ch]).sum()).collect(),
        lambda: lambda[col],
    }).collect())
}

/// log(var_f / sum of var) for each filter.
pub fn features(filters: &[Filter], trial: &Trial) -> Vec<f32> {
    let len = trial.iter().map(Vec::len).min().unwrap_or(0);
    let var: Vec<f64> = filters.iter().map(|f| {
        (0..len).map(|k| { let y: f64 = f.weights.iter().zip(trial).map(|(w, c)| w * c[k]).sum(); y * y }).sum::<f64>()
    }).collect();
    let total: f64 = var.iter().sum();
    var.iter().map(|v| if *v > 0.0 && total > 0.0 { (v / total).ln() as f32 } else { f32::NAN }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// two channels, 12 Hz in both; class A has the large amplitude on channel 0, class B on channel 1
    fn trial(a_class: bool, phase: f64) -> Trial {
        let fs = 250.0;
        (0..2).map(|ch| {
            let amp = if (ch == 0) == a_class { 5.0 } else { 1.0 };
            (0..500).map(|i| amp * (2.0 * std::f64::consts::PI * 12.0 * i as f64 / fs + phase + ch as f64 * 1.3).sin()).collect()
        }).collect()
    }

    #[test]
    fn jacobi_finds_the_eigenvalues_of_a_known_matrix() {
        let (mut d, _) = jacobi(vec![vec![2.0, 1.0], vec![1.0, 2.0]]);
        d.sort_by(|a, b| a.total_cmp(b));
        assert!((d[0] - 1.0).abs() < 1e-10 && (d[1] - 3.0).abs() < 1e-10);
    }

    #[test]
    fn filters_fitted_on_other_trials_separate_a_held_out_trial() {
        let train: Vec<(Trial, bool)> = (0..6).map(|i| (trial(i % 2 == 0, 0.2 * i as f64), i % 2 == 0)).collect();
        let refs: Vec<(&Trial, bool)> = train.iter().map(|(t, c)| (t, *c)).collect();
        let f = fit(&refs, 1).unwrap();
        assert_eq!(f.len(), 2);
        let (a, b) = (features(&f, &trial(true, 0.77)), features(&f, &trial(false, 0.77)));
        assert!(a[0] > a[1] && b[0] < b[1], "{a:?} {b:?}");
    }

    #[test]
    fn one_class_alone_is_refused_with_the_reason() {
        let t = trial(true, 0.0);
        assert!(fit(&[(&t, true), (&t, true)], 1).is_err());
    }
}
