//! A model's editions: the files one kind of hardware runs it from, which
//! of them this device runs, whether the ones here are the catalog's, and
//! what Manage models offers. One rule for every platform (docs/EDITIONS.md):
//! the desktop's window, piquito-cli, and through ios.rs and android.rs the
//! iOS and Android apps, which tell it the hardware they have (Device) and
//! download and run what it names.

use crate::model::{self, marker_of, Ctl, Entry, Part, CATALOG};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// One way to run a model: the model file it loads and, for an NPU, the
/// encoder built for it.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Edition {
    /// Stable, for refusals and logs: "cpu", "coreml", "qnn-sm8650".
    pub id: &'static str,
    pub runtime: Runtime,
    /// The model file it loads: the whole .pkf for the CPU's, else the
    /// slim one (`piquito-tools slim`), the model without its encoder.
    pub model: Part,
    /// The NPU's encoder: a compiled Core ML model in an Apple Archive, or a
    /// QNN graph; None for the CPU's.
    pub encoder: Option<Part>,
    /// The memory, in GiB as the device reports it, below which recommend
    /// does not count it fast (it runs there when asked); 0 for any.
    pub fast_memory: u32,
}

impl Edition {
    pub fn npu(&self) -> bool {
        self.encoder.is_some()
    }
}

/// What an edition runs on.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Runtime {
    /// the engine's own encoder, on any CPU.
    Cpu,
    /// Apple's Neural Engine, from these systems on (models.json's; model.rs
    /// says why macOS 15 and iOS 18), on
    /// every device of theirs: each has one.
    CoreMl { macos: (u32, u32), ios: (u32, u32) },
    /// One Snapdragon's Hexagon, the chip in QNN's words for it
    /// (soc,arch,vtcm,dlbc,signed: pk_qnn_chip), on these systems
    /// (std::env::consts::OS), those its graph has run on. Any chip of
    /// that Hexagon with as much VTCM takes it there, phone or PC: the X
    /// Elite's graph runs on the Googlebook's Android and an S23's.
    Qnn {
        chip: &'static str,
        systems: &'static [&'static str],
        /// The SHA-256 of check.wav's transcript with its graph on that
        /// chip, which another chip of its Hexagon is held to before its
        /// first run there (npucheck.rs); None where models.json has none.
        check: Option<&'static str>,
    },
}

/// The hardware the core chooses for, as each platform describes it.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Device {
    /// std::env::consts::OS: "macos", "ios", "android", "windows", "linux"
    pub system: String,
    /// The system's version: macOS's and iOS's major and minor, Android's
    /// (SDK_INT, 0). Only Core ML's floors compare it.
    #[serde(default)]
    pub os: (u32, u32),
    /// QNN's chip, where QNN found an NPU it runs on.
    #[serde(default)]
    pub qnn: Option<String>,
    /// What a refusal holds for: the system's build and the app's, and on
    /// Windows on Arm the NPU driver's, as each platform can name them. The
    /// core only compares it.
    #[serde(default)]
    pub here: String,
    /// Logical CPUs, 0 for not known: a computer under SMALL_CORES with no
    /// GPU is of the small class (class).
    #[serde(default)]
    pub cores: u32,
    /// They are Arm's (aarch64): an Arm computer that is not a Mac, with no
    /// GPU and no NPU QNN runs on, is of the small class whatever its count
    /// (class).
    #[serde(default)]
    pub arm: bool,
    /// A transcriber left to choose runs on the GPU (pk_gpu_info.asr): a
    /// computer's CPU editions are of the GPU's class (class).
    #[serde(default)]
    pub gpu: bool,
    /// It outruns this machine's NPU too (pk_gpu_info.asr 2, a Mac's with a
    /// large GPU): the whole model, on the GPU, is then the edition to have
    /// (fit), and the Neural Engine's runs only where it is what's here
    /// (runs).
    #[serde(default)]
    pub gpu_first: bool,
    /// The memory the device reports, in GiB rounded down, 0 for not known:
    /// an edition's fast_memory is held to it. An 8 GB iPhone or iPad
    /// reports a little under 8.
    #[serde(default)]
    pub memory: u32,
    /// Each transcriber's speed the speed probe measured here (probe.rs),
    /// which speed takes over models.json's for a model run from its CPU
    /// edition; none where the probe has not run. The platforms do not send
    /// it: the core attaches what it measured (Device::probed).
    #[serde(default)]
    pub probed: Vec<Probed>,
}

/// A transcriber's speed the probe measured on this device, as times real
/// time: libpiquito's ed_probed, the estimate of core/probe.h (the GPU's
/// where one is adopted and the model fits it, else the CPU's).
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct Probed {
    pub model: String,
    pub x: f64,
}

/// libpiquito's ED_SMALL_CORES: a computer with fewer logical CPUs than this and
/// no GPU a transcriber runs on is of the small class, Class::CpuSmall, and
/// so is an Arm computer that is not a Mac with no GPU and no QNN NPU
/// (core/editions.h has the devices measured in each).
pub const SMALL_CORES: u32 = 8;

impl Device {
    /// This computer, for the window and piquito-cli: asked once.
    pub fn this() -> &'static Device {
        static THIS: OnceLock<Device> = OnceLock::new();
        THIS.get_or_init(|| {
            let system = std::env::consts::OS.to_string();
            let os = os_version();
            let gpu = crate::engine::gpu();
            let cores = std::thread::available_parallelism().map_or(0, |n| n.get() as u32);
            // the system's version where it is read (macOS), not a 0.0 that
            // reads as one: "windows 1.0.0-rc.1 build 28000.3784 npu ..."
            let version = match os {
                (0, 0) => String::new(),
                (major, minor) => format!(" {major}.{minor}"),
            };
            Device {
                probed: Vec::new(),
                here: format!(
                    "{system}{version} {}{}",
                    env!("CARGO_PKG_VERSION"),
                    npu_here()
                ),
                system,
                os,
                qnn: model::chip().map(str::to_string),
                cores,
                arm: std::env::consts::ARCH == "aarch64",
                // the engine's GPU probe (0.35-0.39 s on a GB10) on every
                // computer, since a GPU sets the class a model's bolts are
                // read from (class): the 2B is 44.1x on the slowest GPU
                // measured and 18.5x on the slowest CPU. main.rs asks for this
                // device off the window's thread at start, so the probe is
                // done before a list needs it
                gpu: gpu.asr,
                gpu_first: gpu.outruns_npu,
                // not read: only a Core ML edition asks for memory
                // (fast_memory), and every Mac with a Neural Engine has 8 GB
                // or more; 0, not known, the rule takes as enough
                memory: 0,
            }
        })
    }
}

impl Device {
    /// This device with the speeds the probe has measured on it so far
    /// (probe::speeds), for the lists: none until it has run.
    pub fn probed(&self) -> Device {
        Device {
            probed: crate::probe::speeds(),
            ..self.clone()
        }
    }
}

/// This Mac's macOS version, from the system's own record of it; (0, 0)
/// where it can't be read and on other systems, whose version nothing
/// compares.
fn os_version() -> (u32, u32) {
    #[cfg(target_os = "macos")]
    {
        let plist = fs::read_to_string("/System/Library/CoreServices/SystemVersion.plist");
        if let Some(v) = plist.ok().and_then(|p| {
            let after = p.split("<key>ProductVersion</key>").nth(1)?;
            let v = after.split("<string>").nth(1)?.split("</string>").next()?;
            Some(v.to_string())
        }) {
            let mut n = v.split('.').map(|x| x.parse().unwrap_or(0));
            return (n.next().unwrap_or(0), n.next().unwrap_or(0));
        }
    }
    (0, 0)
}

/// On Windows on Arm, the rest of what a refusal holds for: the OS build
/// with its update revision, and the NPU driver's version, which Windows
/// Update and the PC's maker update apart from the OS (snappy, 2026-11-08:
/// " build 26300.9818 npu 30.0.220.3000"). Either is "?" where it can't be
/// read, which still holds a refusal until the app's version changes.
#[cfg(all(windows, target_arch = "aarch64"))]
fn npu_here() -> String {
    let os = reg::os_build().unwrap_or_else(|| "?".into());
    let npu = reg::npu_driver().unwrap_or_else(|| "?".into());
    format!(" build {os} npu {npu}")
}

#[cfg(not(all(windows, target_arch = "aarch64")))]
fn npu_here() -> String {
    String::new()
}

/// The registry values npu_here reads, through advapi32 itself: the
/// windows crate's registry module would be a dependency for four calls.
#[cfg(all(windows, target_arch = "aarch64"))]
mod reg {
    use std::ffi::c_void;
    use std::ptr::null_mut;

    type Hkey = *mut c_void;
    // HKEY_LOCAL_MACHINE is (HKEY)(LONG)0x80000002, sign-extended
    const HKLM: Hkey = 0x8000_0002u32 as i32 as isize as Hkey;
    const KEY_READ: u32 = 0x2_0019;
    const RRF_RT_REG_SZ: u32 = 0x2;
    const RRF_RT_REG_DWORD: u32 = 0x10;

    #[link(name = "advapi32")]
    extern "system" {
        fn RegOpenKeyExW(key: Hkey, sub: *const u16, opts: u32, sam: u32, out: *mut Hkey) -> i32;
        fn RegEnumKeyExW(
            key: Hkey,
            index: u32,
            name: *mut u16,
            len: *mut u32,
            reserved: *mut u32,
            class: *mut u16,
            class_len: *mut u32,
            time: *mut c_void,
        ) -> i32;
        fn RegGetValueW(
            key: Hkey,
            sub: *const u16,
            value: *const u16,
            flags: u32,
            kind: *mut u32,
            data: *mut c_void,
            len: *mut u32,
        ) -> i32;
        fn RegCloseKey(key: Hkey) -> i32;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    fn get(
        key: Hkey,
        sub: &str,
        value: &str,
        flags: u32,
        data: *mut c_void,
        len: &mut u32,
    ) -> bool {
        let (sub, value) = (wide(sub), wide(value));
        unsafe {
            RegGetValueW(
                key,
                sub.as_ptr(),
                value.as_ptr(),
                flags,
                null_mut(),
                data,
                len,
            ) == 0
        }
    }

    fn string(key: Hkey, sub: &str, value: &str) -> Option<String> {
        let mut buf = [0u16; 256];
        let mut len = std::mem::size_of_val(&buf) as u32;
        // len counts bytes, the terminating NUL included
        get(
            key,
            sub,
            value,
            RRF_RT_REG_SZ,
            buf.as_mut_ptr().cast(),
            &mut len,
        )
        .then(|| String::from_utf16_lossy(&buf[..(len as usize / 2).saturating_sub(1)]))
    }

    fn dword(key: Hkey, sub: &str, value: &str) -> Option<u32> {
        let mut v = 0u32;
        let mut len = 4u32;
        get(
            key,
            sub,
            value,
            RRF_RT_REG_DWORD,
            (&mut v as *mut u32).cast(),
            &mut len,
        )
        .then_some(v)
    }

    /// "26300.9818": CurrentBuildNumber and UBR, the build and the update
    /// revision winver shows.
    pub fn os_build() -> Option<String> {
        let nt = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
        let build = string(HKLM, nt, "CurrentBuildNumber")?;
        Some(match dword(HKLM, nt, "UBR") {
            Some(ubr) => format!("{build}.{ubr}"),
            None => build,
        })
    }

    /// The driver version of the ComputeAccelerator device whose
    /// description names a Hexagon, as Device Manager shows it: on snappy
    /// "Snapdragon(R) X Elite - X1E78100 - Qualcomm(R) Hexagon(TM) NPU",
    /// 30.0.220.3000, under the class's key 0000.
    pub fn npu_driver() -> Option<String> {
        let class =
            wide(r"SYSTEM\CurrentControlSet\Control\Class\{f01a9d53-3ff6-48d2-9f97-c8a7004be10c}");
        let mut key: Hkey = null_mut();
        if unsafe { RegOpenKeyExW(HKLM, class.as_ptr(), 0, KEY_READ, &mut key) } != 0 {
            return None;
        }
        let mut found = None;
        for i in 0.. {
            let mut name = [0u16; 64];
            let mut len = name.len() as u32;
            let r = unsafe {
                RegEnumKeyExW(
                    key,
                    i,
                    name.as_mut_ptr(),
                    &mut len,
                    null_mut(),
                    null_mut(),
                    null_mut(),
                    null_mut(),
                )
            };
            if r != 0 {
                break;
            }
            let sub = String::from_utf16_lossy(&name[..len as usize]);
            if string(key, &sub, "DriverDesc").is_some_and(|d| d.contains("Hexagon")) {
                found = string(key, &sub, "DriverVersion");
                break;
            }
        }
        unsafe { RegCloseKey(key) };
        found
    }
}

/// How well edition fits device: 3 for one built for it (Core ML on a
/// system at least its floor, QNN for its exact chip), 2 for QNN built for
/// another SoC of its Hexagon with no more VTCM than it has, which QNN may
/// run or refuse, 1 for the CPU's, or 4 where a GPU that outruns the NPU runs
/// it (Device::gpu_first), 0 for none.
pub fn fit(edition: &Edition, d: &Device) -> u8 {
    match edition.runtime {
        Runtime::Cpu if d.gpu_first => 4,
        Runtime::Cpu => 1,
        Runtime::CoreMl { macos, ios } => match d.system.as_str() {
            "macos" if d.os >= macos => 3,
            "ios" if d.os >= ios => 3,
            _ => 0,
        },
        Runtime::Qnn { chip, systems, .. } => {
            let Some(mine) = d.qnn.as_deref() else {
                return 0;
            };
            if !systems.contains(&d.system.as_str()) {
                return 0;
            }
            if mine == chip {
                return 3;
            }
            match (numbers(mine), numbers(chip)) {
                (Some(m), Some(t)) if m[1] == t[1] && t[2] <= m[2] => 2,
                _ => 0,
            }
        }
    }
}

/// A chip's five numbers in QNN's words; None for any other.
fn numbers(chip: &str) -> Option<Vec<u64>> {
    let n: Vec<u64> = chip
        .split(',')
        .map(|x| x.parse().ok())
        .collect::<Option<_>>()?;
    (n.len() == 5).then_some(n)
}

/// The edition of e this device runs: the best fit that isn't refused
/// here. The CPU's always fits, so there is always one. Never the catalog's
/// order: two at the top is a mistake in the catalog, which a test catches
/// (no_edition_ties_another).
pub fn choose(e: &Entry, d: &Device, r: &Refusals) -> &'static Edition {
    best(e, d, |ed| r.holds(e, ed, d).is_none())
}

fn best(e: &Entry, d: &Device, allowed: impl Fn(&Edition) -> bool) -> &'static Edition {
    let mut top: Option<(&'static Edition, u8)> = None;
    for ed in e.editions {
        let f = fit(ed, d);
        if f > 0 && allowed(ed) && top.is_none_or(|(_, t)| f > t) {
            top = Some((ed, f));
        }
    }
    top.map(|(ed, _)| ed).unwrap_or(e.cpu())
}

/// libpiquito's ED_SAME_SIZE: downloads closer than this, as a fraction of the
/// smaller, are one size to recommend, which then takes the later released
/// (core/editions.h says why).
pub const SAME_SIZE: f64 = 0.01;

/// libpiquito's ED_BOLT_3, ED_BOLT_2 and ED_RUNS_WELL: a model's speed on a
/// device is 3 bolts at BOLT_3 times real time or more (an hour in a
/// minute), 2 at BOLT_2 (an hour in three minutes), else 1, and RUNS_WELL
/// bolts or more run well, which recommend asks before accuracy.
pub const BOLT_3: f64 = 60.0;
pub const BOLT_2: f64 = 20.0;
pub const RUNS_WELL: u8 = 2;

/// libpiquito's PK_PROBE_HYBRID_3, _2 and _FAST (core/probe.h): the bolts a list
/// shows for a model at 60% of the list's fastest or more are 3, at 30% 2,
/// else 1, never fewer than 2 at HYBRID_FAST times real time
/// (hybrid_bolts).
pub const HYBRID_3: f64 = 0.60;
pub const HYBRID_2: f64 = 0.30;
pub const HYBRID_FAST: f64 = 120.0;

/// The classes of device a model's speed is measured on (models.json's
/// speed, Entry::speed in this order): libpiquito's ED_NPU_COREML ...
/// ED_CPU_PHONE. A CPU class holds the slowest device measured in it, an
/// NPU's its reference device (the iPhone 16e for Core ML, the Galaxy S24
/// Ultra for QNN).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Class {
    /// a Core ML edition, on the Neural Engine
    NpuCoreml,
    /// a QNN edition, on a Snapdragon's Hexagon
    NpuQnn,
    /// the CPU's edition on a computer whose GPU runs a transcriber
    Gpu,
    /// the CPU's on a computer of SMALL_CORES logical CPUs or more, or not known
    CpuComputer,
    /// the CPU's on a smaller computer, or an Arm one that is not a Mac with
    /// no QNN NPU
    CpuSmall,
    /// the CPU's on a phone or tablet (Android, iOS)
    CpuPhone,
}

/// The class ed is of on d: libpiquito's ed_class.
pub fn class(ed: &Edition, d: &Device) -> Class {
    match ed.runtime {
        Runtime::CoreMl { .. } => Class::NpuCoreml,
        Runtime::Qnn { .. } => Class::NpuQnn,
        Runtime::Cpu if matches!(d.system.as_str(), "android" | "ios") => Class::CpuPhone,
        Runtime::Cpu if d.gpu => Class::Gpu,
        Runtime::Cpu if d.arm && d.system != "macos" && d.qnn.is_none() => Class::CpuSmall,
        Runtime::Cpu if d.cores == 0 || d.cores >= SMALL_CORES => Class::CpuComputer,
        Runtime::Cpu => Class::CpuSmall,
    }
}

/// e's speed on d from its edition ed, as times real time: for the CPU's
/// edition the probe's speed for e where d has one (d.probed), which tells
/// a class's devices apart (an M4 Pro's CPU runs GigaAM at 146x where the
/// computer class's figure is the Surface Pro 8's 27.7x), else its class's
/// figure; 0 where it has none, or where ed is an NPU's on a device with
/// less memory than it asks (fast_memory), whose speed there is not known.
/// libpiquito's ed_speed.
pub fn speed(e: &Entry, ed: &Edition, d: &Device) -> f64 {
    if ed.npu() && ed.fast_memory > 0 && d.memory > 0 && d.memory < ed.fast_memory {
        return 0.0;
    }
    if !ed.npu() {
        if let Some(p) = d.probed.iter().find(|p| p.x > 0.0 && p.model == e.name) {
            return p.x;
        }
    }
    e.speed[class(ed, d) as usize]
}

/// x times real time as bolts, 1 to 3: 3 at BOLT_3 or more, 2 at BOLT_2,
/// else 1
fn absolute(x: f64) -> u8 {
    if x >= BOLT_3 {
        3
    } else if x >= BOLT_2 {
        2
    } else {
        1
    }
}

/// e's speed on d from its edition ed, as bolts, 1 to 3: speed as BOLT_3
/// and BOLT_2 count it, 1 where it is 0. Absolute, so that "runs well"
/// means the same on every device: recommend asks it, and the lists' slow.
/// libpiquito's ed_bolts.
pub fn bolts(e: &Entry, ed: &Edition, d: &Device) -> u8 {
    absolute(speed(e, ed, d))
}

/// The bolts a list shows for a model at x times real time beside the
/// fastest of the list's models at max_x: 3 at HYBRID_3 of max_x or more,
/// 2 at HYBRID_2, else 1; never more than 2 under BOLT_2 nor fewer than 2
/// at HYBRID_FAST, and 1 under real time; where max_x is 0 or less, x's
/// absolute bolts. Every model of nano, Ultra, GigaAM and the 2B is 3 on an
/// M4 Pro's CPU at BOLT_2 and BOLT_3 alone, and 1 on a Pi 3B+'s; here 3 3 2
/// 1 and 2 2 1 1 (libpiquito's docs/PROBE.md). libpiquito's
/// pk_probe_bolts, held to its tests/hybrid.tsv.
pub fn hybrid_bolts(x: f64, max_x: f64) -> u8 {
    if max_x <= 0.0 {
        return absolute(x);
    }
    let mut b = if x >= HYBRID_3 * max_x {
        3
    } else if x >= HYBRID_2 * max_x {
        2
    } else {
        1
    };
    if x < 1.0 {
        b = 1;
    } else if x < BOLT_2 && b == 3 {
        b = 2;
    }
    if x >= HYBRID_FAST && b == 1 {
        b = 2;
    }
    b
}

/// e's accuracy in a language in units, 0 to 5: 5 less the lines of 1,
/// 2.5, 5 and 10 errors in 100 words its sure gap to the language's most
/// accurate model is over (models.json's meter); 0 where it has none.
/// libpiquito's ed_units.
pub fn units(e: &Entry, language: &str) -> u8 {
    e.units
        .iter()
        .find(|(l, _)| *l == language)
        .map_or(0, |&(_, u)| u)
}

/// Whether a model released at a came after one released at b: 1, -1 for
/// before, 0 where they cannot be told apart. A model with no date ("") is
/// before any with one; a month and a day in it ("2025-08", "2025-08-14")
/// are not told apart.
fn newer(a: &str, b: &str) -> i8 {
    if a.is_empty() || b.is_empty() {
        return i8::from(!a.is_empty()) - i8::from(!b.is_empty());
    }
    let n = a.len().min(b.len());
    match a.as_bytes()[..n].cmp(&b.as_bytes()[..n]) {
        std::cmp::Ordering::Greater => 1,
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
    }
}

/// Why recommend took its model, for the screens to say in a sentence:
/// libpiquito's ED_WHY_*.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// the only model offered for the most of the languages
    Only,
    /// a more accurate one runs slowly here (under RUNS_WELL bolts)
    RunsWell,
    /// the most accurate of those that run well
    Accurate,
    /// the fastest of the most accurate
    Faster,
    /// the smaller download of the most accurate and fastest (one the same
    /// size, behind it only by its release, says nothing)
    Smaller,
    /// none runs well here; this is the fastest, and a more accurate one is
    /// slower
    Fastest,
}

impl Why {
    /// As libpiquito's tables write it
    pub fn as_str(self) -> &'static str {
        match self {
            Why::Only => "only",
            Why::RunsWell => "runs_well",
            Why::Accurate => "accurate",
            Why::Faster => "faster",
            Why::Smaller => "smaller",
            Why::Fastest => "fastest",
        }
    }
}

/// What recommend gives: the model, why, and the languages it is not
/// offered for. libpiquito's ed_pick.
#[derive(Clone, Debug)]
pub struct Recommended<'a, 'l> {
    pub entry: &'a Entry,
    pub why: Why,
    pub lacks: Vec<&'l str>,
}

/// The files a model's edition for d takes.
fn download(e: &Entry, d: &Device, r: &Refusals) -> u64 {
    let ed = choose(e, d, r);
    ed.model.bytes + ed.encoder.as_ref().map_or(0, |p| p.bytes)
}

/// A model's everyday error rate in a language, where it has one.
pub fn everyday(e: &Entry, language: &str) -> Option<f64> {
    e.everyday
        .iter()
        .find(|(l, _)| *l == language)
        .map(|&(_, rate)| rate)
}

/// The most languages recommend is asked about at once, a bit each in a
/// u64: libpiquito's ED_MAX_LANGUAGES. The catalog's languages, 41 now,
/// can all be chosen at once.
pub const MAX_LANGUAGES: usize = 64;

/// The languages of languages e is offered for, as bits read from the
/// first (the first language the highest bit): libpiquito's covers. Past
/// MAX_LANGUAGES none counts, so ranked's list of more is ordered by the
/// first MAX_LANGUAGES.
fn covers(e: &Entry, languages: &[&str]) -> u64 {
    languages
        .iter()
        .take(MAX_LANGUAGES)
        .enumerate()
        .filter(|(_, l)| e.languages.contains(l))
        .fold(0, |has, (k, _)| has | 1 << (MAX_LANGUAGES - 1 - k))
}

/// Whether two downloads are one size to recommend (SAME_SIZE)
fn same_size(a: u64, b: u64) -> bool {
    let (lo, hi) = (a.min(b), a.max(b));
    (hi - lo) as f64 <= SAME_SIZE * lo as f64
}

/// a's accuracy against b's in the languages of want (covers' bits): the
/// units in the first of them, then their sum over the others (the mean,
/// the count being the same). Greater where a is the more accurate.
fn accuracy(a: &Entry, b: &Entry, languages: &[&str], want: u64) -> std::cmp::Ordering {
    let mut of = languages
        .iter()
        .enumerate()
        .take(MAX_LANGUAGES)
        .filter(|(k, _)| want >> (MAX_LANGUAGES - 1 - k) & 1 == 1)
        .map(|(_, l)| (units(a, l), units(b, l)));
    let Some(first) = of.next() else {
        return std::cmp::Ordering::Equal;
    };
    let (sa, sb) = of.fold((0u32, 0u32), |(sa, sb), (ua, ub)| {
        (sa + u32::from(ua), sb + u32::from(ub))
    });
    first.0.cmp(&first.1).then(sa.cmp(&sb))
}

/// A model recommend weighs: the entry, its download here, and its speed
/// and bolts
#[derive(Clone, Copy)]
struct Candidate<'a> {
    entry: &'a Entry,
    bytes: u64,
    x: f64,
    /// bolts', which "runs well" asks
    bolts: u8,
    /// the bolts the list shows (list_max): the tie-break's
    shown: u8,
}

/// The fastest at speed of the models offered for one of languages, the
/// rows a list draws bolts on, where the probe has run on d (d.probed):
/// what the bolts the list shows are counted beside (hybrid_bolts). 0 where
/// it has not, and hybrid_bolts counts as bolts does. libpiquito's
/// list_max (core/editions.c).
fn list_max(catalog: &[Entry], languages: &[&str], d: &Device, r: &Refusals) -> f64 {
    if d.probed.is_empty() {
        return 0.0;
    }
    catalog
        .iter()
        .filter(|e| covers(e, languages) != 0)
        .map(|e| speed(e, choose(e, d, r), d))
        .fold(0.0, f64::max)
}

/// Whether c comes before b in recommend's order: where both run well
/// (well), the more accurate, then the more bolts the list shows; where
/// neither does, the faster, then the more accurate; then the smaller
/// download, then, one size, the later released
fn before(c: &Candidate, b: &Candidate, languages: &[&str], want: u64, well: bool) -> bool {
    if !well && c.x != b.x {
        return c.x > b.x;
    }
    match accuracy(c.entry, b.entry, languages, want) {
        std::cmp::Ordering::Equal => {}
        o => return o.is_gt(),
    }
    if well && c.shown != b.shown {
        return c.shown > b.shown;
    }
    if !same_size(c.bytes, b.bytes) {
        return c.bytes < b.bytes;
    }
    newer(c.entry.released, b.entry.released) > 0
}

/// The transcriber to start on for the languages someone speaks, the first
/// the one they speak most, of a catalog on this device: libpiquito's ed_best
/// (core/editions.c, whose editions.h has the numbers behind each clause),
/// which the tests hold this to by libpiquito's own tables. Of the models
/// offered for the most of the languages (the first language breaking a
/// tie), those that run well here (RUNS_WELL bolts or more, absolute); of
/// those the most accurate (accuracy), then the most bolts the list shows
/// (hybrid_bolts beside list_max, where the probe has run; bolts' where it
/// has not), so that the reason agrees with the bolts beside it, then the
/// smaller download, within SAME_SIZE the later released, then the
/// catalog's first. Where none runs well, the fastest (speed), then the most
/// accurate, then the same. None where no model is offered for any of
/// them.
pub fn recommend<'a, 'l>(
    catalog: &'a [Entry],
    languages: &[&'l str],
    d: &Device,
    r: &Refusals,
) -> Option<Recommended<'a, 'l>> {
    weigh(catalog, languages, &[], d, r)
}

/// recommend's rule with the languages of apart left out of the accuracy:
/// each has a model of its own beside the one this gives (recommend_set),
/// which still covers them, to hear that a recording is in one.
fn weigh<'a, 'l>(
    catalog: &'a [Entry],
    languages: &[&'l str],
    apart: &[&str],
    d: &Device,
    r: &Refusals,
) -> Option<Recommended<'a, 'l>> {
    if languages.is_empty() || languages.len() > MAX_LANGUAGES {
        return None;
    }
    // the highest count, then the highest bits, is the set each candidate
    // covers
    let want = catalog
        .iter()
        .map(|e| covers(e, languages))
        .fold(0u64, |want, has| {
            if (has.count_ones(), has) > (want.count_ones(), want) {
                has
            } else {
                want
            }
        });
    if want == 0 {
        return None;
    }
    let judged = languages
        .iter()
        .take(MAX_LANGUAGES)
        .enumerate()
        .filter(|(_, l)| apart.contains(l))
        .fold(want, |w, (k, _)| w & !(1 << (MAX_LANGUAGES - 1 - k)));
    let max_x = list_max(catalog, languages, d, r);
    let candidates: Vec<Candidate> = catalog
        .iter()
        .filter(|e| covers(e, languages) == want)
        .map(|e| {
            let ed = choose(e, d, r);
            let x = speed(e, ed, d);
            Candidate {
                entry: e,
                bytes: download(e, d, r),
                x,
                bolts: bolts(e, ed, d),
                shown: hybrid_bolts(x, max_x),
            }
        })
        .collect();
    // those that run well here, or all where none does; the first in
    // before's order of those, which where none runs well puts the fastest
    // first
    let any_well = candidates.iter().any(|c| c.bolts >= RUNS_WELL);
    let kept = |c: &&Candidate| !any_well || c.bolts >= RUNS_WELL;
    let mut best: Option<&Candidate> = None;
    for c in candidates.iter().filter(kept) {
        if best.is_none_or(|b| before(c, b, languages, judged, any_well)) {
            best = Some(c);
        }
    }
    let best = best?;
    // and why: the only one; one more accurate and slower, left out as slow
    // or, where none runs well, behind it; else what set it before the
    // closest of the others: one as accurate and as fast and larger, one as
    // accurate and slower (left out as slow, or kept), or none (one alike
    // but for its release, same_size, says nothing: Ultra's CPU download is
    // 256 bytes larger than v3's). Speed is the bolts the list shows where
    // some run well, so that the reason agrees with the bolts beside it,
    // and the times real time where none does.
    let others = candidates
        .iter()
        .filter(|c| !std::ptr::eq(c.entry, best.entry));
    let (mut slow_better, mut level, mut level_slower) = (false, false, false);
    for c in others {
        let a = accuracy(c.entry, best.entry, languages, judged);
        let slower = if any_well {
            c.shown < best.shown
        } else {
            c.x < best.x
        };
        if a.is_gt() {
            slow_better = true;
        } else if a.is_eq() && !slower && !same_size(c.bytes, best.bytes) {
            level = true;
        } else if a.is_eq() && slower {
            level_slower = true;
        }
    }
    let why = if candidates.len() == 1 {
        Why::Only
    } else if slow_better && any_well {
        Why::RunsWell
    } else if slow_better {
        Why::Fastest
    } else if level {
        Why::Smaller
    } else if level_slower {
        Why::Faster
    } else {
        Why::Accurate
    };
    Some(Recommended {
        entry: best.entry,
        why,
        lacks: languages
            .iter()
            .copied()
            .filter(|l| !best.entry.languages.contains(l))
            .collect(),
    })
}

/// The language of a model of one language, None for one of several.
pub fn only_language(e: &Entry) -> Option<&'static str> {
    match e.languages {
        [l] => Some(l),
        _ => None,
    }
}

/// The models to start on for several languages: recommend's, or, where
/// recommend gives one of them alone a model of that language only (Haas for
/// Japanese), that model beside a general one, which covers it too and is
/// chosen by its accuracy in the rest. The general one hears each recording's
/// opening, and one in such a language is transcribed by its own model
/// (beside, transcribe::Opening): someone who speaks Japanese and English
/// gets nano and Haas, 1.1 GB on a Mac, where the 2B alone is 2.2 GB and
/// less accurate in Japanese than Haas. For one language, and where no
/// general model covers the language, recommend's alone.
pub fn recommend_set<'a, 'l>(
    catalog: &'a [Entry],
    languages: &[&'l str],
    d: &Device,
    r: &Refusals,
) -> Option<(Recommended<'a, 'l>, Vec<&'a Entry>)> {
    let alone = recommend(catalog, languages, d, r)?;
    if languages.len() < 2 {
        return Some((alone, Vec::new()));
    }
    let own: Vec<(&str, &Entry)> = languages
        .iter()
        .filter_map(|&l| {
            let e = recommend(catalog, &[l], d, r)?.entry;
            only_language(e).map(|_| (l, e))
        })
        .collect();
    let apart: Vec<&str> = own.iter().map(|(l, _)| *l).collect();
    // general where it covers each of those and another of the languages
    let covers = |e: &Entry| {
        apart.iter().all(|l| e.languages.contains(l))
            && languages
                .iter()
                .any(|l| !apart.contains(l) && e.languages.contains(l))
    };
    match weigh(catalog, languages, &apart, d, r) {
        Some(general) if !own.is_empty() && covers(general.entry) => {
            Some((general, own.into_iter().map(|(_, e)| e).collect()))
        }
        _ => Some((alone, Vec::new())),
    }
}

/// The models of one language that take its recordings from general, a model
/// of several in use, once they are here: each language general covers whose
/// most accurate model, of the whole catalog, is one of that language alone
/// (the lowest everyday rate). Whatever its speed here: someone who
/// downloaded it did for its accuracy. Parakeet v2, English alone, is not
/// the most accurate in English, so one left here by an earlier version takes
/// nothing.
pub fn beside<'a>(catalog: &'a [Entry], general: &Entry) -> Vec<(&'static str, &'a Entry)> {
    if only_language(general).is_some() {
        return Vec::new();
    }
    general
        .languages
        .iter()
        .filter_map(|&l| {
            let best = catalog
                .iter()
                .filter(|e| e.languages.contains(&l))
                .filter_map(|e| everyday(e, l).map(|x| (e, x)))
                .min_by(|a, b| a.1.total_cmp(&b.1))?
                .0;
            only_language(best).map(|_| (l, best))
        })
        .collect()
}

/// A model in the list the screens show for some languages: setup's, Add a
/// model's and Transcribe again's.
#[derive(Clone, Debug, Serialize)]
pub struct Ranked {
    pub name: &'static str,
    /// recommend_set's general model, and why it took it (None for the
    /// others)
    pub recommended: bool,
    pub why: Option<Why>,
    /// recommend_set's model of one language beside it: that language
    pub beside: Option<&'static str>,
    /// Its accuracy units in each language, 0 to 5 (units), None where it is
    /// not offered for it (the screens say "Lacks ..."), 0 where it has no
    /// rate. Named dots, as the screens before units read it.
    pub dots: Vec<(String, Option<u8>)>,
    /// The languages of the list it alone is offered for, of the catalog:
    /// no meter is drawn there ("The only model for ...")
    pub only: Vec<String>,
    /// Its speed here, 1 to 3, from the edition this device runs: where the
    /// probe has run (d.probed), beside the fastest of the models offered
    /// for one of the languages (hybrid_bolts); else bolts'
    pub bolts: u8,
    /// Its download here, the files of the edition this device runs
    pub bytes: u64,
    /// It is offered for one of the languages and would run here, but
    /// slowly where the recommended model runs well: under RUNS_WELL bolts,
    /// the recommended RUNS_WELL or more ("Slow on this phone")
    pub slow: bool,
}

/// The catalog for languages, in the order the screens list it: the
/// recommended model first, then those recommended beside it for a language
/// of their own (recommend_set), then those offered for more of the
/// languages (the first language breaking a tie), then the more accurate (accuracy:
/// units in the first language, then over the others), then the more
/// bolts it shows, then the smaller download, then the catalog's order.
/// Where the probe has run on d, the bolts it shows weigh each model's
/// speed against the fastest of those offered for one of the languages,
/// the rows the screens draw bolts on (hybrid_bolts); slow stays bolts'.
pub fn ranked(catalog: &[Entry], languages: &[&str], d: &Device, r: &Refusals) -> Vec<Ranked> {
    let (rec, with) = recommend_set(catalog, languages, d, r).unzip();
    let with = with.unwrap_or_default();
    let rec_bolts = rec
        .as_ref()
        .map_or(0, |p| bolts(p.entry, choose(p.entry, d, r), d));
    let max_x = list_max(catalog, languages, d, r);
    let mut list: Vec<(&Entry, u64, Ranked)> = catalog
        .iter()
        .map(|e| {
            let dots: Vec<(String, Option<u8>)> = languages
                .iter()
                .map(|&l| {
                    let units = e.languages.contains(&l).then(|| units(e, l));
                    (l.to_string(), units)
                })
                .collect();
            let only = languages
                .iter()
                .filter(|l| e.languages.contains(l))
                .filter(|l| {
                    !catalog
                        .iter()
                        .any(|c| !std::ptr::eq(c, e) && c.languages.contains(l))
                })
                .map(|l| l.to_string())
                .collect();
            let rec = rec.as_ref().filter(|p| std::ptr::eq(p.entry, e));
            let beside = with
                .iter()
                .find(|w| std::ptr::eq(**w, e))
                .and_then(|w| only_language(w));
            let ed = choose(e, d, r);
            let bolts = bolts(e, ed, d);
            let shown = hybrid_bolts(speed(e, ed, d), max_x);
            let covers = covers(e, languages);
            let ranked = Ranked {
                name: e.name,
                recommended: rec.is_some(),
                why: rec.map(|p| p.why),
                beside,
                dots,
                only,
                bolts: shown,
                bytes: download(e, d, r),
                slow: covers != 0 && rec.is_none() && rec_bolts >= RUNS_WELL && bolts < RUNS_WELL,
            };
            (e, covers, ranked)
        })
        .collect();
    // a stable sort keeps the catalog's order last; accuracy over all the
    // languages, a model's units being 0 in those it lacks
    let all = u64::MAX;
    list.sort_by(|a, b| {
        b.2.recommended
            .cmp(&a.2.recommended)
            .then(b.2.beside.is_some().cmp(&a.2.beside.is_some()))
            .then((b.1.count_ones(), b.1).cmp(&(a.1.count_ones(), a.1)))
            .then(accuracy(b.0, a.0, languages, all))
            .then(b.2.bolts.cmp(&a.2.bolts))
            .then(a.2.bytes.cmp(&b.2.bytes))
    });
    list.into_iter().map(|(_, _, r)| r).collect()
}

/// How a file of the catalog's stands in the models folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Have {
    /// Here, and the catalog's: its record (.sha256) is the catalog's
    /// SHA-256, or it has none yet but the catalog's size (adopt).
    Current,
    /// Here, but another: its record is another SHA-256, or its size isn't
    /// the catalog's, or for an unpacked encoder it has no record. It still
    /// runs.
    Older,
    /// Not in place: a download kept this many bytes, or (all of them) its
    /// download checked and waits to be put in place (settle).
    Partial(u64),
    Absent,
}

impl Have {
    pub fn here(self) -> bool {
        matches!(self, Have::Current | Have::Older)
    }
}

/// Whether p is unpacked once downloaded: a Core ML encoder's archive.
fn unpacked(p: &Part) -> bool {
    p.file.ends_with(".mlmodelc.aar")
}

/// Where p is once it is in place in dir: the file, or for a Core ML
/// encoder's archive the folder it unpacks to.
pub fn installed(dir: &Path, p: &Part) -> PathBuf {
    match p.file.strip_suffix(".aar").filter(|_| unpacked(p)) {
        Some(folder) => dir.join(folder),
        None => dir.join(p.file),
    }
}

/// Where p's download goes once it checks: in place, or beside the file it
/// replaces (`.next`) until that file is let go (settle). A Core ML
/// archive goes beside its folder under its own name, and settle unpacks it.
pub fn landing(dir: &Path, p: &Part) -> PathBuf {
    let file = dir.join(p.file);
    if !unpacked(p) && file.is_file() {
        next_of(&file)
    } else {
        file
    }
}

fn next_of(path: &Path) -> PathBuf {
    with_suffix(path, ".next")
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut p = path.as_os_str().to_owned();
    p.push(suffix);
    PathBuf::from(p)
}

/// The SHA-256 recorded beside path, if any.
fn record(path: &Path) -> Option<String> {
    let s = fs::read_to_string(marker_of(path)).ok()?;
    let s = s.trim();
    (!s.is_empty()).then(|| s.to_string())
}

/// Whether a download of p checked and waits to be put in place.
pub fn waiting(dir: &Path, p: &Part) -> bool {
    let at = if unpacked(p) {
        dir.join(p.file)
    } else {
        next_of(&dir.join(p.file))
    };
    at.is_file() && record(&at).as_deref() == Some(p.sha256)
}

/// How p stands in dir (Have).
pub fn have(dir: &Path, p: &Part) -> Have {
    let at = installed(dir, p);
    let present = if unpacked(p) {
        at.join("model.mil").is_file()
    } else {
        at.is_file()
    };
    if present {
        // a swap cut short after its file's rename: the record it was to
        // get is still beside the .next that has gone (recover moves it)
        let next = next_of(&at);
        if !unpacked(p) && !next.exists() && record(&next).as_deref() == Some(p.sha256) {
            return Have::Current;
        }
        return match record(&at) {
            Some(sha) if sha == p.sha256 => Have::Current,
            Some(_) => Have::Older,
            // before 0.9.6, no record: a file of the catalog's size is
            // taken for it until adopt reads it; a folder can't be read back
            None if !unpacked(p) && size(&at) == Some(p.bytes) => Have::Current,
            None => Have::Older,
        };
    }
    if waiting(dir, p) {
        return Have::Partial(p.bytes);
    }
    match size(&with_suffix(&dir.join(p.file), ".part")) {
        Some(n) => Have::Partial(n.min(p.bytes)),
        None => Have::Absent,
    }
}

fn size(path: &Path) -> Option<u64> {
    fs::metadata(path).ok().map(|m| m.len())
}

/// The files of the catalog's e may have, each once: the editions share
/// their slim file.
pub fn parts(e: &Entry) -> Vec<&'static Part> {
    let mut out: Vec<&'static Part> = Vec::new();
    for ed in e.editions {
        for p in [Some(&ed.model), ed.encoder.as_ref()].into_iter().flatten() {
            if !out.iter().any(|q| q.file == p.file) {
                out.push(p);
            }
        }
    }
    out
}

/// Every catalog file in dir without a record read once and given one: its
/// own SHA-256, the catalog's or not, so that a file from before 0.9.6 is
/// Current or Older by what it holds. About 2 s for 624 MB on a Mac and on
/// a Galaxy S24 (0.45 s from the page cache, android-9950x, 2026-11-07).
/// Swaps cut short are finished first, and 0.9.6's refusals deleted (they
/// were keyed on its build, which no 0.9.7 is). Off the main thread, at
/// start.
pub fn adopt(dir: &Path) {
    recover(dir);
    if let Ok(files) = fs::read_dir(dir) {
        for f in files.flatten() {
            if f.file_name().to_string_lossy().ends_with(".refused") {
                let _ = fs::remove_file(f.path());
            }
        }
    }
    for e in CATALOG {
        for p in parts(e) {
            let at = dir.join(p.file);
            if unpacked(p) || !at.is_file() || record(&at).is_some() {
                continue;
            }
            if size(&at) != Some(p.bytes) {
                continue;
            }
            if let Ok(mut f) = File::open(&at) {
                if let Ok(sha) = model::sha256(&mut f, &Ctl::default()) {
                    let _ = fs::write(marker_of(&at), format!("{sha}\n"));
                }
            }
        }
    }
}

/// A swap cut short, put right: a file renamed into place whose record
/// wasn't moved after it gets that record (settle moves the file first, so
/// the record of a replacement is never beside a file it doesn't describe);
/// an encoder's old folder put back where its new one isn't whole yet,
/// else deleted; and half an unpacking gone.
fn recover(dir: &Path) {
    for e in CATALOG {
        for p in parts(e).into_iter().filter(|p| !unpacked(p)) {
            let (file, next) = (dir.join(p.file), next_of(&dir.join(p.file)));
            if !next.exists() && marker_of(&next).exists() && file.is_file() {
                let _ = fs::rename(marker_of(&next), marker_of(&file));
            }
        }
    }
    for e in CATALOG {
        for p in parts(e).into_iter().filter(|p| unpacked(p)) {
            let at = installed(dir, p);
            let old = with_suffix(&at, ".old");
            let _ = fs::remove_dir_all(with_suffix(&at, ".unpacking"));
            if !old.exists() {
                continue;
            }
            if at.join("model.mil").is_file() {
                let _ = fs::remove_dir_all(&old);
                let _ = fs::remove_file(marker_of(&old));
            } else {
                let _ = fs::remove_dir_all(&at);
                let _ = fs::rename(&old, &at);
                let _ = fs::rename(marker_of(&old), marker_of(&at));
            }
        }
    }
}

/// Whether e has a download that checked and waits to be put in place.
pub fn pending(dir: &Path, e: &Entry) -> bool {
    parts(e).into_iter().any(|p| waiting(dir, p))
}

/// e's downloads that checked, put in place: a file over the one it
/// replaces, with its record; a Core ML archive unpacked over its encoder,
/// the old one kept aside until the new one is whole. Only while no engine
/// holds e's files, which the caller makes sure of: Windows renames no
/// file that is open, and Core ML may still read a folder it loaded.
pub fn settle(dir: &Path, e: &Entry) -> Result<(), String> {
    for p in parts(e) {
        if !waiting(dir, p) {
            continue;
        }
        if unpacked(p) {
            #[cfg(any(target_os = "macos", target_os = "ios"))]
            model::unpack_encoder(&dir.join(p.file), &installed(dir, p))?;
            continue;
        }
        let (file, next) = (dir.join(p.file), next_of(&dir.join(p.file)));
        fs::rename(&next, &file)
            .map_err(|err| format!("couldn't put {} in place: {err}", file.display()))?;
        let _ = fs::rename(marker_of(&next), marker_of(&file));
    }
    Ok(())
}

/// Settle, for downloads that replace nothing: a new edition's encoder,
/// unpacked where none is in place. What replaces a file in use waits for
/// settle.
pub fn settle_new(dir: &Path, e: &Entry) -> Result<(), String> {
    for p in parts(e) {
        if unpacked(p) && waiting(dir, p) && !installed(dir, p).exists() {
            #[cfg(any(target_os = "macos", target_os = "ios"))]
            model::unpack_encoder(&dir.join(p.file), &installed(dir, p))?;
        }
    }
    Ok(())
}

/// That an NPU refused one of a model's editions here.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Refusal {
    pub model: String,
    pub edition: String,
    /// The SHA-256 of the encoder it refused.
    pub encoder: String,
    pub here: String,
    pub why: String,
}

/// The refusals recorded in a models folder (refusals.json).
#[derive(Default)]
pub struct Refusals(pub Vec<Refusal>);

fn refusals_in(dir: &Path) -> PathBuf {
    dir.join("refusals.json")
}

impl Refusals {
    pub fn read(dir: &Path) -> Refusals {
        Refusals(
            fs::read(refusals_in(dir))
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default(),
        )
    }

    /// Why ed of e was refused, where that holds: for this device's system,
    /// app and driver (here), and this encoder. A new one of any tries again.
    pub fn holds(&self, e: &Entry, ed: &Edition, d: &Device) -> Option<&str> {
        let enc = ed.encoder.as_ref()?;
        self.0
            .iter()
            .find(|r| {
                r.model == e.name
                    && r.edition == ed.id
                    && r.encoder == enc.sha256
                    && r.here == d.here
            })
            .map(|r| r.why.as_str())
    }

    fn write(&self, dir: &Path) {
        let _ = fs::create_dir_all(dir);
        if let Ok(b) = serde_json::to_vec_pretty(&self.0) {
            let _ = fs::write(refusals_in(dir), b);
        }
    }
}

/// An NPU refused ed of e here (why): its encoder deleted, 714 MB for
/// v2's graph, and recorded (Refusals) where it was the catalog's. An
/// Older one refused says nothing of the catalog's, so it is only deleted,
/// and Update or Download offers the catalog's again (android-9950x,
/// 2026-11-08). Its model file stays: the engine may have it open, and it
/// goes with the model.
pub fn refuse(dir: &Path, e: &Entry, ed: &Edition, d: &Device, why: &str) {
    let Some(enc) = ed.encoder.as_ref() else {
        return;
    };
    crate::npucheck::clear(dir, e.name, Some(ed.id));
    if have(dir, enc) == Have::Current {
        let mut r = Refusals::read(dir);
        r.0.retain(|x| !(x.model == e.name && x.edition == ed.id));
        r.0.push(Refusal {
            model: e.name.into(),
            edition: ed.id.into(),
            encoder: enc.sha256.into(),
            here: d.here.clone(),
            why: why.into(),
        });
        r.write(dir);
        // nothing runs its slim file while the refusal holds: beside a
        // whole .pkf it waits for a retry, counted in the model's size;
        // alone it would be a file Manage models never shows (snappy,
        // 2026-11-08), so it goes, and a retry fetches it again (12 MB
        // for v2)
        if !have(dir, e.whole()).here() {
            remove_part(dir, &ed.model);
        }
    }
    remove_part(dir, enc);
}

/// Whether the test-only switch PIQUITO_REFUSE_NPU=1 is set: every NPU then
/// refuses, so that a refusal's path can be walked on any device.
pub fn refusing_for_test() -> bool {
    std::env::var("PIQUITO_REFUSE_NPU").is_ok_and(|v| v == "1")
}

/// What runs: an edition, the model file it loads and its encoder.
#[derive(Clone, Debug)]
pub struct Runs {
    pub edition: &'static Edition,
    /// The file it loads: its own, or for an NPU's the whole .pkf.
    pub model_part: &'static Part,
    pub model: PathBuf,
    pub encoder: Option<PathBuf>,
}

/// ed of e as it can run from dir: its encoder here, and a model file it
/// can load, its own or for an NPU's the CPU's whole one, which the engine
/// runs with an encoder beside it as well. None where they aren't here.
pub fn here_of(dir: &Path, e: &Entry, ed: &'static Edition) -> Option<Runs> {
    let encoder = match &ed.encoder {
        Some(p) if have(dir, p).here() => Some(installed(dir, p)),
        Some(_) => return None,
        None => None,
    };
    let whole = e.whole();
    let model_part = if have(dir, &ed.model).here() {
        &ed.model
    } else if ed.npu() && have(dir, whole).here() {
        whole
    } else {
        return None;
    };
    Some(Runs {
        edition: ed,
        model_part,
        model: dir.join(model_part.file),
        encoder,
    })
}

/// What e runs on here: the chosen edition where it is here, else the
/// CPU's where its file is, else, where the CPU's is the one chosen for its
/// GPU, the NPU's that is here: what a version before 1.2.0 downloaded on an
/// M5 Ultra still runs on its Neural Engine. None for nothing to run.
pub fn runs(dir: &Path, e: &Entry, d: &Device, r: &Refusals) -> Option<Runs> {
    here_of(dir, e, choose(e, d, r))
        .or_else(|| here_of(dir, e, e.cpu()))
        .or_else(|| {
            e.editions
                .iter()
                .filter(|ed| d.gpu_first && ed.npu() && fit(ed, d) > 0)
                .filter(|ed| r.holds(e, ed, d).is_none())
                .find_map(|ed| here_of(dir, e, ed))
        })
}

/// What Manage models offers for a model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Nothing runs: the chosen edition's files.
    Download,
    /// The CPU's runs and an NPU's is chosen: its slim file and encoder. Or
    /// the NPU's runs and the whole model is chosen for the GPU: its file.
    Faster,
    /// The chosen one runs and a file of it is Older: the catalog's.
    Update,
}

/// An offer: what it is, its files, the bytes they come to and how many of
/// those a download that stopped kept.
#[derive(Clone, Debug)]
pub struct Offer {
    pub kind: Kind,
    pub files: Vec<&'static Part>,
    pub bytes: u64,
    pub kept: u64,
}

/// What Manage models offers for e, if anything. Only ever started by its
/// user: nothing downloads by itself.
pub fn offer(dir: &Path, e: &Entry, d: &Device, r: &Refusals) -> Option<Offer> {
    let chosen = choose(e, d, r);
    let own = |ed: &'static Edition| -> Vec<&'static Part> {
        [Some(&ed.model), ed.encoder.as_ref()]
            .into_iter()
            .flatten()
            .filter(|p| have(dir, p) != Have::Current && !waiting(dir, p))
            .collect()
    };
    let (kind, files) = match runs(dir, e, d, r) {
        None => (Kind::Download, own(chosen)),
        Some(now) if now.edition.id != chosen.id => (Kind::Faster, own(chosen)),
        Some(now) => {
            let used = [Some(now.model_part), now.edition.encoder.as_ref()];
            let older = used
                .into_iter()
                .flatten()
                .filter(|p| have(dir, p) == Have::Older && !waiting(dir, p))
                .collect();
            (Kind::Update, older)
        }
    };
    if files.is_empty() {
        return None;
    }
    let kept = files
        .iter()
        .map(|p| match have(dir, p) {
            Have::Partial(n) => n,
            _ => 0,
        })
        .sum();
    let bytes = files.iter().map(|p| p.bytes).sum();
    Some(Offer {
        kind,
        files,
        bytes,
        kept,
    })
}

/// A transcription ran on ed with the model file at model: once an NPU's
/// edition has run with its own slim file, the CPU's whole .pkf goes, on
/// every platform: v2 then takes 727 MB, where the
/// whole file beside it takes 1,339. One that ran from the whole file keeps
/// it. Whether the whole file went.
pub fn ran(dir: &Path, e: &Entry, ed: &Edition, model: &Path) -> bool {
    if !ed.npu() {
        return false;
    }
    // it ran: a refusal of it recorded before an update is spent
    let mut r = Refusals::read(dir);
    let n = r.0.len();
    r.0.retain(|x| !(x.model == e.name && x.edition == ed.id));
    if r.0.len() != n {
        r.write(dir);
    }
    if !model::same_file(model, &dir.join(ed.model.file)) {
        return false;
    }
    if have(dir, &ed.model) != Have::Current {
        return false;
    }
    let whole = e.whole();
    if !dir.join(whole.file).exists() {
        return false;
    }
    remove_part(dir, whole);
    true
}

/// A transcription ran on the GPU with e's whole .pkf at model, where the GPU
/// outruns the NPU (Device::gpu_first): the NPU's edition that ran before it,
/// its slim file and its encoder, goes, as the whole file goes once an NPU's
/// has run (ran). Whether anything went.
pub fn ran_on_gpu(dir: &Path, e: &Entry, d: &Device, model: &Path) -> bool {
    let whole = e.whole();
    if !d.gpu_first
        || !model::same_file(model, &dir.join(whole.file))
        || have(dir, whole) != Have::Current
    {
        return false;
    }
    let mut went = false;
    for ed in e.editions.iter().filter(|ed| ed.npu()) {
        for p in [Some(&ed.model), ed.encoder.as_ref()].into_iter().flatten() {
            went |= have(dir, p).here();
            remove_part(dir, p);
        }
    }
    went
}

/// Every trace of p in dir: in place (file or folder), its record, its
/// download's part, and a replacement waiting or half put in place.
pub fn remove_part(dir: &Path, p: &Part) {
    let at = installed(dir, p);
    let file = dir.join(p.file);
    for f in [
        file.clone(),
        with_suffix(&file, ".part"),
        next_of(&file),
        at.clone(),
    ] {
        let _ = fs::remove_file(&f);
        let _ = fs::remove_file(marker_of(&f));
    }
    for d in [
        at.clone(),
        with_suffix(&at, ".old"),
        with_suffix(&at, ".unpacking"),
    ] {
        let _ = fs::remove_dir_all(&d);
        let _ = fs::remove_file(marker_of(&d));
    }
}

/// e's refusals forgotten, as when it is deleted.
pub fn forget(dir: &Path, e: &Entry) {
    crate::npucheck::clear(dir, e.name, None);
    let mut r = Refusals::read(dir);
    let n = r.0.len();
    r.0.retain(|x| x.model != e.name);
    if r.0.len() != n {
        r.write(dir);
    }
}

/// A model as every platform's Manage models shows it.
#[derive(Clone, Debug, Serialize)]
pub struct View {
    #[serde(flatten)]
    pub entry: &'static Entry,
    /// The edition this device runs (choose).
    pub chosen: &'static str,
    pub runs: Option<RunsView>,
    /// Why the NPU refused the edition that fits best, where it did here.
    pub refused: Option<String>,
    pub offer: Option<OfferView>,
    /// The models that take a language's recordings from this one where it
    /// is in use (beside), here or to download.
    pub beside: Vec<Beside>,
    /// The bytes it takes here, where it runs: its files here. Where
    /// nothing runs, the chosen edition's, which its Download fetches.
    pub bytes: u64,
}

/// A model of one language, for the one that covers it too (View::beside).
#[derive(Clone, Debug, Serialize)]
pub struct Beside {
    pub language: &'static str,
    pub name: &'static str,
    /// It runs here, and so takes that language's recordings.
    pub here: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct RunsView {
    pub edition: &'static str,
    pub model: PathBuf,
    pub encoder: Option<PathBuf>,
}

#[derive(Clone, Debug, Serialize)]
pub struct OfferView {
    pub kind: Kind,
    /// All its files' bytes, and those a download that stopped kept.
    pub bytes: u64,
    pub kept: u64,
    pub files: Vec<&'static str>,
}

/// The view of e in dir for d.
pub fn view(dir: &Path, e: &'static Entry, d: &Device) -> View {
    let r = Refusals::read(dir);
    let chosen = choose(e, d, &r);
    let unrefused = best(e, d, |_| true);
    let refused = r.holds(e, unrefused, d).map(str::to_string);
    let runs = runs(dir, e, d, &r);
    let here: u64 = parts(e)
        .into_iter()
        .filter(|p| have(dir, p).here())
        .map(|p| p.bytes)
        .sum();
    // where nothing runs, a part here (a download stopped, or a refused
    // NPU's) isn't what Download fetches (snappy, 2026-11-08: "12 MB" on
    // the Download of the whole 624 MB file)
    let bytes = if runs.is_some() {
        here
    } else {
        [Some(&chosen.model), chosen.encoder.as_ref()]
            .into_iter()
            .flatten()
            .map(|p| p.bytes)
            .sum()
    };
    View {
        entry: e,
        chosen: chosen.id,
        runs: runs.map(|x| RunsView {
            edition: x.edition.id,
            model: x.model,
            encoder: x.encoder,
        }),
        refused,
        offer: offer(dir, e, d, &r).map(|o| OfferView {
            kind: o.kind,
            bytes: o.bytes,
            kept: o.kept,
            files: o.files.iter().map(|p| p.file).collect(),
        }),
        beside: beside(model::CATALOG, e)
            .into_iter()
            .map(|(language, e)| Beside {
                language,
                name: e.name,
                here: self::runs(dir, e, d, &r).is_some(),
            })
            .collect(),
        bytes,
    }
}

/// beside's models for general that run in dir, each with its language and
/// its model file here.
pub fn beside_here(
    dir: &Path,
    general: &Entry,
    d: &Device,
    r: &Refusals,
) -> Vec<(&'static str, &'static Entry, PathBuf)> {
    beside(model::CATALOG, general)
        .into_iter()
        .filter_map(|(l, e)| runs(dir, e, d, r).map(|x| (l, e, x.model)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "piquito-editions-test-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn device(system: &str, os: (u32, u32), qnn: Option<&str>) -> Device {
        Device {
            system: system.into(),
            os,
            qnn: qnn.map(str::to_string),
            here: format!("{system} test"),
            cores: 0,
            arm: false,
            gpu: false,
            gpu_first: false,
            memory: 0,
            probed: Vec::new(),
        }
    }

    /// Every device we know of, as its platform describes it, and the
    /// edition of each model it runs, by the model's name: libpiquito's
    /// tests/editions.tsv, which libpiquito's editioncheck holds its own reading
    /// of models.json to (core/editions.c), so the library and the app pick
    /// the same edition on every device. "-" is a model nothing runs unasked:
    /// one the app leaves out (build.rs, offered).
    const TABLE: &str = include_str!("../../vendor/piquito/tests/editions.tsv");

    /// The same devices and what they run of libpiquito's made-up catalog for
    /// the rules, tests/editions-rules.json
    const RULES_TABLE: &str = include_str!("../../vendor/piquito/tests/editions-rules.tsv");

    /// The model libpiquito's ed_best gives for a language on a device, of the
    /// catalog and of the made-up one: libpiquito's tests/best.tsv and
    /// tests/best-rules.tsv
    const BEST_TABLE: &str = include_str!("../../vendor/piquito/tests/best.tsv");
    const BEST_RULES_TABLE: &str = include_str!("../../vendor/piquito/tests/best-rules.tsv");

    /// Each model's bolts on each device: libpiquito's tests/bolts.tsv
    const BOLTS_TABLE: &str = include_str!("../../vendor/piquito/tests/bolts.tsv");

    /// What build.rs makes of the made-up catalog, by the rules that make
    /// the app's of models.json: RULES, the models it offers, with their
    /// editions
    mod rules {
        #![allow(dead_code)]
        use super::super::*;
        include!(concat!(env!("OUT_DIR"), "/rules.rs"));
    }

    /// A table's row: a device's name, the device, and each model's edition
    type Row = (String, Device, Vec<(String, String)>);

    /// A table's rows: each device, and the edition of each model it runs
    fn known(tsv: &str) -> Vec<Row> {
        let mut rows = tsv.lines().filter(|l| !l.is_empty() && !l.starts_with('#'));
        let head: Vec<&str> = rows
            .next()
            .expect("editions.tsv's header")
            .split('\t')
            .collect();
        assert_eq!(
            head[..4],
            ["device", "system", "os", "qnn"],
            "editions.tsv's columns"
        );
        rows.map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            assert_eq!(f.len(), head.len(), "editions.tsv: {l}");
            let (major, minor) = f[2]
                .split_once('.')
                .expect("editions.tsv: an os, major.minor");
            let os = (major.parse().unwrap(), minor.parse().unwrap());
            let qnn = (f[3] != "-").then_some(f[3]);
            // editions.tsv's gpu column, which editions-rules.tsv has not
            let first = 4 + usize::from(head[4] == "gpu");
            let gpu = if first > 4 { f[4] } else { "-" };
            let want = head[first..]
                .iter()
                .zip(&f[first..])
                .map(|(m, id)| (m.to_string(), id.to_string()))
                .collect();
            let d = Device {
                gpu: gpu != "-",
                gpu_first: gpu == "gpu+",
                ..device(f[1], os, qnn)
            };
            (f[0].to_string(), d, want)
        })
        .collect()
    }

    /// No device has two editions at the top: which one is never the
    /// catalog's order
    #[test]
    fn no_edition_ties_another() {
        for e in CATALOG {
            for (what, d, _) in known(TABLE) {
                let fits: Vec<u8> = e.editions.iter().map(|ed| fit(ed, &d)).collect();
                let top = *fits.iter().max().unwrap();
                let n = fits.iter().filter(|&&f| f == top).count();
                assert_eq!(n, 1, "{} on {what}: {n} editions fit at {top}", e.name);
            }
        }
    }

    /// Every model has one CPU edition, and every NPU edition the slim file
    #[test]
    fn every_model_has_one_cpu_edition() {
        for e in CATALOG {
            let cpus = e.editions.iter().filter(|ed| !ed.npu()).count();
            assert_eq!(cpus, 1, "{}", e.name);
            assert_eq!(e.whole().file, format!("{}.pkf", e.name));
            for ed in e.editions.iter().filter(|ed| ed.npu()) {
                assert_eq!(ed.model.file, format!("{}-slim.pkf", e.name), "{}", ed.id);
            }
            let mut ids: Vec<&str> = e.editions.iter().map(|ed| ed.id).collect();
            ids.sort();
            ids.dedup();
            assert_eq!(ids.len(), e.editions.len(), "{}: an id twice", e.name);
        }
    }

    /// A catalog held to a table: for each device, the edition of every
    /// model it offers is the table's, a column for each, and a model the
    /// table gives "-" isn't in it
    fn holds_to(tsv: &str, catalog: &[Entry]) {
        let r = Refusals::default();
        for (what, d, want) in known(tsv) {
            for e in catalog {
                assert!(
                    want.iter().any(|(m, _)| m == e.name),
                    "{}: no column in the table",
                    e.name
                );
            }
            for (name, id) in &want {
                match (catalog.iter().find(|e| e.name == name), id.as_str()) {
                    (None, "-") => {}
                    (Some(_), "-") => panic!("{name}: offered, where nothing runs it unasked"),
                    // a retired model's column, which its device's rows
                    // still hold, as models.json does
                    (None, _) if model::retired(name).is_some() => {}
                    (None, _) => panic!("{name}: in the table, not the catalog"),
                    (Some(e), id) => assert_eq!(choose(e, &d, &r).id, id, "{name} on {what}"),
                }
            }
        }
    }

    /// What each device gets: editions.tsv's edition of every model
    #[test]
    fn each_device_gets_its_edition() {
        let r = Refusals::default();
        holds_to(TABLE, CATALOG);
        // a Mac below the floor, an iPhone below iOS 18; no phone's graph on
        // Windows, nor one where the Hexagon has less VTCM than it was built for
        let v2 = crate::model::entry("parakeet-tdt-0.6b-v2").unwrap();
        for d in [
            device("macos", (11, 0), None),
            device("ios", (17, 0), None),
            device("windows", (0, 0), Some("2147483647,75,8,1,1")),
            device("windows", (0, 0), Some("2147483647,73,4,1,1")),
            device("linux", (0, 0), Some("60,73,8,1,1")),
            device("android", (36, 0), Some("snapdragon")),
        ] {
            assert_eq!(choose(v2, &d, &r).id, "cpu", "{d:?}");
        }
    }

    /// What the app leaves out of a catalog, on libpiquito's made-up one, as
    /// tests/editions-rules.tsv has it: a preview edition, and one that needs
    /// a later libpiquito, so the S24 runs the CPU's where the S25 still gets
    /// its graph; and a preview model, whole
    #[test]
    fn held_back_editions_are_never_chosen() {
        holds_to(RULES_TABLE, &rules_catalog());
    }

    /// The made-up catalog as the app's entries
    fn rules_catalog() -> Vec<Entry> {
        rules::RULES
            .iter()
            .map(
                |&(name, editions, languages, measured, released, everyday, units, speed)| Entry {
                    name,
                    key: name,
                    label: name,
                    about: "",
                    languages,
                    accuracy: "",
                    measured,
                    released,
                    family: "",
                    clean: false,
                    by: "",
                    everyday,
                    units,
                    speed,
                    announce_since: "",
                    announce: &[],
                    editions,
                },
            )
            .collect()
    }

    /// A device as libpiquito's best and bolts tables write one: system, os,
    /// qnn, cores ("-" not known), arm ("arm" or "-"), gpu ("gpu", "gpu+" where
    /// it outruns the NPU too, or "-"), memory in GiB ("-" not known)
    fn device_of(f: &[&str]) -> Device {
        let (major, minor) = f[1].split_once('.').expect("an os, major.minor");
        Device {
            cores: f[3].parse().unwrap_or(0),
            arm: f[4] == "arm",
            gpu: f[5].starts_with("gpu"),
            gpu_first: f[5] == "gpu+",
            memory: f[6].parse().unwrap_or(0),
            ..device(
                f[0],
                (major.parse().unwrap(), minor.parse().unwrap()),
                (f[2] != "-").then_some(f[2]),
            )
        }
    }

    /// The speeds the probe measured, as a table of libpiquito's writes them:
    /// "model=x,model=x", "-" for none
    fn probed_of(f: &str) -> Vec<Probed> {
        f.split(',')
            .filter(|t| *t != "-")
            .map(|t| {
                let (model, x) = t.split_once('=').expect("model=x");
                Probed {
                    model: model.to_string(),
                    x: x.parse().expect("a speed"),
                }
            })
            .collect()
    }

    /// The model for some languages, on the device of each row of a table of
    /// libpiquito's that its editioncheck holds ed_best to: the languages
    /// (comma-separated, the first the one spoken most) and the device
    /// (device_of), then the model, why, its units in the first language,
    /// its bolts here and the languages it lacks, "-" for none; where a row
    /// has a fourteenth column, the speeds the probe measured on the device
    /// (probed_of). With whys false, the model alone.
    fn best_holds_to(tsv: &str, catalog: &[Entry], whys: bool) {
        let mut rows = tsv.lines().filter(|l| !l.is_empty() && !l.starts_with('#'));
        let head =
            "languages\tsystem\tos\tqnn\tcores\tarm\tgpu\tmemory\tmodel\twhy\tunits\tbolts\tlacks";
        let header = rows.next().expect("a best table's header");
        assert!(
            header == head || header == format!("{head}\tspeeds"),
            "{header}"
        );
        let r = Refusals::default();
        let mut n = 0;
        for l in rows {
            let f: Vec<&str> = l.split('\t').collect();
            assert!(f.len() == 13 || f.len() == 14, "{l}");
            let d = Device {
                probed: f.get(13).map_or(Vec::new(), |f| probed_of(f)),
                ..device_of(&f[1..8])
            };
            let languages: Vec<&str> = f[0].split(',').collect();
            let got = recommend(catalog, &languages, &d, &r);
            let lacks = got.as_ref().map(|p| p.lacks.join(",")).unwrap_or_default();
            let (units, bolts) = got
                .as_ref()
                .map_or((String::from("-"), String::from("-")), |p| {
                    (
                        super::units(p.entry, languages[0]).to_string(),
                        super::bolts(p.entry, choose(p.entry, &d, &r), &d).to_string(),
                    )
                });
            let got = (
                got.as_ref().map_or("-", |p| p.entry.name),
                got.as_ref().map_or("-", |p| p.why.as_str()),
                units.as_str(),
                bolts.as_str(),
                if lacks.is_empty() {
                    "-"
                } else {
                    lacks.as_str()
                },
            );
            if whys {
                assert_eq!(got, (f[8], f[9], f[10], f[11], f[12]), "{l}");
            } else {
                assert_eq!(got.0, f[8], "{l}");
            }
            n += 1;
        }
        assert!(n > 0);
    }

    /// The app recommends the model for some languages that libpiquito does: on
    /// the catalog (tests/best.tsv) and on the made-up one, whose rows hold
    /// each clause of the rule (tests/best-rules.tsv). Why, too, on
    /// models.json as libpiquito reads it, the retired models with the
    /// catalog's: without v3 the app's Ultra is the only model for the
    /// languages only Parakeet lists, where libpiquito's is the more
    /// accurate of two.
    #[test]
    fn the_recommended_model_is_libpiquitos() {
        best_holds_to(BEST_TABLE, CATALOG, false);
        let mut all: Vec<Entry> = CATALOG.to_vec();
        all.extend(model::RETIRED.iter().map(|r| r.entry));
        all.sort_by_key(|e| model::MODELS.iter().position(|m| *m == e.name));
        best_holds_to(BEST_TABLE, &all, true);
        best_holds_to(BEST_RULES_TABLE, &rules_catalog(), true);
    }

    /// The bolts a list shows for a speed beside its fastest, as libpiquito's
    /// tests/hybrid.tsv has them, which its probecheck holds
    /// pk_probe_bolts to: x, max_x and the bolts
    #[test]
    fn a_list_shows_libpiquitos_bolts() {
        let tsv = include_str!("../../vendor/piquito/tests/hybrid.tsv");
        let mut rows = tsv.lines().filter(|l| !l.is_empty() && !l.starts_with('#'));
        assert_eq!(rows.next(), Some("x\tmax_x\tbolts"));
        let mut n = 0;
        for l in rows {
            let f: Vec<f64> = l.split('\t').map(|f| f.parse().unwrap()).collect();
            assert_eq!(f.len(), 3, "{l}");
            assert_eq!(hybrid_bolts(f[0], f[1]) as f64, f[2], "{l}");
            n += 1;
        }
        assert!(n > 0);
    }

    /// Japanese and another language: a general model and Haas beside it, on
    /// a Mac nano, whose English is as accurate as the 2B's by the units and
    /// whose download is smaller; Haas alone for Japanese alone; and no
    /// other language has a model of its own that recommend gives.
    #[test]
    fn a_language_with_a_model_of_its_own_gets_it_beside_a_general_one() {
        let r = Refusals::default();
        let mac = Device {
            cores: 12,
            arm: true,
            memory: 16,
            ..device("macos", (26, 0), None)
        };
        let set = |langs: &[&str], d: &Device| {
            let (g, with) = recommend_set(CATALOG, langs, d, &r).unwrap();
            let with: Vec<&str> = with.iter().map(|e| e.name).collect();
            (g.entry.name, with)
        };
        let (nano, haas) = ("cohere-transcribe-2.0-nano", "haas-ja-v1.5");
        assert_eq!(set(&["ja", "en"], &mac), (nano, vec![haas]));
        assert_eq!(set(&["en", "ja"], &mac), (nano, vec![haas]));
        assert_eq!(set(&["en", "ja", "ko"], &mac).1, [haas]);
        assert_eq!(set(&["ja"], &mac), (haas, vec![]));
        assert_eq!(set(&["en"], &mac).1, [""; 0]);
        // no general model covers Japanese and Russian
        assert_eq!(set(&["ja", "ru"], &mac).1, [""; 0]);
        // a Pi, where Haas is under 2 bolts and recommend gives nano
        let pi = Device {
            cores: 4,
            arm: true,
            memory: 4,
            ..device("linux", (0, 0), None)
        };
        assert_eq!(set(&["ja", "en"], &pi), (nano, vec![]));
        for l in CATALOG.iter().flat_map(|e| e.languages) {
            let own = only_language(recommend(CATALOG, &[l], &mac, &r).unwrap().entry);
            assert_eq!(own, (*l == "ja").then_some("ja"), "{l}");
        }
        // and the list says so: the general one first, then Haas
        let list = ranked(CATALOG, &["ja", "en"], &mac, &r);
        assert_eq!((list[0].name, list[0].recommended), (nano, true));
        assert_eq!((list[1].name, list[1].beside), (haas, Some("ja")));
        assert!(list[2..].iter().all(|m| m.beside.is_none()));
        let list = ranked(CATALOG, &["ja"], &mac, &r);
        assert_eq!((list[0].name, list[0].beside), (haas, None));
    }

    /// The models that take a language's recordings from the one in use:
    /// Haas from the two that cover Japanese, and none from another, nor
    /// Parakeet v2's English from any.
    #[test]
    fn haas_takes_japanese_from_the_models_that_cover_it() {
        for e in CATALOG {
            let got: Vec<_> = beside(CATALOG, e)
                .iter()
                .map(|(l, e)| (*l, e.name))
                .collect();
            match e.languages.contains(&"ja") && e.languages.len() > 1 {
                true => assert_eq!(got, [("ja", "haas-ja-v1.5")], "{}", e.name),
                false => assert!(got.is_empty(), "{}", e.name),
            }
        }
    }

    /// Where the probe has run, a list shows each model's bolts beside the
    /// fastest of those offered for the languages, and slow stays the
    /// absolute count. An M4 Pro's CPU on macOS 14 (no Core ML; the probe,
    /// libpiquito 455392a): for Chinese the 2B, at 83.5x, runs well and is
    /// recommended, and nano at 356.5x is the list's fastest, so the 2B
    /// shows 1 bolt beside nano's 3 and is not slow; without the probe the
    /// computer class's 18.5x leaves the 2B slow, and nano is recommended.
    #[test]
    fn probed_lists_weigh_speeds_against_the_fastest() {
        let d = Device {
            cores: 12,
            arm: true,
            memory: 48,
            ..device("macos", (14, 7), None)
        };
        let probed = Device {
            probed: probed_of(
                "parakeet-ultra=264.5,parakeet-tdt-0.6b-v3=262.4,parakeet-tdt-0.6b-v2=262.3,\
                 gigaam-multilingual-v2=146.4,cohere-transcribe-2.0-nano=356.5,cohere-transcribe-2.0=83.5",
            ),
            ..d.clone()
        };
        let r = Refusals::default();
        let row =
            |list: &[Ranked], name: &str| list.iter().find(|x| x.name == name).cloned().unwrap();
        let list = ranked(CATALOG, &["zh"], &probed, &r);
        assert_eq!(list[0].name, "cohere-transcribe-2.0");
        assert_eq!((list[0].bolts, list[0].slow), (1, false));
        assert_eq!(row(&list, "cohere-transcribe-2.0-nano").bolts, 3);
        let list = ranked(CATALOG, &["zh"], &d, &r);
        assert_eq!(list[0].name, "cohere-transcribe-2.0-nano");
        let two_b = row(&list, "cohere-transcribe-2.0");
        assert_eq!((two_b.bolts, two_b.slow), (1, true));
    }

    /// Each model's bolts on each device of libpiquito's tests/bolts.tsv,
    /// which its editioncheck holds ed_bolts to: "-" for a model the device
    /// runs nothing of unasked, or one the catalog no longer offers
    #[test]
    fn each_device_gets_libpiquitos_bolts() {
        let mut rows = BOLTS_TABLE
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'));
        let head: Vec<&str> = rows
            .next()
            .expect("bolts.tsv's header")
            .split('\t')
            .collect();
        assert_eq!(
            head[..8],
            ["device", "system", "os", "qnn", "cores", "arm", "gpu", "memory"]
        );
        let r = Refusals::default();
        let mut n = 0;
        for l in rows {
            let f: Vec<&str> = l.split('\t').collect();
            assert_eq!(f.len(), head.len(), "{l}");
            let d = device_of(&f[1..8]);
            for (name, want) in head[8..].iter().zip(&f[8..]) {
                let Some(e) = CATALOG.iter().find(|e| e.name == *name) else {
                    assert!(model::retired(name).is_some(), "{name}: not in the catalog");
                    continue;
                };
                let got = bolts(e, choose(e, &d, &r), &d).to_string();
                assert_eq!(got, *want, "{name} on {}", f[0]);
                n += 1;
            }
        }
        assert!(n > 0);
    }

    /// Units are models.json's meter: nano 5 in English and German, 3 in
    /// Chinese (2.94 points surely behind the 2B); Ultra 4 in English, and
    /// none drawn for it in Chinese, which it is not offered for
    #[test]
    fn units_are_the_meters() {
        let nano = model::entry("cohere-transcribe-2.0-nano").unwrap();
        let ultra = model::entry("parakeet-ultra").unwrap();
        assert_eq!(units(nano, "en"), 5);
        assert_eq!(units(nano, "de"), 5);
        assert_eq!(units(nano, "zh"), 3);
        assert_eq!(units(ultra, "en"), 4);
        let list = ranked(
            CATALOG,
            &["zh"],
            &device("macos", (26, 0), None),
            &Refusals::default(),
        );
        let ultra = list.iter().find(|r| r.name == "parakeet-ultra").unwrap();
        assert_eq!(ultra.dots, [("zh".to_string(), None)]);
    }

    /// The screens' list for German on a Mac: nano first, recommended as the
    /// smallest of the four with 5 units and 3 bolts (the list that showed
    /// nano at 4 dots above three 5-dot models before units), then by units,
    /// bolts and download the others offered for German, all at 3 bolts
    /// (the 2B at the 16e's 82.6x): Ultra's 580 MB before GigaAM's 718 MB
    /// and the 2B's 2,014 MB, then v2 and Haas, which are not;
    /// on a four-core laptop, a small computer, nano for Chinese, which runs
    /// well there (21.7x on a Pi 5), and the 2B, more accurate at 5.3x, slow;
    /// and on the 7c, eight Arm cores and no NPU QNN runs on, also a small
    /// computer, Russian's Ultra, at 15.8x the faster of two that do not run
    /// well, before GigaAM, the more accurate at 8.5x
    #[test]
    fn the_list_puts_the_recommended_first_then_coverage_then_units() {
        let r = Refusals::default();
        let mac = Device {
            cores: 12,
            memory: 16,
            ..device("macos", (26, 0), None)
        };
        let list = ranked(CATALOG, &["de"], &mac, &r);
        let names: Vec<&str> = list.iter().map(|r| r.name).collect();
        assert_eq!(
            names,
            [
                "cohere-transcribe-2.0-nano",
                "parakeet-ultra",
                "gigaam-multilingual-v2",
                "cohere-transcribe-2.0",
                "parakeet-tdt-0.6b-v2",
                "haas-ja-v1.5",
            ]
        );
        assert_eq!(list[0].why, Some(Why::Smaller));
        assert!(list[1..].iter().all(|r| r.why.is_none()));
        let units: Vec<Option<u8>> = list.iter().map(|r| r.dots[0].1).collect();
        assert_eq!(units, [Some(5), Some(5), Some(5), Some(5), None, None]);
        let bolts: Vec<u8> = list.iter().map(|r| r.bolts).collect();
        assert_eq!(bolts, [3; 6]);
        assert!(list.iter().all(|r| !r.slow));
        let laptop = Device {
            cores: 4,
            ..device("windows", (0, 0), None)
        };
        let list = ranked(CATALOG, &["zh"], &laptop, &r);
        assert_eq!(list[0].name, "cohere-transcribe-2.0-nano");
        assert_eq!((list[0].why, list[0].bolts), (Some(Why::RunsWell), 2));
        assert!(list[1].name == "cohere-transcribe-2.0" && list[1].slow && list[1].bolts == 1);
        let seven_c = Device {
            cores: 8,
            arm: true,
            ..device("windows", (0, 0), None)
        };
        let list = ranked(CATALOG, &["ru"], &seven_c, &r);
        assert_eq!(list[0].name, "parakeet-ultra");
        assert_eq!(list[0].why, Some(Why::Fastest));
        assert_eq!(list[1].name, "gigaam-multilingual-v2");
        assert_eq!((list[0].bolts, list[1].bolts), (1, 1));
        assert!(list.iter().all(|r| !r.slow));
        // on an iPhone of 6 GB the 2B, under its memory on the Neural
        // Engine, is slow where nano runs well
        let small = Device {
            memory: 5,
            ..device("ios", (26, 0), None)
        };
        let list = ranked(CATALOG, &["zh"], &small, &r);
        assert_eq!(list[0].name, "cohere-transcribe-2.0-nano");
        assert_eq!(list[0].why, Some(Why::RunsWell));
        assert!(list[1].name == "cohere-transcribe-2.0" && list[1].slow);
    }

    /// Russian on a phone with no NPU QNN runs on: Ultra, 2 bolts on the
    /// phone's CPU, where GigaAM, the more accurate (5 units to 4), runs
    /// there at 13.8x, slow. On the S24 GigaAM's QNN edition runs it at 3
    /// bolts (77.0x, the class's slowest chip), so it is first, the more
    /// accurate; and in Chinese, which GigaAM is not offered for, nothing
    /// on the S24 is called slow
    #[test]
    fn a_more_accurate_model_slow_here_is_said_to_be() {
        let phone = Device {
            cores: 8,
            arm: true,
            ..device("android", (34, 0), None)
        };
        let r = Refusals::default();
        let list = ranked(CATALOG, &["ru"], &phone, &r);
        assert_eq!(list[0].name, "parakeet-ultra");
        assert_eq!(list[0].why, Some(Why::RunsWell));
        assert!(list[1].name == "gigaam-multilingual-v2" && list[1].slow && list[1].bolts == 1);
        let s24 = Device {
            cores: 8,
            arm: true,
            ..device("android", (36, 0), Some("57,75,8,1,0"))
        };
        let list = ranked(CATALOG, &["ru"], &s24, &r);
        assert_eq!(list[0].name, "gigaam-multilingual-v2");
        assert_eq!(list[0].why, Some(Why::Accurate));
        assert_eq!(list[0].bolts, 3);
        assert!(list.iter().all(|r| !r.slow));
        let list = ranked(CATALOG, &["zh"], &s24, &r);
        assert!(list.iter().all(|r| !r.slow));
    }

    /// A language one model alone is offered for: GigaAM's Kazakh, no
    /// meter there, and the only model's why
    #[test]
    fn the_only_model_for_a_language_says_so() {
        let mac = device("macos", (26, 0), None);
        let list = ranked(CATALOG, &["kk", "en"], &mac, &Refusals::default());
        assert_eq!(list[0].name, "gigaam-multilingual-v2");
        assert_eq!(list[0].why, Some(Why::Only));
        assert_eq!(list[0].only, ["kk"]);
        assert!(list[1..].iter().all(|r| r.only.is_empty()));
    }

    /// Every language of the catalog's at once, more than a u32's bits:
    /// the list and the recommendation as for fewer, the model offered for
    /// the most of them first; and past MAX_LANGUAGES no recommendation,
    /// as libpiquito's ed_best gives none, the list still ordered
    #[test]
    fn more_than_32_languages_are_ranked() {
        let mut all: Vec<&str> = Vec::new();
        for e in CATALOG {
            for l in e.languages {
                if !all.contains(l) {
                    all.push(l);
                }
            }
        }
        assert!(all.len() > 32, "{} languages", all.len());
        let mac = device("macos", (26, 0), None);
        let r = Refusals::default();
        for langs in [&all[..33], &all[..]] {
            let list = ranked(CATALOG, langs, &mac, &r);
            assert_eq!(list.len(), CATALOG.len());
            assert!(list[0].recommended);
            assert!(list[1..].iter().all(|r| !r.recommended));
            let rec = recommend(CATALOG, langs, &mac, &r).unwrap();
            assert_eq!(rec.entry.name, list[0].name);
            let most = CATALOG
                .iter()
                .map(|e| langs.iter().filter(|l| e.languages.contains(l)).count())
                .max()
                .unwrap();
            let offered = |n: &str| {
                let e = CATALOG.iter().find(|e| e.name == n).unwrap();
                langs.iter().filter(|l| e.languages.contains(l)).count()
            };
            assert_eq!(offered(list[0].name), most);
            assert!(list.iter().all(|r| r.dots.len() == langs.len()));
        }
        let mut many: Vec<String> = all.iter().map(|l| l.to_string()).collect();
        for k in many.len()..=MAX_LANGUAGES {
            many.push(format!("x{k}"));
        }
        let many: Vec<&str> = many.iter().map(|l| l.as_str()).collect();
        assert!(recommend(CATALOG, &many, &mac, &r).is_none());
        let list = ranked(CATALOG, &many, &mac, &r);
        assert_eq!(list.len(), CATALOG.len());
        assert!(list.iter().all(|r| !r.recommended));
    }

    /// A release with no date is before any; a month and a day in it are
    /// not told apart
    #[test]
    fn a_later_release_is_told_by_its_date() {
        assert_eq!(newer("2026-09-23", "2025-08-14"), 1);
        assert_eq!(newer("2025-08-14", "2026-09"), -1);
        assert_eq!(newer("2025-08", "2025-08-14"), 0);
        assert_eq!(newer("2025-08", ""), 1);
        assert_eq!(newer("", "2025-08"), -1);
        assert_eq!(newer("", ""), 0);
    }

    /// A refusal holds for its device's here and its encoder: another app,
    /// system or driver, or a rebuilt encoder, tries the NPU again
    #[test]
    fn a_refusal_is_of_one_here_and_encoder() {
        let dir = scratch("refusal");
        let v2 = crate::model::entry("parakeet-tdt-0.6b-v2").unwrap();
        let s24 = device("android", (36, 0), Some("57,75,8,1,0"));
        let g = choose(v2, &s24, &Refusals::default());
        let graph = g.encoder.as_ref().unwrap();
        put(&dir, graph, Some(graph.sha256));
        refuse(&dir, v2, g, &s24, "QNN: no");
        let r = Refusals::read(&dir);
        assert_eq!(choose(v2, &s24, &r).id, "cpu");
        assert_eq!(r.holds(v2, g, &s24), Some("QNN: no"));
        let updated = Device {
            here: "android test, the next build".into(),
            ..s24.clone()
        };
        assert_eq!(choose(v2, &updated, &r).id, g.id);
        let mut rebuilt = Refusals::read(&dir);
        rebuilt.0[0].encoder = "0".repeat(64);
        assert_eq!(choose(v2, &s24, &rebuilt).id, g.id);
        // the view says why, apart from a model never downloaded
        let v = view(&dir, v2, &s24);
        assert_eq!(v.refused.as_deref(), Some("QNN: no"));
        assert!(v.runs.is_none());
        assert_eq!(v.offer.unwrap().kind, Kind::Download);
        forget(&dir, v2);
        assert!(Refusals::read(&dir).0.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    /// A refusal recorded with no whole .pkf here leaves no file Manage
    /// models can't show, and the view's size is the Download's; beside a
    /// whole file the slim one waits for a retry. A run spends a refusal.
    #[test]
    fn a_refusal_with_nothing_else_here_leaves_nothing() {
        let dir = scratch("refusal-alone");
        let v2 = crate::model::entry("parakeet-tdt-0.6b-v2").unwrap();
        let s24 = device("android", (36, 0), Some("57,75,8,1,0"));
        let g = choose(v2, &s24, &Refusals::default());
        let (slim, graph) = (&g.model, g.encoder.as_ref().unwrap());
        put(&dir, slim, Some(slim.sha256));
        put(&dir, graph, Some(graph.sha256));
        refuse(&dir, v2, g, &s24, "QNN: no");
        assert!(!dir.join(slim.file).exists() && !dir.join(graph.file).exists());
        let v = view(&dir, v2, &s24);
        assert!(v.runs.is_none());
        assert_eq!(v.refused.as_deref(), Some("QNN: no"));
        assert_eq!(v.bytes, v2.whole().bytes);
        let o = v.offer.unwrap();
        assert_eq!(
            (o.kind, o.files.clone()),
            (Kind::Download, vec![v2.whole().file])
        );
        // beside the whole file, the slim one stays
        let whole = v2.whole();
        put(&dir, whole, Some(whole.sha256));
        put(&dir, slim, Some(slim.sha256));
        put(&dir, graph, Some(graph.sha256));
        refuse(&dir, v2, g, &s24, "QNN: no");
        assert!(dir.join(slim.file).exists() && !dir.join(graph.file).exists());
        let v = view(&dir, v2, &s24);
        assert_eq!(v.runs.unwrap().edition, "cpu");
        assert_eq!(v.bytes, whole.bytes + slim.bytes);
        // the NPU's edition runs again after an update: its refusal goes
        assert!(!Refusals::read(&dir).0.is_empty());
        put(&dir, graph, Some(graph.sha256));
        ran(&dir, v2, g, &dir.join(slim.file));
        assert!(Refusals::read(&dir).0.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    /// An Older encoder refused is deleted and not recorded: the catalog's
    /// is offered again, and tried
    #[test]
    fn an_older_encoder_refused_blocks_nothing() {
        let dir = scratch("older-refused");
        let v2 = crate::model::entry("parakeet-tdt-0.6b-v2").unwrap();
        let s24 = device("android", (36, 0), Some("57,75,8,1,0"));
        let g = choose(v2, &s24, &Refusals::default());
        let (slim, graph) = (&g.model, g.encoder.as_ref().unwrap());
        put(&dir, slim, Some(slim.sha256));
        put(&dir, graph, Some(&"0".repeat(64)));
        refuse(&dir, v2, g, &s24, "QNN: no");
        assert!(Refusals::read(&dir).0.is_empty());
        assert!(!dir.join(graph.file).exists());
        assert_eq!(choose(v2, &s24, &Refusals::read(&dir)).id, g.id);
        let o = offer(&dir, v2, &s24, &Refusals::read(&dir)).unwrap();
        assert_eq!((o.kind, o.files[0].file), (Kind::Download, graph.file));
        let _ = fs::remove_dir_all(&dir);
    }

    /// A file of e's here as a download leaves it: of its size (sparse),
    /// with the record given
    fn put(dir: &Path, p: &Part, sha: Option<&str>) {
        let f = dir.join(p.file);
        File::create(&f).unwrap().set_len(p.bytes).unwrap();
        if let Some(sha) = sha {
            fs::write(marker_of(&f), format!("{sha}\n")).unwrap();
        }
    }

    /// A Core ML encoder unpacked, with the record given
    fn put_encoder(dir: &Path, p: &Part, sha: Option<&str>) {
        let at = installed(dir, p);
        fs::create_dir_all(&at).unwrap();
        fs::write(at.join("model.mil"), b"program").unwrap();
        if let Some(sha) = sha {
            fs::write(marker_of(&at), format!("{sha}\n")).unwrap();
        }
    }

    #[test]
    fn a_files_record_says_whether_it_is_the_catalogs() {
        let dir = scratch("states");
        let v2 = crate::model::entry("parakeet-tdt-0.6b-v2").unwrap();
        let (whole, mac) = (v2.whole(), device("macos", (15, 0), None));
        let coreml = choose(v2, &mac, &Refusals::default());
        let enc = coreml.encoder.as_ref().unwrap();
        assert_eq!(have(&dir, whole), Have::Absent);
        put(&dir, whole, Some(whole.sha256));
        assert_eq!(have(&dir, whole), Have::Current);
        put(&dir, whole, Some(&"0".repeat(64)));
        assert_eq!(have(&dir, whole), Have::Older);
        // no record, the catalog's size: taken for it until adopt reads it
        fs::remove_file(marker_of(&dir.join(whole.file))).unwrap();
        assert_eq!(have(&dir, whole), Have::Current);
        // an encoder folder with no record: 0.9.5's, Older
        put_encoder(&dir, enc, None);
        assert_eq!(have(&dir, enc), Have::Older);
        put_encoder(&dir, enc, Some(enc.sha256));
        assert_eq!(have(&dir, enc), Have::Current);
        let _ = fs::remove_dir_all(&dir);
    }

    /// adopt gives a file with no record its own SHA-256: the catalog's
    /// file becomes Current, any other Older
    #[test]
    fn adopt_reads_a_file_with_no_record_once() {
        let dir = scratch("adopt");
        let v2 = crate::model::entry("parakeet-tdt-0.6b-v2").unwrap();
        let slim = &v2.editions[1].model;
        put(&dir, slim, None);
        assert_eq!(have(&dir, slim), Have::Current);
        adopt(&dir);
        let zeros = format!("{:x}", Sha256::digest(vec![0u8; slim.bytes as usize]));
        assert_eq!(record(&dir.join(slim.file)), Some(zeros));
        assert_eq!(have(&dir, slim), Have::Older);
        // 0.9.6's refusals go
        fs::write(dir.join("parakeet-tdt-0.6b-v2-x1e80100.qnn.refused"), "x").unwrap();
        adopt(&dir);
        assert!(!dir
            .join("parakeet-tdt-0.6b-v2-x1e80100.qnn.refused")
            .exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn offers_download_faster_and_update() {
        let dir = scratch("offers");
        let v2 = crate::model::entry("parakeet-tdt-0.6b-v2").unwrap();
        let s25 = device("android", (36, 0), Some("69,79,8,1,0"));
        let r = Refusals::default();
        let npu = choose(v2, &s25, &r);
        let (slim, graph) = (&npu.model, npu.encoder.as_ref().unwrap());
        let o = offer(&dir, v2, &s25, &r).unwrap();
        assert_eq!(o.kind, Kind::Download);
        assert_eq!(o.bytes, slim.bytes + graph.bytes);
        // the whole file here: Faster, the slim file and the graph
        put(&dir, v2.whole(), Some(v2.whole().sha256));
        assert_eq!(runs(&dir, v2, &s25, &r).unwrap().edition.id, "cpu");
        let o = offer(&dir, v2, &s25, &r).unwrap();
        assert_eq!(o.kind, Kind::Faster);
        assert_eq!(
            o.files.iter().map(|p| p.file).collect::<Vec<_>>(),
            [slim.file, graph.file]
        );
        // both here: the NPU's runs from its own slim file, nothing offered
        put(&dir, slim, Some(slim.sha256));
        put(&dir, graph, Some(graph.sha256));
        let now = runs(&dir, v2, &s25, &r).unwrap();
        assert_eq!((now.edition.id, now.model_part.file), (npu.id, slim.file));
        assert!(offer(&dir, v2, &s25, &r).is_none());
        // a rebuilt graph in the catalog: Update, the graph alone
        put(&dir, graph, Some(&"0".repeat(64)));
        let o = offer(&dir, v2, &s25, &r).unwrap();
        assert_eq!(
            (o.kind, o.files[0].file, o.bytes),
            (Kind::Update, graph.file, graph.bytes)
        );
        // its download lands beside the old one, which runs until settle
        let next = landing(&dir, graph);
        assert_eq!(next, dir.join(format!("{}.next", graph.file)));
        File::create(&next).unwrap().set_len(graph.bytes).unwrap();
        fs::write(marker_of(&next), format!("{}\n", graph.sha256)).unwrap();
        assert!(pending(&dir, v2));
        assert!(offer(&dir, v2, &s25, &r).is_none());
        assert_eq!(have(&dir, graph), Have::Older);
        settle(&dir, v2).unwrap();
        assert!(!pending(&dir, v2));
        assert_eq!(have(&dir, graph), Have::Current);
        assert!(!next.exists());
        // run once on the NPU from its slim file: the whole file goes
        assert!(ran(&dir, v2, npu, &dir.join(slim.file)));
        assert_eq!(have(&dir, v2.whole()), Have::Absent);
        assert_eq!(runs(&dir, v2, &s25, &r).unwrap().edition.id, npu.id);
        let _ = fs::remove_dir_all(&dir);
    }

    /// A Mac or iPhone that put an encoder beside the whole file before
    /// 0.9.7 runs the Neural Engine from it, keeps it, and is offered the
    /// 0.9.6 encoder in place of 0.9.5's
    #[test]
    fn an_encoder_beside_the_whole_file_is_updated_and_kept() {
        let dir = scratch("mac-whole");
        let v2 = crate::model::entry("parakeet-tdt-0.6b-v2").unwrap();
        let mac = device("macos", (15, 0), None);
        let r = Refusals::default();
        let coreml = choose(v2, &mac, &r);
        let enc = coreml.encoder.as_ref().unwrap();
        put(&dir, v2.whole(), None);
        put_encoder(&dir, enc, None);
        let now = runs(&dir, v2, &mac, &r).unwrap();
        assert_eq!(
            (now.edition.id, now.model_part.file),
            ("coreml", v2.whole().file)
        );
        let o = offer(&dir, v2, &mac, &r).unwrap();
        assert_eq!(
            (o.kind, o.files.len(), o.files[0].file),
            (Kind::Update, 1, enc.file)
        );
        assert!(!ran(&dir, v2, coreml, &dir.join(v2.whole().file)));
        assert!(dir.join(v2.whole().file).exists());
        let _ = fs::remove_dir_all(&dir);
    }

    /// An M5 Ultra, whose GPU outruns its Neural Engine: what an earlier
    /// version downloaded still runs there, the whole model is offered as
    /// faster, and once that has run on the GPU the Neural Engine's goes. A
    /// base M6, whose GPU doesn't, is any other Mac.
    #[test]
    fn a_mac_whose_gpu_comes_first() {
        let dir = scratch("gpu-first");
        let e = crate::model::entry("parakeet-ultra").unwrap();
        let r = Refusals::default();
        let m6 = Device {
            gpu: true,
            ..device("macos", (27, 2), None)
        };
        let ultra = Device {
            gpu_first: true,
            ..m6.clone()
        };
        let ne = choose(e, &m6, &r);
        let enc = ne.encoder.as_ref().unwrap();
        assert_eq!((ne.id, choose(e, &ultra, &r).id), ("coreml", "cpu"));
        // a new download there: the whole model alone
        let o = offer(&dir, e, &ultra, &r).unwrap();
        assert_eq!((o.kind, o.bytes), (Kind::Download, e.whole().bytes));
        // the Neural Engine's, from before
        put(&dir, &ne.model, Some(ne.model.sha256));
        put_encoder(&dir, enc, Some(enc.sha256));
        let now = runs(&dir, e, &ultra, &r).unwrap();
        assert_eq!(
            (now.edition.id, now.model_part.file),
            ("coreml", ne.model.file)
        );
        assert!(now.encoder.is_some());
        let o = offer(&dir, e, &ultra, &r).unwrap();
        assert_eq!(
            (o.kind, o.files.len(), o.files[0].file),
            (Kind::Faster, 1, e.whole().file)
        );
        assert!(offer(&dir, e, &m6, &r).is_none());
        // the whole model here: it runs, with no encoder of the Neural
        // Engine's, and nothing is offered
        put(&dir, e.whole(), Some(e.whole().sha256));
        let whole = dir.join(e.whole().file);
        let now = runs(&dir, e, &ultra, &r).unwrap();
        assert_eq!((now.edition.id, &now.model), ("cpu", &whole));
        assert!(now.encoder.is_none());
        assert!(offer(&dir, e, &ultra, &r).is_none());
        // it ran on the GPU: a base M6 keeps both, an M5 Ultra the whole
        assert!(!ran_on_gpu(&dir, e, &m6, &whole));
        assert_eq!(have(&dir, enc), Have::Current);
        assert!(ran_on_gpu(&dir, e, &ultra, &whole));
        assert_eq!(
            (have(&dir, &ne.model), have(&dir, enc)),
            (Have::Absent, Have::Absent)
        );
        assert_eq!(have(&dir, e.whole()), Have::Current);
        assert!(!ran_on_gpu(&dir, e, &ultra, &whole));
        let _ = fs::remove_dir_all(&dir);
    }

    /// A file swap cut short between the file's rename and its record's:
    /// the record follows it at the next start
    #[test]
    fn a_file_swap_cut_short_gets_its_record() {
        let dir = scratch("recover-file");
        let graph = crate::model::entry("parakeet-tdt-0.6b-v2")
            .unwrap()
            .editions[2]
            .encoder
            .as_ref()
            .unwrap();
        put(&dir, graph, Some(&"0".repeat(64)));
        let next = next_of(&dir.join(graph.file));
        fs::write(marker_of(&next), format!("{}\n", graph.sha256)).unwrap();
        // read as it is even before recover runs, so that no first read
        // offers it again
        assert_eq!(have(&dir, graph), Have::Current);
        recover(&dir);
        assert_eq!(have(&dir, graph), Have::Current);
        assert!(!marker_of(&next).exists());
        let _ = fs::remove_dir_all(&dir);
    }

    /// An encoder swap cut short: the old folder comes back where the new
    /// one isn't whole, and goes where it is
    #[test]
    fn a_swap_cut_short_is_put_right() {
        let dir = scratch("recover");
        let enc = crate::model::entry("parakeet-tdt-0.6b-v2")
            .unwrap()
            .editions[1]
            .encoder
            .as_ref()
            .unwrap();
        let at = installed(&dir, enc);
        let old = with_suffix(&at, ".old");
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("model.mil"), b"old").unwrap();
        recover(&dir);
        assert_eq!(fs::read(at.join("model.mil")).unwrap(), b"old");
        fs::create_dir_all(&old).unwrap();
        recover(&dir);
        assert!(!old.exists() && at.join("model.mil").is_file());
        let _ = fs::remove_dir_all(&dir);
    }
}
