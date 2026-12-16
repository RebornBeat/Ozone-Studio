//! NATIVE TELEDYNE RDI PD0 READER (2026-12-16; EDITED, not compiled): the WorkHorse ADCP binary ensemble format (`.000`, `.pd0`). Layout from the manufacturer's manual ("WorkHorse Commands and Output Data
//! Format", March 2016, Tables 31-34 and 41; fetched through the download gate and read before use): each ensemble = header (0x7F 0x7F, number of bytes up to the checksum, spare, number of data types, one
//! offset per data type from the ensemble start), the data types (fixed leader 0x0000, variable leader 0x0080, velocity 0x0100, correlation 0x0200, echo intensity 0x0300, percent good 0x0400, status 0x0500, bottom
//! track 0x0600, ...), then a 2-byte checksum.
//!   * CHECKSUM: the manual says "modulo 65535"; the held real file's nine ensembles ALL verify with a 16-bit sum (modulo 65536) and none with 65535: the manual's wording is a slip, recorded as a finding.
//!   * decoded: the fixed leader (system frequency from the configuration bits, beams, cells, cell length, blanking, bin-1 distance, pings, coordinate transform, heading alignment and bias, firmware), the variable
//!     leader per ensemble (ensemble number, RTC, speed of sound, transducer depth, heading, pitch, roll, salinity, temperature), velocity (mm/s, -32768 = bad velocity -> ABSENT, never 0), correlation, echo intensity
//!     and percent good (counts / percent as stored).
//!   * any other data type is KEPT as a listed gap (its id and byte count), never dropped; a bad checksum, a truncated ensemble or stray bytes are listed gaps; the ensemble is still read where its bytes allow.
//!   * the RTC is the instrument's clock: the format does not state a time zone, so none is assumed (no UTC is claimed, and no absolute-time cross-modal link is made from it).
use serde_json::{json, Value};

fn u16le(b: &[u8], o: usize) -> Option<u16> { Some(u16::from_le_bytes([*b.get(o)?, *b.get(o + 1)?])) }
fn i16le(b: &[u8], o: usize) -> Option<i16> { u16le(b, o).map(|v| v as i16) }

pub fn read(b: &[u8]) -> Result<Value, String> {
    if b.len() < 6 || b[0] != 0x7F || b[1] != 0x7F { return Err("not a PD0 file (an ensemble starts with 0x7F 0x7F)".into()); }
    let mut gaps: Vec<String> = Vec::new();
    let mut pos = 0usize;
    let (mut fixed, mut ens): (Option<Value>, Vec<Value>) = (None, Vec::new());
    let (mut vel, mut corr, mut echo, mut pg): (Vec<Value>, Vec<Value>, Vec<Value>, Vec<Value>) = (vec![], vec![], vec![], vec![]);
    let mut bad_sums = 0usize;
    while pos + 6 <= b.len() {
        if b[pos] != 0x7F || b[pos + 1] != 0x7F {
            let skip = b[pos..].windows(2).position(|w| w == [0x7F, 0x7F]).unwrap_or(b.len() - pos);
            gaps.push(format!("{skip} byte(s) at offset {pos} are not an ensemble: kept as a gap")); pos += skip.max(1); continue;
        }
        let len = u16le(b, pos + 2).unwrap_or(0) as usize;
        if len < 6 || pos + len + 2 > b.len() { gaps.push(format!("the ensemble at offset {pos} states {len} bytes but the file ends first: the rest is a gap")); break; }
        let sum = (b[pos..pos + len].iter().map(|&x| x as u32).sum::<u32>() & 0xFFFF) as u16;
        let stated = u16le(b, pos + len).unwrap_or(0);
        if sum != stated { bad_sums += 1; gaps.push(format!("ensemble at offset {pos}: checksum {stated} stated, {sum} computed: read anyway, marked")); }
        let nt = b[pos + 5] as usize;
        let offs: Vec<usize> = (0..nt).filter_map(|i| u16le(b, pos + 6 + 2 * i).map(|o| o as usize)).collect();
        let mut rec = json!({ "offset": pos, "bytes": len, "checksum_ok": sum == stated });
        let (mut ncells, mut nbeams) = (0usize, 0usize);
        if let Some(f) = fixed.as_ref() { ncells = f["cells"].as_u64().unwrap_or(0) as usize; nbeams = f["beams"].as_u64().unwrap_or(0) as usize; }
        for (k, &o) in offs.iter().enumerate() {
            let at = pos + o; let end = offs.get(k + 1).map(|n| pos + n).unwrap_or(pos + len).min(pos + len);
            match u16le(b, at) {
                Some(0x0000) => {
                    if fixed.is_none() {
                        let cfg = u16le(b, at + 4).unwrap_or(0);
                        let freq = match cfg & 0x7 { 0 => 75, 1 => 150, 2 => 300, 3 => 600, 4 => 1200, 5 => 2400, _ => 0 };
                        ncells = b.get(at + 9).copied().unwrap_or(0) as usize; nbeams = b.get(at + 8).copied().unwrap_or(0) as usize;
                        fixed = Some(json!({ "firmware_version": b.get(at + 2), "firmware_revision": b.get(at + 3), "system_configuration": cfg, "system_frequency_khz": if freq > 0 { json!(freq) } else { Value::Null },
                            "beams": nbeams, "cells": ncells, "pings_per_ensemble": u16le(b, at + 10), "cell_length_cm": u16le(b, at + 12), "blank_after_transmit_cm": u16le(b, at + 14),
                            "low_correlation_threshold": b.get(at + 17), "percent_good_minimum": b.get(at + 19), "error_velocity_max_mm_s": u16le(b, at + 20),
                            "time_between_pings": [b.get(at + 22), b.get(at + 23), b.get(at + 24)], "coordinate_transform": b.get(at + 25), "heading_alignment_cdeg": i16le(b, at + 26), "heading_bias_cdeg": i16le(b, at + 28),
                            "sensor_source": b.get(at + 30), "sensors_available": b.get(at + 31), "bin1_distance_cm": u16le(b, at + 32), "transmit_pulse_length_cm": u16le(b, at + 34) }));
                    }
                }
                Some(0x0080) => {
                    rec["ensemble_number"] = json!(u16le(b, at + 2)); rec["rtc_instrument_clock"] = json!(b.get(at + 4..at + 11).map(|x| x.to_vec())); rec["speed_of_sound_m_s"] = json!(u16le(b, at + 14));
                    rec["transducer_depth_dm"] = json!(u16le(b, at + 16)); rec["heading_deg"] = json!(u16le(b, at + 18).map(|v| v as f64 / 100.0)); rec["pitch_deg"] = json!(i16le(b, at + 20).map(|v| v as f64 / 100.0));
                    rec["roll_deg"] = json!(i16le(b, at + 22).map(|v| v as f64 / 100.0)); rec["salinity"] = json!(i16le(b, at + 24)); rec["temperature_c"] = json!(i16le(b, at + 26).map(|v| v as f64 / 100.0));
                }
                Some(0x0100) => { let v: Vec<Value> = (0..ncells * nbeams).map(|i| match i16le(b, at + 2 + 2 * i) { Some(-32768) | None => Value::Null, Some(x) => json!(x) }).collect(); vel.push(Value::from(v)); }
                Some(id @ (0x0200 | 0x0300 | 0x0400)) => { let v: Vec<Value> = (0..ncells * nbeams).filter_map(|i| b.get(at + 2 + i).map(|x| json!(x))).collect(); match id { 0x0200 => corr.push(Value::from(v)), 0x0300 => echo.push(Value::from(v)), _ => pg.push(Value::from(v)) } }
                Some(id) => gaps.push(format!("data type {id:#06x} ({} bytes) at offset {at} is kept as a gap: its content is not decoded here", end.saturating_sub(at))),
                None => gaps.push(format!("a data type offset at {at} runs past the file")),
            }
        }
        ens.push(rec); pos += len + 2;
    }
    if bad_sums > 0 { gaps.push(format!("{bad_sums} ensemble(s) failed the checksum")); }
    gaps.sort(); gaps.dedup();
    Ok(json!({ "format": "Teledyne RDI PD0", "ensembles": ens.len(), "fixed_leader": fixed, "ensemble_records": ens,
        "velocity_mm_s": vel, "correlation": corr, "echo_intensity": echo, "percent_good": pg,
        "velocity_note": "per ensemble: cell-major, `beams` values per cell, in the file's coordinate system (see coordinate_transform); null = the format's bad-velocity mark (-32768), never 0",
        "gaps": gaps }))
}

pub fn describe(v: &Value) -> (String, Vec<String>) {
    let f = &v["fixed_leader"];
    let d = format!("PD0: {} ensemble(s), {} kHz, {} beam(s), {} cell(s) of {} cm, bin 1 at {} cm", v["ensembles"], f["system_frequency_khz"], f["beams"], f["cells"], f["cell_length_cm"], f["bin1_distance_cm"]);
    (d, v["gaps"].as_array().into_iter().flatten().filter_map(|g| g.as_str().map(|s| format!("PD0 gap: {s}"))).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    const F: &str = "/home/rebornbeat/ozone-data/real/sonar_adcp_adp_rdi.000";
    // expected values read from the held file by an INDEPENDENT Python parse (struct.unpack), 2026-12-16: 9 ensembles, 4 beams, 84 cells of 50 cm, bin 1 at 223 cm, speed of sound 1497 m/s, ensemble 1 heading 278.14,
    // pitch 1.42, roll -2.39, temperature 12.06, first cell velocities (34, 35, 5, -18) mm/s; ensemble 9 heading 276.98; every checksum valid as a 16-bit sum
    #[test] fn the_held_real_file_reads_nine_ensembles_each_with_a_valid_checksum_and_no_gap() {
        let Ok(b) = std::fs::read(F) else { return }; let v = read(&b).unwrap();
        assert_eq!(v["ensembles"], 9); assert!(v["ensemble_records"].as_array().unwrap().iter().all(|e| e["checksum_ok"] == true)); assert!(v["gaps"].as_array().unwrap().is_empty(), "{:?}", v["gaps"]);
    }
    #[test] fn the_fixed_leader_states_four_beams_84_cells_of_50_cm_and_bin_one_at_223_cm() {
        let Ok(b) = std::fs::read(F) else { return }; let f = read(&b).unwrap()["fixed_leader"].clone();
        assert_eq!((f["beams"].as_u64(), f["cells"].as_u64(), f["cell_length_cm"].as_u64(), f["bin1_distance_cm"].as_u64()), (Some(4), Some(84), Some(50), Some(223)));
    }
    #[test] fn the_variable_leader_and_first_velocities_match_the_independent_parse() {
        let Ok(b) = std::fs::read(F) else { return }; let v = read(&b).unwrap(); let e = &v["ensemble_records"];
        assert_eq!(e[0]["ensemble_number"], 1); assert!((e[0]["heading_deg"].as_f64().unwrap() - 278.14).abs() < 1e-9); assert!((e[0]["temperature_c"].as_f64().unwrap() - 12.06).abs() < 1e-9);
        assert_eq!(e[0]["speed_of_sound_m_s"], 1497); assert!((e[8]["heading_deg"].as_f64().unwrap() - 276.98).abs() < 1e-9);
        assert_eq!(v["velocity_mm_s"][0][0], 34); assert_eq!(v["velocity_mm_s"][0][3], -18);
    }
    #[test] fn a_bad_checksum_is_read_and_marked_not_refused() {
        let Ok(mut b) = std::fs::read(F) else { return }; let n = u16le(&b, 2).unwrap() as usize; b[n] ^= 0xFF;
        let v = read(&b).unwrap(); assert_eq!(v["ensemble_records"][0]["checksum_ok"], false); assert_eq!(v["ensembles"], 9);
    }
    #[test] fn stray_bytes_between_ensembles_are_a_listed_gap() { let Ok(b) = std::fs::read(F) else { return }; let n = u16le(&b, 2).unwrap() as usize + 2; let mut c = b[..n].to_vec(); c.extend_from_slice(&[1, 2, 3]); c.extend_from_slice(&b[n..]); let v = read(&c).unwrap(); assert_eq!(v["ensembles"], 9); assert!(v["gaps"].as_array().unwrap().iter().any(|g| g.as_str().unwrap().contains("not an ensemble"))); }
    #[test] fn a_file_that_is_not_pd0_is_named() { assert!(read(b"hello world").is_err()); }
}
