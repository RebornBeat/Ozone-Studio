//! SPECTRAL INDICES from the stated band values (2026-12-16; EDITED, not compiled). NDVI = (NIR - Red) / (NIR + Red) (Rouse et al. 1974; the DEFINITION is the ratio, the band choice is a stated convention):
//! Red = the band nearest 670 nm, NIR = the band nearest 800 nm, each required to lie within `TOL_NM` of its target or the index is ABSENT (never taken from a far band). It is computed here from the
//! SCENE-MEAN spectrum (the per-band means), which is NOT the mean of per-pixel NDVI (the ratio is not linear); the caller says so. It is meaningful as an NDVI only when the values are reflectances (non-negative);
//! a negative or non-finite band mean, or a zero sum, gives no value.
pub const RED_NM: f32 = 670.0;
pub const NIR_NM: f32 = 800.0;
pub const TOL_NM: f32 = 25.0;

fn nearest(bands: &[(f32, f64)], target: f32) -> Option<f64> {
    let (w, v) = bands.iter().copied().filter(|(w, v)| w.is_finite() && v.is_finite()).min_by(|a, b| (a.0 - target).abs().total_cmp(&(b.0 - target).abs()))?;
    if (w - target).abs() <= TOL_NM { Some(v) } else { None }
}

/// bands: (wavelength nm, scene-mean value)
pub fn ndvi(bands: &[(f32, f64)]) -> Option<f64> {
    let (red, nir) = (nearest(bands, RED_NM)?, nearest(bands, NIR_NM)?);
    if red < 0.0 || nir < 0.0 || red + nir <= 0.0 { return None; }
    Some((nir - red) / (nir + red))
}

#[cfg(test)]
mod tests {
    use super::*;
    // (0.5 - 0.1) / (0.5 + 0.1) = 0.4 / 0.6 = 2/3
    #[test] fn ndvi_of_a_red_0_1_and_nir_0_5_pixel_is_two_thirds() { assert!((ndvi(&[(670.0, 0.1), (800.0, 0.5)]).unwrap() - 2.0 / 3.0).abs() < 1e-12); }
    #[test] fn equal_red_and_nir_is_zero_and_bare_water_like_nir_below_red_is_negative() { assert_eq!(ndvi(&[(670.0, 0.3), (800.0, 0.3)]), Some(0.0)); assert!(ndvi(&[(670.0, 0.3), (800.0, 0.1)]).unwrap() < 0.0); }
    #[test] fn a_missing_or_far_band_gives_no_value_not_a_nearby_substitute() { assert!(ndvi(&[(670.0, 0.1)]).is_none()); assert!(ndvi(&[(670.0, 0.1), (900.0, 0.5)]).is_none()); }
    #[test] fn negative_bands_or_a_zero_sum_give_no_value() { assert!(ndvi(&[(670.0, -0.1), (800.0, 0.5)]).is_none()); assert!(ndvi(&[(670.0, 0.0), (800.0, 0.0)]).is_none()); }
    #[test] fn the_nearest_band_within_tolerance_is_used() { assert!(ndvi(&[(660.0, 0.1), (690.0, 0.9), (810.0, 0.5)]).is_some()); }
}
