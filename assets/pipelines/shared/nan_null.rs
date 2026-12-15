//! A quantity the source does not state (a continuous joint has no limits) is held as NaN, which JSON writes as `null`; reading it back into a
//! plain number failed, so no graph could be built from such an analysis. These read `null` as NaN again (2026-12-14). Only for quantities
//! already checked against the source: a value that is stated or computable is filled in, never left to this.

use serde::{Deserialize, Deserializer};

pub fn one<'de, D: Deserializer<'de>, T: Deserialize<'de> + From<f32>>(d: D) -> Result<T, D::Error> {
    Ok(Option::<T>::deserialize(d)?.unwrap_or_else(|| T::from(f32::NAN)))
}

pub fn pair<'de, D: Deserializer<'de>>(d: D) -> Result<(f32, f32), D::Error> {
    let [a, b] = many::<D, f32, 2>(d)?;
    Ok((a, b))
}

pub fn many<'de, D: Deserializer<'de>, T: Deserialize<'de> + From<f32> + Copy, const N: usize>(d: D) -> Result<[T; N], D::Error> {
    let v = Vec::<Option<T>>::deserialize(d)?;
    if v.len() != N {
        return Err(serde::de::Error::custom(format!("expected {N} numbers, got {}", v.len())));
    }
    let mut out = [T::from(f32::NAN); N];
    for (o, x) in out.iter_mut().zip(v) {
        if let Some(x) = x {
            *o = x;
        }
    }
    Ok(out)
}

pub fn maybe<'de, D: Deserializer<'de>, T: Deserialize<'de> + From<f32> + Copy, const N: usize>(d: D) -> Result<Option<[T; N]>, D::Error> {
    let v = Option::<Vec<Option<T>>>::deserialize(d)?;
    Ok(match v {
        Some(v) if v.len() == N => {
            let mut out = [T::from(f32::NAN); N];
            for (o, x) in out.iter_mut().zip(v) {
                if let Some(x) = x {
                    *o = x;
                }
            }
            Some(out)
        }
        Some(v) => return Err(serde::de::Error::custom(format!("expected {N} numbers, got {}", v.len()))),
        None => None,
    })
}

/// A list of numbers in which an unknown one is `null` (NaN written as JSON).
pub fn list<'de, D: Deserializer<'de>, T: Deserialize<'de> + From<f32>>(d: D) -> Result<Vec<T>, D::Error> {
    Ok(Vec::<Option<T>>::deserialize(d)?.into_iter().map(|x| x.unwrap_or_else(|| T::from(f32::NAN))).collect())
}
