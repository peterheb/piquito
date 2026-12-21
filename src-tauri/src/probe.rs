//! The speed probe (libpiquito's core/probe.h): each transcriber's speed on
//! this device, estimated from short runs of the engine's own kernels, in
//! about 0.05 s on an M4 Pro's CPU and 0.15 s on a Pi's (docs/PROBE.md), with
//! no model downloaded. editions::speed takes it over models.json's figure
//! for a model run from its CPU edition, whose class figure is the class's
//! slowest device's (the computer class's is a Surface Pro 8's), and the
//! lists weigh it against the fastest model's (editions::hybrid_bolts).
//!
//! It runs once, on a thread of its own, and its answer is kept in the models
//! folder (speeds.json, beside refusals.json, which every platform's core
//! keeps there) with what it was measured under: the engine's version, its
//! CPU backend, the GPU the probe measures on (engine::probe_gpu) and the
//! logical CPUs. A later start with the
//! same four reads it back rather than probing again, so the lists do not
//! move with the probe's run-to-run spread (about 15% on a Mac in use) and
//! a sleeping laptop GPU is not woken. Until it is done, and where it fails,
//! the lists keep models.json's figures.

use crate::editions::Probed;
use crate::engine;
use serde::{Deserialize, Serialize};
use std::ffi::CStr;
use std::os::raw::{c_char, c_int};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// core/probe.h's PK_PROBE_MAX
const MAX: usize = 16;

/// pk_probe_est, field for field
#[repr(C)]
#[derive(Clone, Copy)]
struct RawEst {
    model: *const c_char,
    x: f64,
    cpu_x: f64,
    gpu_x: f64,
    encoder: f64,
    decoder: f64,
    bolts: c_int,
    runs_well: c_int,
}

/// pk_probe_rates, field for field
#[repr(C)]
#[derive(Clone, Copy)]
struct RawRates {
    q8_gmac_s: f64,
    att_gfmac_s: f64,
    vec_ms_l128: f64,
    ga_ms_l128: f64,
    sub_ms_s: f64,
    dec_gb_s: f64,
    dec_xatt_ms: f64,
    dec_threads: c_int,
}

/// pk_probe_result, field for field
#[repr(C)]
struct RawResult {
    est: [RawEst; MAX],
    n: c_int,
    rates: RawRates,
    seconds: f64,
    cpu_seconds: f64,
    gpu_seconds: f64,
    gpu_gmac: f64,
    gpu_vram: u64,
    gpu_active: c_int,
    gpu: [c_char; 160],
    gpu_tier: [c_char; 64],
    backend: [c_char; 96],
    threads: c_int,
    lanes: c_int,
}

extern "C" {
    fn pk_probe(
        gpu: c_int,
        threads: c_int,
        out: *mut RawResult,
        err: *mut c_char,
        errlen: usize,
    ) -> c_int;
    fn pk_probe_gpu(r: *mut RawResult) -> c_int;
    fn pk_probe_result_size() -> usize;
}

/// Whether RawResult is pk_probe_result's size as the vendored libpiquito
/// was built (pk_probe_result_size): a field added to one and not the other
/// would have pk_probe write past this side's struct, so run skips the
/// probe where they differ, and a test holds them equal.
fn same_layout() -> bool {
    let size = unsafe { pk_probe_result_size() };
    size == std::mem::size_of::<RawResult>()
}

/// What the probe measured, as kept in speeds.json: under what (key), and
/// each transcriber's speed.
#[derive(Serialize, Deserialize)]
struct Kept {
    key: String,
    speeds: Vec<Probed>,
}

/// The speeds measured in this run of the app, or read back: empty until then.
fn now() -> &'static Mutex<Vec<Probed>> {
    static NOW: OnceLock<Mutex<Vec<Probed>>> = OnceLock::new();
    NOW.get_or_init(|| Mutex::new(Vec::new()))
}

/// The speeds the probe has measured here so far, none before it is done.
pub fn speeds() -> Vec<Probed> {
    now().lock().map(|v| v.clone()).unwrap_or_default()
}

fn kept_in(dir: &Path) -> PathBuf {
    dir.join("speeds.json")
}

/// What a measurement holds for: the engine (its version), the CPU's kernels
/// it times (backend), the GPU the probe measures a transcriber on
/// (engine::probe_gpu: CUDA's or Vulkan's, its device and tier) and the
/// logical CPUs. A new one of any measures again.
fn key() -> String {
    let (on, g) = engine::probe_gpu();
    let gpu = if on {
        format!("{} {} {}", g.api, g.device, g.tier)
    } else {
        String::from("no gpu")
    };
    let cores = std::thread::available_parallelism().map_or(0, |n| n.get());
    format!(
        "{} | {} | {gpu} | {cores} cpus",
        engine::version(),
        engine::backend()
    )
}

/// The estimates of r, those that are speeds
fn speeds_of(r: &RawResult) -> Vec<Probed> {
    let n = (r.n.max(0) as usize).min(MAX);
    r.est[..n]
        .iter()
        .filter(|e| !e.model.is_null() && e.x.is_finite() && e.x > 0.0)
        .map(|e| Probed {
            model: unsafe { CStr::from_ptr(e.model) }
                .to_string_lossy()
                .into_owned(),
            x: e.x,
        })
        .collect()
}

fn set(v: Vec<Probed>) {
    if let Ok(mut now) = now().lock() {
        *now = v;
    }
}

/// Starts the probe for dir, the models folder, once a run of the app, on a
/// thread of its own (run). Never waits for it.
pub fn start(dir: &Path) {
    static STARTED: OnceLock<()> = OnceLock::new();
    if STARTED.set(()).is_err() {
        return;
    }
    let dir = dir.to_path_buf();
    let _ = std::thread::Builder::new()
        .name("probe".into())
        .spawn(move || run(&dir));
}

/// The probe's speeds for dir, the models folder, made speeds()' answer:
/// its kept answer where that holds for this device as it is (key), else
/// measured, the CPU's first and then, where a transcriber is given the
/// GPU, the GPU's, as core/probe.h advises, and kept. Nothing where the
/// probe fails, or where this side's RawResult is not the library's
/// (same_layout).
fn run(dir: &Path) {
    let key = key();
    let kept: Option<Kept> = std::fs::read(kept_in(dir))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok());
    if let Some(k) = kept.filter(|k| k.key == key && !k.speeds.is_empty()) {
        set(k.speeds);
        return;
    }
    if !same_layout() {
        return;
    }
    let mut r: Box<RawResult> = Box::new(unsafe { std::mem::zeroed() });
    let mut err = [0 as c_char; 256];
    if unsafe { pk_probe(0, 0, &mut *r, err.as_mut_ptr(), err.len()) } != 0 {
        return;
    }
    let cpu = speeds_of(&r);
    if cpu.is_empty() {
        return;
    }
    set(cpu.clone());
    let speeds = if engine::probe_gpu().0 {
        unsafe { pk_probe_gpu(&mut *r) };
        let gpu = speeds_of(&r);
        if gpu.is_empty() {
            cpu
        } else {
            set(gpu.clone());
            gpu
        }
    } else {
        cpu
    };
    let _ = std::fs::create_dir_all(dir);
    if let Ok(b) = serde_json::to_vec_pretty(&Kept { key, speeds }) {
        let _ = std::fs::write(kept_in(dir), b);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RawResult is pk_probe_result field for field: the same size as the
    /// vendored libpiquito's, or a field was added on one side only.
    #[test]
    fn raw_result_is_the_librarys() {
        assert_eq!(
            unsafe { pk_probe_result_size() },
            std::mem::size_of::<RawResult>()
        );
        assert!(same_layout());
    }

    /// The probe measures each catalog transcriber here and keeps the answer
    /// under this device's key; the next run reads it back rather than
    /// measuring again, and one kept under another key is measured anew.
    #[test]
    fn measures_once_and_reads_back() {
        let dir = std::env::temp_dir().join(format!("piquito-probe-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        run(&dir);
        let first = speeds();
        for m in [
            "parakeet-ultra",
            "gigaam-multilingual-v2",
            "cohere-transcribe-2.0-nano",
            "cohere-transcribe-2.0",
        ] {
            assert!(
                first.iter().any(|p| p.model == m && p.x > 0.0),
                "{m}: {first:?}"
            );
        }
        let kept: Kept = serde_json::from_slice(&std::fs::read(kept_in(&dir)).unwrap()).unwrap();
        assert_eq!(kept.key, key());
        // read back: the same speeds, though a second measurement would differ
        let marked = Kept {
            key: key(),
            speeds: vec![Probed {
                model: "parakeet-ultra".into(),
                x: 1.5,
            }],
        };
        std::fs::write(kept_in(&dir), serde_json::to_vec(&marked).unwrap()).unwrap();
        run(&dir);
        assert_eq!(speeds(), marked.speeds);
        // another device's: measured anew
        let other = Kept {
            key: "another device".into(),
            ..marked
        };
        std::fs::write(kept_in(&dir), serde_json::to_vec(&other).unwrap()).unwrap();
        run(&dir);
        assert!(speeds().len() >= 4);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
