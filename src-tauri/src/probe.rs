//! The speed probe (libpiquito's core/probe.h): each transcriber's speed on
//! this device, estimated from short runs of the engine's own kernels, in
//! about 0.05 s on an M4 Pro's CPU and 0.15 s on a Pi's (docs/PROBE.md), with
//! no model downloaded. editions::speed takes it over models.json's figure
//! for a model run from its CPU edition, whose class figure is the class's
//! slowest device's (the computer class's is a Surface Pro 8's), and the
//! lists weigh it against the fastest model's (editions::hybrid_bolts).
//!
//! Its answer is kept in the models folder (speeds.json, beside
//! refusals.json, which every platform's core keeps there) with what it was
//! measured under: the engine's version, its CPU backend, the GPU the probe
//! measures on (engine::probe_gpu) and the logical CPUs. A later start with
//! the same four reads it back rather than measuring again, so the lists do
//! not move with the probe's run-to-run spread (about 15% on a Mac in use).
//!
//! Two ways in. load, which a list's ranking calls (main.rs's ranked,
//! android.rs's Engine.ranked, ios.rs's pkapp_ranked), only reads the kept
//! answer back. measure, which runs once a launch on the thread that gave
//! the models folder its records (editions::adopt), measures where nothing
//! kept holds: after those records, so that it times a CPU nothing else of
//! the app's is using, and never on a thread that draws a window. Each
//! answer is made speeds()' once, whole: the GPU's where one is measured,
//! never the CPU's alone first. Each one counts (generation) and is told
//! (on_publish: main.rs's "speeds" event), so that a list ranked before it
//! is ranked again; Android and iOS compare the count when a model list
//! opens and when the app comes back. Until then, and where the probe
//! fails, the lists keep models.json's figures.

use crate::editions::Probed;
use crate::engine;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::ffi::CStr;
use std::os::raw::{c_char, c_int};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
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

/// The speeds the probe has given in this run, read back or measured: none
/// before.
pub fn speeds() -> Vec<Probed> {
    now().lock().map(|v| v.clone()).unwrap_or_default()
}

static GENERATION: AtomicU64 = AtomicU64::new(0);

/// How many answers speeds() has had in this run: 0 before the first. A list
/// ranked under an older count is ranked again.
pub fn generation() -> u64 {
    GENERATION.load(Ordering::SeqCst)
}

type Listener = Box<dyn Fn() + Send + Sync>;

fn listener() -> &'static OnceLock<Listener> {
    static TELL: OnceLock<Listener> = OnceLock::new();
    &TELL
}

/// f, called on the probe's thread each time speeds() has a new answer:
/// main.rs's, which tells the window to rank its lists again. Set once, the
/// first call's.
pub fn on_publish(f: impl Fn() + Send + Sync + 'static) {
    let _ = listener().set(Box::new(f));
}

/// v made speeds()' answer, counted and told
fn publish(v: Vec<Probed>) {
    if let Ok(mut now) = now().lock() {
        *now = v;
    }
    GENERATION.fetch_add(1, Ordering::SeqCst);
    if let Some(tell) = listener().get() {
        tell();
    }
}

fn kept_in(dir: &Path) -> PathBuf {
    dir.join("speeds.json")
}

/// What a measurement holds for: the engine (its version), the CPU's kernels
/// it times (backend), the GPU the probe measures a transcriber on
/// (engine::probe_gpu: CUDA's or Vulkan's, its device and tier) and the
/// logical CPUs. A new one of any measures again. Asked once a run.
fn key() -> &'static str {
    static KEY: OnceLock<String> = OnceLock::new();
    KEY.get_or_init(|| {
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
    })
}

/// The speeds kept in dir, where they hold for this device as it is (key)
fn kept(dir: &Path) -> Option<Vec<Probed>> {
    let k: Kept = serde_json::from_slice(&std::fs::read(kept_in(dir)).ok()?).ok()?;
    (k.key == key() && !k.speeds.is_empty()).then_some(k.speeds)
}

/// For each models folder, whether load found its kept answer
fn loaded() -> &'static Mutex<HashMap<PathBuf, bool>> {
    static LOADED: OnceLock<Mutex<HashMap<PathBuf, bool>>> = OnceLock::new();
    LOADED.get_or_init(|| Mutex::new(HashMap::new()))
}

/// The speeds kept in dir, the models folder, made speeds()' answer where
/// they hold for this device (kept); whether they did. Never measures: a
/// list that comes before the models folder's records (editions::adopt)
/// reads, and measure, after them, measures. Reads once a run: the file
/// changes only where this run measures, which gives its own answer.
/// Nothing where this side's RawResult is not the library's (same_layout),
/// as measured does: the lists keep models.json's figures there, kept ones
/// included.
pub fn load(dir: &Path) -> bool {
    load_if(dir, same_layout())
}

/// load, where same says whether this side's RawResult is the library's
fn load_if(dir: &Path, same: bool) -> bool {
    if !same {
        return false;
    }
    let Ok(mut loaded) = loaded().lock() else {
        return false;
    };
    if let Some(&found) = loaded.get(dir) {
        return found;
    }
    let found = match kept(dir) {
        Some(speeds) => {
            publish(speeds);
            true
        }
        None => false,
    };
    loaded.insert(dir.to_path_buf(), found);
    found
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

/// The probe's estimates here, measured: the CPU's, then, where the probe
/// measures a GPU (engine::probe_gpu), the GPU's over them, as core/probe.h
/// advises. None where the probe fails, or where this side's RawResult is
/// not the library's (same_layout).
fn measured() -> Option<Vec<Probed>> {
    if !same_layout() {
        return None;
    }
    let mut r: Box<RawResult> = Box::new(unsafe { std::mem::zeroed() });
    let mut err = [0 as c_char; 256];
    if unsafe { pk_probe(0, 0, &mut *r, err.as_mut_ptr(), err.len()) } != 0 {
        return None;
    }
    let cpu = speeds_of(&r);
    if cpu.is_empty() {
        return None;
    }
    if !engine::probe_gpu().0 {
        return Some(cpu);
    }
    unsafe { pk_probe_gpu(&mut *r) };
    let gpu = speeds_of(&r);
    Some(if gpu.is_empty() { cpu } else { gpu })
}

/// The probe's speeds for dir, the models folder, made speeds()' answer
/// once a run: its kept answer where one holds (load), else measured
/// (measured) and kept. On the caller's thread, which is the one that gave
/// the folder its records (editions::adopt) and so never one that draws a
/// window: the measurement comes after them and nothing of the app's runs
/// beside it. Nothing where the probe fails.
pub fn measure(dir: &Path) {
    static DONE: OnceLock<Mutex<Vec<PathBuf>>> = OnceLock::new();
    {
        let Ok(mut done) = DONE.get_or_init(|| Mutex::new(Vec::new())).lock() else {
            return;
        };
        if done.iter().any(|d| d == dir) {
            return;
        }
        done.push(dir.to_path_buf());
    }
    if load(dir) {
        return;
    }
    let Some(speeds) = measured() else {
        return;
    };
    publish(speeds.clone());
    let _ = std::fs::create_dir_all(dir);
    if let Ok(b) = serde_json::to_vec_pretty(&Kept {
        key: key().to_string(),
        speeds,
    }) {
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

    /// probe's tests change speeds() for the whole process: one at a time
    fn serial() -> std::sync::MutexGuard<'static, ()> {
        static ONE: Mutex<()> = Mutex::new(());
        ONE.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("piquito-probe-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// The probe measures each catalog transcriber here once a run and
    /// keeps the answer under this device's key, published whole and once;
    /// a second measure of the folder does nothing.
    #[test]
    fn measures_once_and_keeps() {
        let _one = serial();
        let dir = folder("measure");
        let before = generation();
        measure(&dir);
        assert_eq!(generation(), before + 1, "one answer, the final one");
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
        // the kept figures are the published ones, to serde_json's parse of
        // a float, which may come back one ulp off
        assert_eq!(kept.speeds.len(), first.len());
        for (k, f) in kept.speeds.iter().zip(&first) {
            assert!(
                k.model == f.model && (k.x - f.x).abs() <= f.x * 1e-12,
                "{k:?} {f:?}"
            );
        }
        measure(&dir);
        assert_eq!(generation(), before + 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A list ranked before the models folder's records (the phones' first
    /// refresh, Engine.ranked and pkapp_ranked; main.rs's ranked) reads the
    /// kept speeds back and measures nothing: the marked figures, which no
    /// measurement gives, are speeds()' answer. A folder with nothing kept,
    /// or kept under another key, gives none and is not measured (no
    /// speeds.json written).
    #[test]
    fn an_early_list_reads_the_kept_speeds_without_measuring() {
        let _one = serial();
        let dir = folder("early");
        let marked = Kept {
            key: key().to_string(),
            speeds: vec![Probed {
                model: "parakeet-ultra".into(),
                x: 1.5,
            }],
        };
        std::fs::write(kept_in(&dir), serde_json::to_vec(&marked).unwrap()).unwrap();
        let before = generation();
        assert!(load(&dir));
        assert_eq!(speeds(), marked.speeds);
        assert_eq!(generation(), before + 1);
        // read once: the folder's answer is not read or published again
        assert!(load(&dir));
        assert_eq!(generation(), before + 1);
        // measure after the records: the kept answer holds, nothing measured
        measure(&dir);
        assert_eq!(speeds(), marked.speeds);
        assert_eq!(generation(), before + 1);
        let _ = std::fs::remove_dir_all(&dir);

        let empty = folder("early-empty");
        assert!(!load(&empty));
        assert!(!kept_in(&empty).exists(), "load measured");
        assert_eq!(generation(), before + 1);
        let _ = std::fs::remove_dir_all(&empty);

        let other = folder("early-other");
        let elsewhere = Kept {
            key: "another device".into(),
            ..marked
        };
        std::fs::write(kept_in(&other), serde_json::to_vec(&elsewhere).unwrap()).unwrap();
        assert!(!load(&other));
        assert_eq!(generation(), before + 1);
        let _ = std::fs::remove_dir_all(&other);
    }

    /// Where this side's RawResult is not the library's, load publishes
    /// nothing, kept speeds under this device's key included, and the lists
    /// keep models.json's figures, as where measured skips the probe.
    #[test]
    fn a_different_layout_reads_nothing_back() {
        let _one = serial();
        let dir = folder("layout");
        let marked = Kept {
            key: key().to_string(),
            speeds: vec![Probed {
                model: "parakeet-ultra".into(),
                x: 0.25, // a mark no other test publishes
            }],
        };
        std::fs::write(kept_in(&dir), serde_json::to_vec(&marked).unwrap()).unwrap();
        let before = generation();
        assert!(!load_if(&dir, false));
        assert_eq!(generation(), before);
        assert_ne!(speeds(), marked.speeds);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// on_publish's listener hears each answer
    #[test]
    fn an_answer_is_told() {
        let _one = serial();
        static HEARD: AtomicU64 = AtomicU64::new(0);
        on_publish(|| {
            HEARD.fetch_add(1, Ordering::SeqCst);
        });
        let heard = HEARD.load(Ordering::SeqCst);
        publish(vec![Probed {
            model: "parakeet-ultra".into(),
            x: 2.0,
        }]);
        assert_eq!(HEARD.load(Ordering::SeqCst), heard + 1);
    }
}
