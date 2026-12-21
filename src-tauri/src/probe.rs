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
//! measured under: the engine's version, its CPU backend and the logical
//! CPUs (key), and the GPU the probe measures on, its API, device, tier and
//! driver (engine::probe_gpu_raw; Basis.gpu). A later start with the same
//! reads it back rather than measuring again, so the lists do not move with
//! the probe's run-to-run spread (about 15% on a Mac in use), and a new
//! driver or ICD measures again. Not the GPU's free memory, which decides which models fit it (core/
//! probe.h, pk_probe_apply_gpu) but moves from launch to launch with what
//! else holds the GPU (a GB10's vLLM worker leaves about 9.2 GB, and that
//! moves): a key holding it would almost never match. The answer is kept
//! from before that fit too (Basis), and measure fits it again against the
//! bytes free then, as the runtime does when it opens a model.
//!
//! Two ways in. load, which a list's ranking calls (main.rs's ranked,
//! android.rs's Engine.ranked, ios.rs's pkapp_ranked), only reads the kept
//! answer back, as it was last fitted, where the key holds: it never asks
//! the GPU, whose driver's first call opens CUDA and Vulkan (0.35 to 0.39 s
//! on a GB10, engine::gpu), so its answer is provisional. measure, which
//! runs once a launch on the thread that gave the models folder its
//! records (editions::adopt), asks the GPU: where the kept answer was
//! measured on it, it fits it again against the GPU's free bytes and
//! publishes it anew only where a model moves between GPU and CPU; where
//! nothing kept holds, or it was measured on another GPU or driver, it
//! measures, after those records, so that it times a CPU nothing else of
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

/// pk_probe_rates, field for field; kept as it is in speeds.json (Basis)
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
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
    fn pk_probe_apply_gpu(r: *mut RawResult, gi: *const engine::RawGpu, vram_bytes: u64);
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

/// What the probe measured, as kept in speeds.json: under what (key), each
/// transcriber's speed as last fitted to the GPU's free bytes (speeds), the
/// models that fit put on the GPU (on_gpu), and what that fit was made from
/// (basis), which measure fits again at each launch.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct Kept {
    key: String,
    speeds: Vec<Probed>,
    on_gpu: Vec<String>,
    basis: Basis,
}

/// What pk_probe_apply_gpu reads of a CPU-probed result and its GPU (core/
/// probe.h): each estimate's model, cpu_x and decoder, the kernel rates,
/// and the GPU as pk_probe_gpu_info gave it, none where it gave none. It
/// rebuilds the result from these and fits it again (fit); the GPU's rate
/// stays the one measured, so a speed moves only where a model does.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct Basis {
    cpu: Vec<CpuEst>,
    rates: RawRates,
    gpu: Option<KeptGpu>,
}

/// An estimate as Basis keeps it
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct CpuEst {
    model: String,
    cpu_x: f64,
    decoder: f64,
}

/// pk_gpu_info as Basis keeps it, field for field
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct KeptGpu {
    status: i32,
    api: String,
    device: String,
    driver: String,
    tier: String,
    reason: String,
    gpu_gmac: f64,
    cpu_gmac: f64,
    exact: i32,
    asr: i32,
    diar: i32,
}

impl KeptGpu {
    fn of(g: &engine::RawGpu) -> KeptGpu {
        KeptGpu {
            status: g.status,
            api: engine::c_text(&g.api),
            device: engine::c_text(&g.device),
            driver: engine::c_text(&g.driver),
            tier: engine::c_text(&g.tier),
            reason: engine::c_text(&g.reason),
            gpu_gmac: g.gpu_gmac,
            cpu_gmac: g.cpu_gmac,
            exact: g.exact,
            asr: g.asr,
            diar: g.diar,
        }
    }

    fn raw(&self) -> engine::RawGpu {
        let mut g: engine::RawGpu = unsafe { std::mem::zeroed() };
        g.status = self.status;
        engine::put_c_text(&mut g.api, &self.api);
        engine::put_c_text(&mut g.device, &self.device);
        engine::put_c_text(&mut g.driver, &self.driver);
        engine::put_c_text(&mut g.tier, &self.tier);
        engine::put_c_text(&mut g.reason, &self.reason);
        g.gpu_gmac = self.gpu_gmac;
        g.cpu_gmac = self.cpu_gmac;
        g.exact = self.exact;
        g.asr = self.asr;
        g.diar = self.diar;
        g
    }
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

/// What a measurement holds for besides its GPU: the engine (its version),
/// the CPU's kernels it times (backend) and the logical CPUs; a new one of
/// any measures again. All known without asking the GPU, so that a list's
/// ranking can check it (load); the GPU is measure's to check (same_gpu).
fn key() -> String {
    let cores = std::thread::available_parallelism().map_or(0, |n| n.get());
    format!(
        "{} | {} | {cores} cpus",
        engine::version(),
        engine::backend()
    )
}

/// The GPU the probe measures a transcriber on, as it is now, and the bytes
/// it has free (engine::probe_gpu_raw). The first call in a run wakes the
/// GPU's driver (0.35 to 0.39 s on a GB10), so only measure asks, on the
/// thread after adopt: never load, which a window's thread may call.
type GpuNow = (bool, engine::RawGpu, u64);

fn gpu_now() -> GpuNow {
    #[cfg(test)]
    tests::GPU_READS.fetch_add(1, Ordering::SeqCst);
    engine::probe_gpu_raw()
}

/// Whether a kept answer measured on kept (Basis.gpu) holds for now, the GPU
/// the probe measures on in this run: the same API, device, tier and driver
/// (pk_probe_gpu_info's), so that a new driver or ICD measures again; or
/// none then and none now.
fn same_gpu(kept: &Option<KeptGpu>, now: &Option<KeptGpu>) -> bool {
    match (kept, now) {
        (None, None) => true,
        (Some(k), Some(n)) => {
            (&k.api, &k.device, &k.tier, &k.driver) == (&n.api, &n.device, &n.tier, &n.driver)
        }
        _ => false,
    }
}

/// What is kept in dir, where it holds for this engine and CPU (key)
fn kept(dir: &Path) -> Option<Kept> {
    let k: Kept = serde_json::from_slice(&std::fs::read(kept_in(dir)).ok()?).ok()?;
    (k.key == key() && !k.speeds.is_empty()).then_some(k)
}

/// k written to dir's speeds.json
fn keep(dir: &Path, k: &Kept) {
    let _ = std::fs::create_dir_all(dir);
    if let Ok(b) = serde_json::to_vec_pretty(k) {
        let _ = std::fs::write(kept_in(dir), b);
    }
}

/// For each models folder, whether load found its kept answer
fn loaded() -> &'static Mutex<HashMap<PathBuf, bool>> {
    static LOADED: OnceLock<Mutex<HashMap<PathBuf, bool>>> = OnceLock::new();
    LOADED.get_or_init(|| Mutex::new(HashMap::new()))
}

/// The speeds kept in dir, the models folder, made speeds()' answer where
/// they hold for this engine and CPU (kept); whether they did. Never
/// measures, and never asks the GPU: a list that comes before the models
/// folder's records (editions::adopt) reads, and measure, after them, checks
/// the GPU they were measured on and replaces them where it is not this
/// one. Reads once a run: the file changes only where this run measures,
/// which gives its own answer.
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
        Some(k) => {
            publish(k.speeds);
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

/// The probe's CPU estimates here, measured, with gpu, the GPU it measures
/// a transcriber on (gpu_now), as fit takes them. None where the probe
/// fails, or where this side's RawResult is not the library's (same_layout).
fn measured(gpu: Option<KeptGpu>) -> Option<Basis> {
    if !same_layout() {
        return None;
    }
    let mut r: Box<RawResult> = Box::new(unsafe { std::mem::zeroed() });
    let mut err = [0 as c_char; 256];
    if unsafe { pk_probe(0, 0, &mut *r, err.as_mut_ptr(), err.len()) } != 0 {
        return None;
    }
    let n = (r.n.max(0) as usize).min(MAX);
    let cpu: Vec<CpuEst> = r.est[..n]
        .iter()
        .filter(|e| !e.model.is_null())
        .map(|e| CpuEst {
            model: unsafe { CStr::from_ptr(e.model) }
                .to_string_lossy()
                .into_owned(),
            cpu_x: e.cpu_x,
            decoder: e.decoder,
        })
        .collect();
    if speeds_of(&r).is_empty() {
        return None;
    }
    Some(Basis {
        cpu,
        rates: r.rates,
        gpu,
    })
}

/// b's speeds where the GPU has free bytes free, and the models that fit
/// it put on it: b's result rebuilt and fitted by the library's own rule
/// (pk_probe_apply_gpu, the runtime's: the weights and headroom against
/// 85% of the free bytes, per API and tier), the CPU's estimates alone
/// where b has no GPU. None where this side's RawResult is not the
/// library's (same_layout).
fn fit(b: &Basis, free: u64) -> Option<(Vec<Probed>, Vec<String>)> {
    if !same_layout() {
        return None;
    }
    let names: Vec<std::ffi::CString> = b
        .cpu
        .iter()
        .take(MAX)
        .map(|e| std::ffi::CString::new(e.model.as_str()).ok())
        .collect::<Option<_>>()?;
    let mut r: Box<RawResult> = Box::new(unsafe { std::mem::zeroed() });
    for (i, (e, name)) in b.cpu.iter().zip(&names).enumerate() {
        r.est[i].model = name.as_ptr();
        r.est[i].cpu_x = e.cpu_x;
        r.est[i].x = e.cpu_x;
        r.est[i].decoder = e.decoder;
    }
    r.n = names.len() as c_int;
    r.rates = b.rates;
    if let Some(g) = &b.gpu {
        let g = g.raw();
        unsafe { pk_probe_apply_gpu(&mut *r, &g, free) };
    }
    let speeds = speeds_of(&r);
    let on_gpu = r.est[..names.len()]
        .iter()
        .zip(&names)
        .filter(|(e, _)| e.gpu_x > 0.0)
        .map(|(_, n)| n.to_string_lossy().into_owned())
        .collect();
    // the estimates point into names until here
    drop(names);
    Some((speeds, on_gpu))
}

/// The probe's speeds for dir, the models folder, made speeds()' answer
/// once a run: its kept answer where one holds (load) and was measured on
/// this GPU and driver (same_gpu), fitted again against the bytes the GPU
/// has free now, else measured (measured), fitted and kept. On the caller's
/// thread, which is the one that gave the folder its records
/// (editions::adopt) and so never one that draws a window: it asks the GPU
/// (gpu_now), and the measurement comes after the records with nothing of
/// the app's beside it. Nothing new where the probe fails, and a kept answer
/// load gave for another GPU or driver withdrawn: the lists go back to
/// models.json's figures.
pub fn measure(dir: &Path) {
    measure_with(dir, &gpu_now)
}

/// measure, where gpu asks for the GPU as it is now (gpu_now)
fn measure_with(dir: &Path, gpu: &dyn Fn() -> GpuNow) {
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
    // what a list would read, if none has: the folder is read once a run
    let found = load(dir);
    if !same_layout() {
        return;
    }
    let (on, g, free) = gpu();
    let now = on.then(|| KeptGpu::of(&g));
    if let Some(k) = kept(dir).filter(|k| found && same_gpu(&k.basis.gpu, &now)) {
        refit(dir, k, free);
        return;
    }
    let bytes = if now.is_some() { free } else { 0 };
    let fitted = measured(now).and_then(|basis| {
        let (speeds, on_gpu) = fit(&basis, bytes)?;
        (!speeds.is_empty()).then_some(Kept {
            key: key(),
            speeds,
            on_gpu,
            basis,
        })
    });
    match fitted {
        Some(k) => {
            publish(k.speeds.clone());
            keep(dir, &k);
        }
        // the answer load gave was another GPU's or driver's
        None if found => publish(Vec::new()),
        None => {}
    }
}

/// k, read back and published as it was last fitted (load), fitted again
/// against the bytes the GPU has free now, as the runtime decides when it
/// opens a model: published anew, and kept, only where a model has moved
/// between GPU and CPU. Without a GPU nothing can move.
fn refit(dir: &Path, k: Kept, free: u64) {
    if k.basis.gpu.is_none() {
        return;
    }
    let Some((speeds, on_gpu)) = fit(&k.basis, free) else {
        return;
    };
    if on_gpu == k.on_gpu || speeds.is_empty() {
        return;
    }
    publish(speeds.clone());
    keep(
        dir,
        &Kept {
            speeds,
            on_gpu,
            ..k
        },
    );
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

    /// How many times this process has asked the GPU (gpu_now)
    pub(super) static GPU_READS: AtomicU64 = AtomicU64::new(0);

    /// No GPU, as gpu_now answers where the probe measures none
    fn no_gpu() -> GpuNow {
        (false, unsafe { std::mem::zeroed() }, 0)
    }

    /// probe's tests change speeds() for the whole process: one at a time
    fn serial() -> std::sync::MutexGuard<'static, ()> {
        static ONE: Mutex<()> = Mutex::new(());
        ONE.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A kept answer of one model's speed, x, no measurement gives, with no
    /// GPU: what load reads back as it is
    fn marked(x: f64) -> Kept {
        let speeds = vec![Probed {
            model: "parakeet-ultra".into(),
            x,
        }];
        Kept {
            key: key(),
            speeds,
            on_gpu: vec![],
            basis: Basis {
                cpu: vec![CpuEst {
                    model: "parakeet-ultra".into(),
                    cpu_x: x,
                    decoder: 0.0,
                }],
                rates: unsafe { std::mem::zeroed() },
                gpu: None,
            },
        }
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
        let reads = GPU_READS.load(Ordering::SeqCst);
        measure(&dir);
        assert_eq!(generation(), before + 1, "one answer, the final one");
        assert_eq!(
            GPU_READS.load(Ordering::SeqCst),
            reads + 1,
            "measure asks the GPU"
        );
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
        // the kept figures are the published ones, bit for bit
        // (Cargo.toml's float_roundtrip)
        assert_eq!(kept.speeds, first);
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
        let marked = marked(1.5);
        std::fs::write(kept_in(&dir), serde_json::to_vec(&marked).unwrap()).unwrap();
        let before = generation();
        assert!(load(&dir));
        assert_eq!(speeds(), marked.speeds);
        assert_eq!(generation(), before + 1);
        // read once: the folder's answer is not read or published again
        assert!(load(&dir));
        assert_eq!(generation(), before + 1);
        // measure after the records: the kept answer holds, nothing measured
        measure_with(&dir, &no_gpu);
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
        // a mark no other test publishes
        let marked = marked(0.25);
        std::fs::write(kept_in(&dir), serde_json::to_vec(&marked).unwrap()).unwrap();
        let before = generation();
        assert!(!load_if(&dir, false));
        assert_eq!(generation(), before);
        assert_ne!(speeds(), marked.speeds);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A kept answer measured on a GPU is fitted again after the records
    /// against the bytes free then, as the runtime decides when it opens a
    /// model: with the bytes it was fitted against nothing moves and the
    /// count stays put; with less, the 2B (2136 MiB on a Tier 2 GPU, past
    /// 85% of 2 GiB; probecheck's 3c) goes back to its CPU speed, Ultra and
    /// nano stay on the GPU, the answer is published once more and kept.
    /// This device's CPU estimates, a made-up Tier 2 Vulkan GPU's rate.
    #[test]
    fn a_kept_answer_is_fitted_again_to_the_free_memory() {
        let _one = serial();
        let mut basis = measured(None).expect("the probe measures here");
        basis.gpu = Some(KeptGpu {
            status: 3, // PK_GPU_ACTIVE
            api: "vulkan".into(),
            device: "a discrete GPU".into(),
            driver: "Vulkan 1.4 (discrete)".into(),
            tier: "tier2-q8 (dot4x8, exact)".into(),
            reason: String::new(),
            gpu_gmac: 20000.0,
            cpu_gmac: 0.0,
            exact: 1,
            asr: 1,
            diar: 1,
        });
        const MIB: u64 = 1 << 20;
        let (fitted, on_gpu) = fit(&basis, 3072 * MIB).unwrap();
        for m in [
            "parakeet-ultra",
            "cohere-transcribe-2.0-nano",
            "cohere-transcribe-2.0",
        ] {
            assert!(on_gpu.iter().any(|g| g == m), "{m} fits 3 GiB: {on_gpu:?}");
        }
        let k = Kept {
            key: key(),
            speeds: fitted,
            on_gpu,
            basis,
        };
        let x_of = |v: &[Probed], m: &str| v.iter().find(|p| p.model == m).map(|p| p.x);

        let same = folder("refit-same");
        keep(&same, &k);
        assert!(load(&same), "the kept answer reads back");
        let before = generation();
        let gpu = k.basis.gpu.as_ref().unwrap().raw();
        measure_with(&same, &|| (true, gpu, 3072 * MIB));
        assert_eq!(generation(), before, "nothing moved");
        assert_eq!(speeds(), k.speeds);
        assert_eq!(kept(&same).unwrap(), k);
        let _ = std::fs::remove_dir_all(&same);

        let less = folder("refit-less");
        keep(&less, &k);
        assert!(load(&less));
        let before = generation();
        measure_with(&less, &|| (true, gpu, 2048 * MIB));
        assert_eq!(generation(), before + 1, "the 2B moved");
        let now = speeds();
        let b2 = k
            .basis
            .cpu
            .iter()
            .find(|e| e.model == "cohere-transcribe-2.0")
            .unwrap();
        assert_eq!(x_of(&now, "cohere-transcribe-2.0"), Some(b2.cpu_x));
        for m in ["parakeet-ultra", "cohere-transcribe-2.0-nano"] {
            assert_eq!(x_of(&now, m), x_of(&k.speeds, m), "{m} stays on the GPU");
        }
        let again = kept(&less).unwrap();
        assert_eq!(again.speeds, now);
        assert!(!again.on_gpu.iter().any(|g| g == "cohere-transcribe-2.0"));
        assert!(again.on_gpu.iter().any(|g| g == "parakeet-ultra"));
        assert_eq!(again.basis, k.basis, "the measurement is kept as it was");
        let _ = std::fs::remove_dir_all(&less);
    }

    /// A list's ranking never asks the GPU, whose driver's first call opens
    /// CUDA and Vulkan (0.35 to 0.39 s on a GB10): load reads the kept answer
    /// back, provisionally, on its key alone, with no call to gpu_now, and
    /// neither does a folder with nothing kept.
    #[test]
    fn a_list_never_asks_the_gpu() {
        let _one = serial();
        let reads = GPU_READS.load(Ordering::SeqCst);
        let dir = folder("cold");
        keep(&dir, &marked(0.75));
        assert!(load(&dir));
        assert_eq!(speeds(), marked(0.75).speeds);
        let empty = folder("cold-empty");
        assert!(!load(&empty));
        assert_eq!(
            GPU_READS.load(Ordering::SeqCst),
            reads,
            "load asked the GPU"
        );
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&empty);
    }

    /// A kept answer measured on another driver of the same GPU (or another
    /// ICD) is published provisionally by load and replaced after the
    /// records: measure finds the driver changed and measures again, keeping
    /// the new driver's answer.
    #[test]
    fn a_new_driver_measures_again() {
        let _one = serial();
        let fake = |driver: &str| KeptGpu {
            status: 3, // PK_GPU_ACTIVE
            api: "vulkan".into(),
            device: "a discrete GPU".into(),
            driver: driver.into(),
            tier: "tier2-q8 (dot4x8, exact)".into(),
            reason: String::new(),
            gpu_gmac: 20000.0,
            cpu_gmac: 0.0,
            exact: 1,
            asr: 1,
            diar: 1,
        };
        let mut old = marked(0.5);
        old.basis.gpu = Some(fake("Vulkan 1.4.300 (discrete)"));
        let dir = folder("driver");
        keep(&dir, &old);
        assert!(load(&dir), "provisionally, before the GPU is asked");
        assert_eq!(speeds(), old.speeds);
        let before = generation();
        let now = fake("Vulkan 1.4.335 (discrete)").raw();
        measure_with(&dir, &|| (true, now, 3072 << 20));
        assert_eq!(generation(), before + 1, "measured again");
        let k = kept(&dir).unwrap();
        assert_eq!(
            k.basis.gpu.as_ref().unwrap().driver,
            "Vulkan 1.4.335 (discrete)"
        );
        assert_eq!(speeds(), k.speeds);
        assert!(
            k.speeds.iter().all(|p| p.x != 0.5),
            "the old driver's answer replaced"
        );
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
