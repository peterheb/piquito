//! The models: which ones there are, where they live, and their download
//! from models.piquito.net, checked against the published size and SHA-256
//! before it is used. A download that stops (paused, or the connection
//! lost) keeps what it has, and the next one asks only for the rest.
//! PIQUITO_MODEL_BASE points the download somewhere else (a mirror, or a
//! local server while testing). Which of a model's editions runs here, and
//! what Manage models offers, is editions.rs's.

use crate::editions::{self, Device, Edition, Refusals, Runtime};
use crate::strings::Problem;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::Duration;

/// Whether this system is a Mac that runs a model's Core ML edition on the
/// Neural Engine: one on Core ML's floor (models.json's) or later, macOS 15, at 3x
/// the CPU's speed for v2 on an M4 Pro with 0.9.5's encoder (AliceBench,
/// 349x to 117x, WER 0.059% apart, 2026-11-02); 0.9.6's, with the position
/// term folded, takes 16% less time on an M4 (AliceBench v2, 354x to 423x,
/// 6 words of 27,118 different; libpiquito's tools/ane/CLIMB.md,
/// 2026-11-03). The choice itself is editions::choose's; this says where a
/// user's own copy of a catalog model may borrow its encoder (encoder_of),
/// and where piquito-cli downloads and loads one.
pub fn neural() -> bool {
    cfg!(target_os = "macos")
        && CATALOG
            .iter()
            .filter_map(Entry::coreml)
            .any(|ed| editions::fit(ed, Device::this()) > 0)
}

/// This PC's NPU as QNN describes it (engine::qnn_chip), on Windows on Arm,
/// asked once: QNN loads the NPU's library to say. None where it finds none
/// (a Snapdragon 7c, whose Hexagon QNN refuses; an Arm PC that is no
/// Snapdragon), where the app's folder has no QNN DLLs, and on every other
/// system (Device::this). Finding none is the ordinary answer and says
/// nothing: QNN's reason, seven lines of its own errors on an RTX Spark
/// (piquito-cli models, 2026-11-21), is printed only where PIQUITO_QNN_LOG
/// asks for QNN's messages.
pub fn chip() -> Option<&'static str> {
    #[cfg(all(windows, target_arch = "aarch64"))]
    {
        static CHIP: OnceLock<Option<String>> = OnceLock::new();
        CHIP.get_or_init(|| {
            if std::env::var_os("PIQUITO_QNN_LOG").is_some() {
                return crate::engine::qnn_chip()
                    .map_err(|why| eprintln!("piquito: no NPU: {why}"))
                    .ok();
            }
            hushed(|| crate::engine::qnn_chip().ok())
        })
        .as_deref()
    }
    #[cfg(not(all(windows, target_arch = "aarch64")))]
    None
}

/// f with the program's standard error sent nowhere, for QNN's libraries,
/// which print there themselves whatever log level they are given: six
/// "DSP_INFO UNSUPPORTED_KEY" lines before every piquito-cli answer on a
/// Snapdragon X Elite (snappy, 0.9.8's df0037e, 2026-11-22). Both the C
/// library's descriptor 2 and the process's handle are turned, since a DLL
/// may hold either, and both are put back (piquito-cli's own errors go
/// there after); NUL stays open, for a DLL that kept the handle it was
/// loaded under.
#[cfg(all(windows, target_arch = "aarch64"))]
fn hushed<T>(f: impl FnOnce() -> T) -> T {
    use std::os::raw::{c_char, c_int};
    const STD_ERROR_HANDLE: u32 = -12i32 as u32;
    const O_WRONLY: c_int = 1;
    extern "C" {
        fn _open(path: *const c_char, flags: c_int, ...) -> c_int;
        fn _dup(fd: c_int) -> c_int;
        fn _dup2(from: c_int, to: c_int) -> c_int;
        fn _close(fd: c_int) -> c_int;
        fn _get_osfhandle(fd: c_int) -> isize;
    }
    extern "system" {
        fn GetStdHandle(which: u32) -> isize;
        fn SetStdHandle(which: u32, handle: isize) -> i32;
    }
    unsafe {
        let nul = _open(c"NUL".as_ptr(), O_WRONLY);
        if nul < 0 {
            return f();
        }
        let handle = GetStdHandle(STD_ERROR_HANDLE);
        // -1 in a window's program, which has no descriptor 2 to turn
        let fd = _dup(2);
        if fd >= 0 {
            _dup2(nul, 2);
        }
        SetStdHandle(STD_ERROR_HANDLE, _get_osfhandle(nul));
        let out = f();
        // turning descriptor 2 closed the handle it stood on, which was
        // the process's: the one to put back is the descriptor's new one
        if fd >= 0 {
            _dup2(fd, 2);
            _close(fd);
            SetStdHandle(STD_ERROR_HANDLE, _get_osfhandle(2));
        } else {
            SetStdHandle(STD_ERROR_HANDLE, handle);
        }
        out
    }
}

/// Whether a family's models write clean as well as verbatim
/// (pk_model_caps' styles, which the Engine asks of a loaded file):
/// models.json names each model's family "so an app knows what a model can
/// be asked without loading it" (libpiquito, tools/catalog.py). Cohere's
/// and Haas's do; Parakeet's and GigaAM's write verbatim alone
/// (core/model.c, pk_model_caps_get).
pub const fn writes_clean(family: &str) -> bool {
    is(family, "cohere-asr") || is(family, "haas-tdt")
}

/// a == b, in a const
const fn is(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Entry {
    pub name: &'static str,
    /// Its name, and what it transcribes in a line, for piquito-cli; the
    /// window's are ui/locales' catalog.KEY and catalog.KEY.about (strings.rs).
    pub key: &'static str,
    pub label: &'static str,
    pub about: &'static str,
    /// What it transcribes, as ISO 639-1 codes in models.json's order (the
    /// window and the phones list them by name): the window offers the
    /// first model that speaks the system's language.
    pub languages: &'static [&'static str],
    /// Where its error rate in each language is, for a model of several:
    /// the window links to it under their list; "" for none.
    pub accuracy: &'static str,
    /// The error rate it was measured at in a language on a public set, a
    /// fraction (models.json's measured; 0.0192 is 1.92%), and the day or
    /// month its vendor published it, "" for none written.
    pub measured: &'static [(&'static str, f64)],
    pub released: &'static str,
    /// Its family (models.json's family), which Manage models finds a
    /// model's other size by, and its vendor (models.json's by).
    pub family: &'static str,
    pub by: &'static str,
    /// It writes clean as well as verbatim (writes_clean): the model menu's
    /// and Transcribe again's Transcript choice is offered for it.
    pub clean: bool,
    /// Its error rate in a language on an internal set of everyday
    /// recordings, a fraction (models.json's everyday), and its accuracy
    /// there in units, 0 to 5 (models.json's meter): what
    /// editions::recommend and the lists' meter go by.
    pub everyday: &'static [(&'static str, f64)],
    pub units: &'static [(&'static str, u8)],
    /// Its real-time factor on each class of device (editions::Class), the
    /// slowest measured in it or an estimate (models.json's speed), 0 for
    /// none: what its bolts are (editions::bolts).
    pub speed: [f64; 6],
    /// The app version it came in and the languages the start screen names
    /// it to where it is more accurate than the model in use (models.json's
    /// announce, chosen by hand a release at a time): "" and none for a
    /// model without (announced).
    pub announce_since: &'static str,
    pub announce: &'static [&'static str],
    /// The ways to run it (editions::Edition): the CPU's, its whole .pkf,
    /// first, and one for each NPU it has an encoder for.
    pub editions: &'static [Edition],
}

impl Entry {
    /// The CPU's edition: every model has one (every_model_has_one_cpu_edition).
    pub fn cpu(&self) -> &'static Edition {
        self.editions
            .iter()
            .find(|ed| !ed.npu())
            .expect("a catalog model without a CPU edition")
    }

    /// The whole .pkf, which runs on any CPU.
    pub fn whole(&self) -> &'static Part {
        &self.cpu().model
    }

    /// The Core ML edition, the Neural Engine's, where it has one.
    pub fn coreml(&self) -> Option<&'static Edition> {
        self.editions
            .iter()
            .find(|ed| matches!(ed.runtime, Runtime::CoreMl { .. }))
    }

    /// The slim .pkf the NPU editions load, where it has one.
    pub fn slim(&self) -> Option<&'static Part> {
        self.editions.iter().find(|ed| ed.npu()).map(|ed| &ed.model)
    }
}

/// The model that says who speaks when (build.rs's DIARIZER, models.json's
/// default diarizer): its name, its licence, and its file, which runs on any
/// CPU and is downloaded the first time speakers are asked for.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Diarizer {
    pub name: &'static str,
    pub license: &'static str,
    pub model: Part,
}

/// The diarizer's model in the app's models, where it has been downloaded.
pub fn diarizer_file(data: &Path) -> Option<PathBuf> {
    let p = data.join("models").join(DIARIZER?.model.file);
    p.is_file().then_some(p)
}

/// The speaker embedder's model (build.rs's EMBEDDER, models.json's first
/// embed entry), which recognizes a speaker across recordings (voices.rs):
/// in the app's models where it has been downloaded. PIQUITO_EMBEDDER, a
/// .pkf's path, stands for it, for work on the app before the file is
/// served.
pub fn embedder_file(data: &Path) -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("PIQUITO_EMBEDDER").map(PathBuf::from) {
        return p.is_file().then_some(p);
    }
    let p = data.join("models").join(EMBEDDER?.model.file);
    p.is_file().then_some(p)
}

/// The speaker models, a set ("they come as a set"):
/// the diarizer, which says who speaks when, and where the build has one
/// the embedder, which recognizes a speaker across recordings. Speakers is
/// on with all of them here and off without: they are asked for together,
/// shown as one in Manage models and deleted together, and none is ever
/// fetched by itself (the embedder was, quietly, until then).
pub fn speaker_set() -> Vec<Diarizer> {
    DIARIZER.into_iter().chain(EMBEDDER).collect()
}

/// Whether the whole set is here: Speakers can be on.
pub fn speakers_here(data: &Path) -> bool {
    diarizer_file(data).is_some() && (EMBEDDER.is_none() || embedder_file(data).is_some())
}

/// The set's files in dir that are not here, to download: each under the
/// diarizer's name, which the set's download goes by.
pub fn speakers_wanted(dir: &Path) -> Vec<Wanted> {
    let name = DIARIZER.map(|d| d.name).unwrap_or_default();
    speaker_set()
        .iter()
        .map(|d| Wanted {
            name: name.into(),
            ..Wanted::diarizer(dir, d)
        })
        .filter(|w| !w.here())
        .collect()
}

/// delete_speakers, for the phones, whose set is the diarizer.
pub fn delete_diarizer(dir: &Path, _d: &Diarizer, part: bool) -> Result<(), String> {
    delete_speakers(dir, part)
}

/// The speaker models' files in dir, the models folder, deleted to free
/// their room, as Manage models deletes a model's: each model and what a
/// download of it kept, or with part what the download kept alone, each
/// with its record that it checked (mark). Nothing may have them loaded:
/// on Windows a file that is mapped can't be deleted.
pub fn delete_speakers(dir: &Path, part: bool) -> Result<(), String> {
    let mut files = Vec::new();
    for d in speaker_set() {
        let w = Wanted::diarizer(dir, &d);
        files.push(w.part);
        if !part {
            files.push(w.dst);
        }
    }
    for f in &files {
        match fs::remove_file(f) {
            Err(err) if err.kind() != io::ErrorKind::NotFound => {
                return Err(format!("{err}\n{}", f.display()))
            }
            _ => {}
        }
        unmark(f);
    }
    Ok(())
}

/// A file models.piquito.net serves, under the first twelve digits of its
/// SHA-256 (part_url): file is its name with its extension.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Part {
    pub file: &'static str,
    pub bytes: u64,
    pub sha256: &'static str,
}

// The models and their editions are libpiquito's models.json's: build.rs's
// catalog writes those the app offers into OUT_DIR/catalog.rs, with each
// model's languages and DEFAULT_BASE, where the files are. It offers what
// piquito-c picks unasked: the stable models that transcribe, with their
// stable editions, that the libpiquito vendored loads (its PIQUITO_VERSION, each
// one's `needs`). A preview, a diarizer, or a model for a later libpiquito is
// piquito-c's to list (`piquito-c models --all`), not the app's. The CPU's
// edition is the whole .pkf. Every NPU's reads the slim file, the model without its
// encoder (`piquito-tools slim`), with an encoder built for that NPU from the
// same checkpoint, whose SHA-256 each names and libpiquito holds them to.
//
// - Core ML's: the encoder as a compiled Core ML model, int8, in an Apple
//   Archive (tools/ane/encoder.py, then `aa archive`). It runs from macOS 15
//   and iOS 18, whose Core ML first has what npu/ane.m asks of it
//   (MLModelAsset's modelAssetWithURL: and functionNamesWithCompletionHandler:,
//   MLModelConfiguration's functionName; the SDK's CoreML headers), so a Mac
//   on macOS 12 to 14, above the app's floor, takes the CPU's. For v2 559 MB
//   in all where its .pkf is 624, and the same transcript as the .pkf with
//   that encoder, which runs at 271x on an M1 iPad (AliceBench v2, against
//   0.9.5's 242x; libpiquito's tools/ane/CLIMB.md, 2026-11-03).
// - QNN's: a graph compiled by Qualcomm's QNN on a PC from the whole .pkf,
//   for one chip (npu/qnn.h, PIQUITO_QNN_TARGET), named in QNN's words
//   (pk_qnn_chip): the SoC's number in QNN's table, its Hexagon's version,
//   its VTCM in MB, and whether it has DLBC and a signed PD. A Snapdragon
//   X's QNN on Windows names no SoC (2147483647,73,8,1,1 on snappy's X1E,
//   2026-11-05) and takes its Hexagon's graph, an X2 the SC8480XP's. No
//   phone compiles one: the Android app ships no compiler. For v2 727 MB
//   with the slim file where its .pkf is 624. With the PC's graph the Galaxy
//   S24 Ultra (SM8650) ran AliceBench at 167x and the Galaxy S25 Ultra
//   (SM8750) at 206x, each phone's test.wav to every digit what its own
//   compile of the graph wrote; with graph 1 the Googlebook (X1E80100)
//   wrote the slim file's transcript word for word what the whole one wrote
//   with the same graph (libpiquito's tools/qnn/CLIMB.md, 2026-11-03). On
//   Windows on Arm a graph ran a chapter at 155x to the CPU's 115x on a
//   Snapdragon X Elite with 1/22 the CPU time (snappy, ch01, 2026-11-05),
//   and the X2 Elite's ran AliceBench at 221.3x (x2elite, ALICEBENCH.md,
//   2026-11-08).
include!(concat!(env!("OUT_DIR"), "/catalog.rs"));

/// The models models.piquito.net serves that the window offers:
/// piquito-tools' conversions of NVIDIA's checkpoints and of Moondream's
/// Parakeet Ultra, post-trained from NVIDIA's v3 (CC-BY-4.0), with what the
/// window says of each; what each one does is from its model card.
/// Parakeet Ultra is the multilingual model from 0.9.9: on FLEURS's 25
/// languages its word error rate is 15.8% below v3's (12.62% to 10.62%,
/// better in 23 of them), and on long recordings 18% below v3's with the
/// retry on (libpiquito's PKT-47, Studio, 2026-11-17).
///
/// Cohere Transcribe 2 from 1.0, GigaAM Multilingual v2 from 1.1,
/// Haas-ja-v1.5 from 1.2. Which one
/// a person starts on is editions::recommend's, libpiquito's ed_best: of
/// those offered for their languages, the ones that run well here (2 bolts
/// or more), then the most accurate by units, then the fastest, then the
/// smaller download; where none runs well, the fastest. So nano for English
/// and most of the fourteen; the 2B for Chinese, Greek, Polish, Portuguese
/// and Arabic where it runs well; GigaAM for Russian and Romanian where it
/// runs well (Ultra elsewhere) and for the CIS languages only it lists;
/// Haas for Japanese alone where it runs well (nano elsewhere);
/// Ultra for the European languages only Parakeet lists. The table is
/// libpiquito's tests/best.tsv.
///
/// The lists of models show them in editions::ranked's order: the
/// recommended first, then by coverage, units, bolts and download.
pub const CATALOG: &[Entry] = &[
    Entry {
        name: "cohere-transcribe-2.0-nano",
        key: "cohere-nano",
        label: "Cohere nano",
        about: "14 languages, Chinese, Japanese, Korean and Arabic among them",
        languages: COHERE_TRANSCRIBE_2_0_NANO_LANGUAGES,
        accuracy: "",
        measured: COHERE_TRANSCRIBE_2_0_NANO_MEASURED,
        released: COHERE_TRANSCRIBE_2_0_NANO_RELEASED,
        family: COHERE_TRANSCRIBE_2_0_NANO_FAMILY,
        by: COHERE_TRANSCRIBE_2_0_NANO_BY,
        clean: writes_clean(COHERE_TRANSCRIBE_2_0_NANO_FAMILY),
        everyday: COHERE_TRANSCRIBE_2_0_NANO_EVERYDAY,
        units: COHERE_TRANSCRIBE_2_0_NANO_UNITS,
        speed: COHERE_TRANSCRIBE_2_0_NANO_SPEED,
        announce_since: COHERE_TRANSCRIBE_2_0_NANO_ANNOUNCE_SINCE,
        announce: COHERE_TRANSCRIBE_2_0_NANO_ANNOUNCE,
        editions: COHERE_TRANSCRIBE_2_0_NANO,
    },
    Entry {
        name: "cohere-transcribe-2.0",
        key: "cohere",
        label: "Cohere 2B",
        about: "14 languages, larger and more accurate than nano",
        languages: COHERE_TRANSCRIBE_2_0_LANGUAGES,
        accuracy: "",
        measured: COHERE_TRANSCRIBE_2_0_MEASURED,
        released: COHERE_TRANSCRIBE_2_0_RELEASED,
        family: COHERE_TRANSCRIBE_2_0_FAMILY,
        by: COHERE_TRANSCRIBE_2_0_BY,
        clean: writes_clean(COHERE_TRANSCRIBE_2_0_FAMILY),
        everyday: COHERE_TRANSCRIBE_2_0_EVERYDAY,
        units: COHERE_TRANSCRIBE_2_0_UNITS,
        speed: COHERE_TRANSCRIBE_2_0_SPEED,
        announce_since: COHERE_TRANSCRIBE_2_0_ANNOUNCE_SINCE,
        announce: COHERE_TRANSCRIBE_2_0_ANNOUNCE,
        editions: COHERE_TRANSCRIBE_2_0,
    },
    Entry {
        name: "parakeet-ultra",
        key: "multilingual",
        label: "Parakeet Ultra",
        // Greek is withheld (models.json): Cohere's models are offered there
        about: "24 European languages",
        languages: PARAKEET_ULTRA_LANGUAGES,
        // the model card's table of each language's word error rate
        accuracy: "https://huggingface.co/moondream/parakeet-ultra#fleurs",
        measured: PARAKEET_ULTRA_MEASURED,
        released: PARAKEET_ULTRA_RELEASED,
        family: PARAKEET_ULTRA_FAMILY,
        by: PARAKEET_ULTRA_BY,
        clean: writes_clean(PARAKEET_ULTRA_FAMILY),
        everyday: PARAKEET_ULTRA_EVERYDAY,
        units: PARAKEET_ULTRA_UNITS,
        speed: PARAKEET_ULTRA_SPEED,
        announce_since: PARAKEET_ULTRA_ANNOUNCE_SINCE,
        announce: PARAKEET_ULTRA_ANNOUNCE,
        editions: PARAKEET_ULTRA,
    },
    Entry {
        name: "gigaam-multilingual-v2",
        key: "gigaam",
        label: "GigaAM",
        // Dutch is withheld (models.json): it writes speaker labels no one said
        about: "20 languages, Russian, Kazakh, Uzbek and Georgian among them",
        languages: GIGAAM_MULTILINGUAL_V2_LANGUAGES,
        accuracy: "",
        measured: GIGAAM_MULTILINGUAL_V2_MEASURED,
        released: GIGAAM_MULTILINGUAL_V2_RELEASED,
        family: GIGAAM_MULTILINGUAL_V2_FAMILY,
        by: GIGAAM_MULTILINGUAL_V2_BY,
        clean: writes_clean(GIGAAM_MULTILINGUAL_V2_FAMILY),
        everyday: GIGAAM_MULTILINGUAL_V2_EVERYDAY,
        units: GIGAAM_MULTILINGUAL_V2_UNITS,
        speed: GIGAAM_MULTILINGUAL_V2_SPEED,
        announce_since: GIGAAM_MULTILINGUAL_V2_ANNOUNCE_SINCE,
        announce: GIGAAM_MULTILINGUAL_V2_ANNOUNCE,
        editions: GIGAAM_MULTILINGUAL_V2,
    },
    Entry {
        name: "haas-ja-v1.5",
        key: "haas",
        label: "Haas",
        about: "Japanese only",
        languages: HAAS_JA_V1_5_LANGUAGES,
        accuracy: "",
        measured: HAAS_JA_V1_5_MEASURED,
        released: HAAS_JA_V1_5_RELEASED,
        family: HAAS_JA_V1_5_FAMILY,
        by: HAAS_JA_V1_5_BY,
        clean: writes_clean(HAAS_JA_V1_5_FAMILY),
        everyday: HAAS_JA_V1_5_EVERYDAY,
        units: HAAS_JA_V1_5_UNITS,
        speed: HAAS_JA_V1_5_SPEED,
        announce_since: HAAS_JA_V1_5_ANNOUNCE_SINCE,
        announce: HAAS_JA_V1_5_ANNOUNCE,
        editions: HAAS_JA_V1_5,
    },
    Entry {
        name: "parakeet-tdt-0.6b-v2",
        key: "english",
        label: "Parakeet v2",
        about: "English only",
        languages: PARAKEET_TDT_0_6B_V2_LANGUAGES,
        accuracy: "",
        measured: PARAKEET_TDT_0_6B_V2_MEASURED,
        released: PARAKEET_TDT_0_6B_V2_RELEASED,
        family: PARAKEET_TDT_0_6B_V2_FAMILY,
        by: PARAKEET_TDT_0_6B_V2_BY,
        clean: writes_clean(PARAKEET_TDT_0_6B_V2_FAMILY),
        everyday: PARAKEET_TDT_0_6B_V2_EVERYDAY,
        units: PARAKEET_TDT_0_6B_V2_UNITS,
        speed: PARAKEET_TDT_0_6B_V2_SPEED,
        announce_since: PARAKEET_TDT_0_6B_V2_ANNOUNCE_SINCE,
        announce: PARAKEET_TDT_0_6B_V2_ANNOUNCE,
        editions: PARAKEET_TDT_0_6B_V2,
    },
];

/// A model the window offered once, and the one that took its place: its
/// files are still read where they are here, a transcription runs on it
/// until the new one is (usable), and once the new one has downloaded it is
/// deleted (retire). piquito-cli still downloads it by name.
pub struct Retired {
    pub entry: Entry,
    pub by: &'static str,
}

/// v3, the multilingual model until 0.9.9, whose place Parakeet Ultra took (in its place by itself, with a line to say so).
pub const RETIRED: &[Retired] = &[Retired {
    entry: Entry {
        name: "parakeet-tdt-0.6b-v3",
        key: "multilingual",
        label: "Parakeet v3",
        about: "the multilingual model before Parakeet Ultra",
        languages: PARAKEET_TDT_0_6B_V3_LANGUAGES,
        accuracy: "https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3#multilingual-asr",
        measured: PARAKEET_TDT_0_6B_V3_MEASURED,
        released: PARAKEET_TDT_0_6B_V3_RELEASED,
        family: PARAKEET_TDT_0_6B_V3_FAMILY,
        by: PARAKEET_TDT_0_6B_V3_BY,
        clean: writes_clean(PARAKEET_TDT_0_6B_V3_FAMILY),
        everyday: PARAKEET_TDT_0_6B_V3_EVERYDAY,
        units: PARAKEET_TDT_0_6B_V3_UNITS,
        speed: PARAKEET_TDT_0_6B_V3_SPEED,
        announce_since: PARAKEET_TDT_0_6B_V3_ANNOUNCE_SINCE,
        announce: PARAKEET_TDT_0_6B_V3_ANNOUNCE,
        editions: PARAKEET_TDT_0_6B_V3,
    },
    by: "parakeet-ultra",
}];

/// A model the window offers, or a retired one, by its name: for the
/// phones' bridges, whose settings may still name v3 and whose files they
/// still run and delete.
pub fn any_entry(name: &str) -> Option<&'static Entry> {
    entry(name).or_else(|| retired(name).map(|r| &r.entry))
}

/// The retired models that run in dir, each with its successor's name: the
/// phones list them after the catalog's, for a transcription to run on
/// until the successor is here (in_use), and never in Manage models.
pub fn retired_here(dir: &Path) -> impl Iterator<Item = &'static Retired> + '_ {
    RETIRED.iter().filter(move |r| have_any(dir, &r.entry))
}

/// A retired model by its name.
pub fn retired(name: &str) -> Option<&'static Retired> {
    RETIRED.iter().find(|r| r.entry.name == name)
}

/// The model a transcription runs on for the name settings give: the
/// catalog's, or a retired one's until its successor is here.
pub fn in_use(dir: &Path, name: &str) -> Option<&'static Entry> {
    if let Some(e) = entry(name) {
        return Some(e);
    }
    let r = retired(name)?;
    let by = entry(r.by)?;
    Some(if have_any(dir, by) { by } else { &r.entry })
}

/// The retired model in use: the one settings name, or the one a file of
/// the person's own is a copy of (Settings::model_file_is), which is used
/// in its place.
fn retired_in_use(s: &Settings) -> Option<&'static Retired> {
    match s.model_file {
        Some(_) => retired(s.model_file_is.as_deref()?),
        None => retired(s.model.as_deref()?),
    }
}

/// The successor to offer where the model in use is a retired one: the
/// retired model transcribes until the person downloads the successor,
/// which is never downloaded unasked. A retired model
/// that is only here, which piquito-cli may have downloaded by name, is left
/// alone.
pub fn successor_wanted(data: &Path) -> Option<&'static Entry> {
    let by = entry(retired_in_use(&load_settings(data))?.by)?;
    (!have_any(&data.join("models"), by)).then_some(by)
}

/// Once a retired model's successor is here, where the model in use is the
/// retired one (retired_in_use): settings name the successor, the retired
/// model's files go where nothing maps them (mapped, the caller's: the
/// engine may hold the file), a file of the person's own that was its copy
/// is let go and left where it is, and it is returned, for the line that
/// says so (Settings::replaced keeps it until the window has shown it).
/// None otherwise.
pub fn retire(data: &Path, mapped: impl Fn(&Path) -> bool) -> Option<&'static Retired> {
    let dir = data.join("models");
    let mut s = load_settings(data);
    let r = retired_in_use(&s)?;
    let by = entry(r.by)?;
    if !have_any(&dir, by) {
        return None;
    }
    let own = s.model_file.take().is_some();
    s.model_file_is = None;
    s.model = Some(by.name.to_string());
    s.replaced = Some(r.entry.name.to_string());
    save_settings(data, &s).ok()?;
    // a file of the person's own is theirs, wherever it is: let go, kept
    if own {
        return Some(r);
    }
    for p in editions::parts(&r.entry) {
        if !mapped(&editions::installed(&dir, p)) {
            editions::remove_part(&dir, p);
        }
    }
    editions::forget(&dir, &r.entry);
    Some(r)
}

pub fn entry(name: &str) -> Option<&'static Entry> {
    CATALOG.iter().find(|e| e.name == name)
}

/// The app's data folder's name in the system's (dirs::data_dir): the app's
/// own, as someone looking for its models finds it, and lowercase on Linux,
/// as a program's folders in ~/.local/share are.
#[cfg(target_os = "linux")]
pub const DATA_FOLDER: &str = "piquito";
#[cfg(not(target_os = "linux"))]
pub const DATA_FOLDER: &str = "Piquito";

/// Its name before 1.0: Tauri's for it, tauri.conf.json's identifier, which
/// stays the Mac App Store's bundle id, so the folder no longer follows it.
const DATA_FOLDER_BEFORE: &str = "net.pktito.app";

/// The app's data folder, its settings, models, recent list and voices, for
/// the window (main.rs) and piquito-cli alike: DATA_FOLDER in the system's
/// data folder. The first call in a process moves the folder from its name
/// before 1.0 (moved_in), so each program calls it as it starts.
pub fn data_dir() -> Option<PathBuf> {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    DIR.get_or_init(|| dirs::data_dir().map(|d| moved_in(&d)))
        .clone()
}

/// The data folder in parent: DATA_FOLDER, renamed from DATA_FOLDER_BEFORE
/// where that one is there and DATA_FOLDER is not. A rename that fails (on
/// Windows, a file in it open in another program) leaves the folder as it
/// was, to be used where it is this time, and says why; the next start
/// tries again. Where the other program started at the same moment has
/// moved it, the moved one is used.
fn moved_in(parent: &Path) -> PathBuf {
    let new = parent.join(DATA_FOLDER);
    let old = parent.join(DATA_FOLDER_BEFORE);
    if fs::symlink_metadata(&new).is_ok() || !old.is_dir() {
        return new;
    }
    match fs::rename(&old, &new) {
        Ok(()) => new,
        Err(_) if new.is_dir() => new,
        Err(e) => {
            eprintln!(
                "piquito: the data folder stays {} this time: it could not be renamed {} ({e})",
                old.display(),
                new.display()
            );
            old
        }
    }
}

/// path, a model file the engine has loaded, the one in use: the catalog
/// model whose own file it is, however the path to it is written, else a
/// file of the user's
pub fn choose_file(data: &Path, path: &Path) -> Result<(), String> {
    let mut s = load_settings(data);
    let dir = data.join("models");
    match CATALOG.iter().find(|e| same_file(&file_in(&dir, e), path)) {
        Some(e) => {
            (s.model, s.model_file, s.model_file_is) = (Some(e.name.to_string()), None, None)
        }
        None => {
            s.model_file = Some(path.to_path_buf());
            // a copy of a catalog or retired model, downloaded by hand: the
            // window names it as that model (main.rs, status), a retired
            // one's successor is offered (successor_wanted), and on a Mac
            // its Core ML encoder serves it too (encoder_of)
            s.model_file_is = copy_of(path).map(|e| e.name.to_string());
        }
    }
    save_settings(data, &s)
}

/// The models a file of the person's own may be a copy of: the catalog's,
/// then the retired ones, which an older download or another app may have
/// left.
fn known() -> impl Iterator<Item = &'static Entry> {
    CATALOG.iter().chain(RETIRED.iter().map(|r| &r.entry))
}

/// The catalog or retired model whose whole .pkf has this size and SHA-256:
/// the phones' bridges, which hash a file as they copy it in.
pub fn known_copy(bytes: u64, sha: &str) -> Option<&'static Entry> {
    known().find(|e| e.whole().bytes == bytes && e.whole().sha256 == sha)
}

/// The catalog or retired model the file at path is, byte for byte: its
/// size, then its SHA-256 (a second or two for 624 MB, once, when it is
/// chosen).
pub fn copy_of(path: &Path) -> Option<&'static Entry> {
    let size = fs::metadata(path).ok()?.len();
    if !known().any(|e| e.whole().bytes == size) {
        return None;
    }
    let mut file = File::open(path).ok()?;
    known_copy(size, &sha256(&mut file, &Ctl::default()).ok()?)
}

/// What e runs on in dir on this computer (editions::runs).
pub fn runs(dir: &Path, e: &Entry) -> Option<editions::Runs> {
    editions::runs(dir, e, Device::this(), &Refusals::read(dir))
}

/// The NPU's encoder for the model file at path: a catalog model's, where
/// what it runs on (runs) loads that file with one, on a Mac its Core ML
/// encoder and on Windows on Arm this PC's graph; or on a Mac, for a file of
/// the user's own that is a catalog model's copy (Settings::model_file_is),
/// that model's Core ML encoder.
pub fn encoder_of(data: &Path, path: &Path) -> Option<PathBuf> {
    let dir = data.join("models");
    for e in CATALOG {
        if let Some(r) = runs(&dir, e).filter(|r| same_file(&r.model, path)) {
            return r.encoder;
        }
    }
    let s = load_settings(data);
    let own = s.model_file.as_deref().is_some_and(|f| same_file(f, path));
    // a copy of the user's own, whole, runs on a GPU that outruns the NPU
    let npu = neural() && !Device::this().gpu_first;
    let e = any_entry(s.model_file_is.as_deref().filter(|_| npu && own)?)?;
    have_encoder(&dir, e).then(|| encoder_in(&dir, e))
}

/// A transcription ran with the model file at path on an NPU: where that is
/// a catalog model's own slim file, its whole .pkf goes (editions::ran).
pub fn ran_on_npu(data: &Path, path: &Path) {
    let dir = data.join("models");
    for e in CATALOG {
        if let Some(r) = runs(&dir, e).filter(|r| same_file(&r.model, path)) {
            editions::ran(&dir, e, r.edition, path);
        }
    }
}

/// A transcription ran with the model file at path on the GPU: where that
/// outruns the NPU and the file is a catalog model's whole .pkf, the NPU's
/// edition of it goes (editions::ran_on_gpu).
pub fn ran_on_gpu(data: &Path, path: &Path) {
    let dir = data.join("models");
    for e in CATALOG {
        editions::ran_on_gpu(&dir, e, Device::this(), path);
    }
}

/// The models folder, catalog model and edition whose installed encoder is
/// at encoder, where one is.
pub fn npu_edition(encoder: &Path) -> Option<(&Path, &'static Entry, &'static editions::Edition)> {
    let dir = encoder.parent()?;
    CATALOG.iter().find_map(|e| {
        e.editions
            .iter()
            .find(|ed| {
                ed.encoder
                    .as_ref()
                    .is_some_and(|p| same_file(&editions::installed(dir, p), encoder))
            })
            .map(|ed| (dir, e, ed))
    })
}

/// An NPU refused the encoder at encoder, a catalog model's (why):
/// recorded for this computer, and the encoder deleted (editions::refuse).
pub fn refuse_npu(encoder: &Path, why: &str) {
    let Some(dir) = encoder.parent() else {
        return;
    };
    for e in CATALOG {
        for ed in e.editions {
            if ed
                .encoder
                .as_ref()
                .is_some_and(|p| same_file(&editions::installed(dir, p), encoder))
            {
                editions::refuse(dir, e, ed, Device::this(), why);
            }
        }
    }
}

/// The catalog model whose file path is, whole or slim, in data's models.
pub fn catalog_file(data: &Path, path: &Path) -> Option<&'static Entry> {
    let dir = data.join("models");
    CATALOG
        .iter()
        .find(|e| same_file(&file_in(&dir, e), path) || same_file(&slim_in(&dir, e), path))
}

/// Whether a and b are one file: the same path, or the same once each is
/// canonical (through links and .., and on Windows in its \\?\ form)
pub fn same_file(a: &Path, b: &Path) -> bool {
    a == b || matches!((fs::canonicalize(a), fs::canonicalize(b)), (Ok(x), Ok(y)) if x == y)
}

/// The model file to transcribe with: the user's own, else the catalog
/// model in use, if it is on this computer.
pub fn usable(data: &Path, s: &Settings) -> Option<PathBuf> {
    if let Some(p) = s.model_file.as_ref().filter(|p| p.is_file()) {
        return Some(p.clone());
    }
    let dir = data.join("models");
    file_of(&dir, in_use(&dir, s.model.as_deref()?)?)
}

/// The models here that take a language's recordings from the one at path
/// (editions::beside_here), where that is the catalog model in use and not
/// chosen for every recording (Settings::alone): a file of the person's own
/// is theirs to try, on whatever they give it.
pub fn others(data: &Path, s: &Settings, path: &Path) -> Vec<(&'static str, PathBuf)> {
    if s.model_file.is_some() || s.alone {
        return Vec::new();
    }
    let dir = data.join("models");
    catalog_file(data, path).map_or(Vec::new(), |e| {
        editions::beside_here(&dir, e, Device::this(), &Refusals::read(&dir))
            .into_iter()
            .map(|(l, _, p)| (l, p))
            .collect()
    })
}

/// e's model file in dir that runs here (runs), if one does.
pub fn file_of(dir: &Path, e: &Entry) -> Option<PathBuf> {
    runs(dir, e).map(|r| r.model)
}

/// Whether e is here to transcribe with, in any edition (file_of).
pub fn have_any(dir: &Path, e: &Entry) -> bool {
    file_of(dir, e).is_some()
}

/// The files Manage models' offer for e fetches (editions::offer), in
/// order, each to where it lands (editions::landing); none where nothing is
/// offered.
pub fn wanted(dir: &Path, e: &Entry) -> Vec<Wanted> {
    editions::offer(dir, e, Device::this(), &Refusals::read(dir))
        .map(|o| o.files.iter().map(|p| Wanted::part(dir, e, p)).collect())
        .unwrap_or_default()
}

/// What a download of e that stopped kept, deleted: every file of e's that
/// what runs (runs) doesn't use, whole or in part, and of the ones it uses
/// a replacement's part, or one that checked and waits (editions::landing).
pub fn remove_parts(dir: &Path, e: &Entry) -> Result<(), String> {
    let now = runs(dir, e);
    let used = |p: &Part| {
        now.as_ref().is_some_and(|r| {
            r.model_part.file == p.file || r.edition.encoder.is_some_and(|q| q.file == p.file)
        })
    };
    for p in editions::parts(e) {
        if !used(p) {
            editions::remove_part(dir, p);
            continue;
        }
        let w = Wanted::part(dir, e, p);
        for f in [w.part, w.dst].iter().filter(|f| **f != dir.join(p.file)) {
            match fs::remove_file(f) {
                Err(err) if err.kind() != io::ErrorKind::NotFound => {
                    return Err(format!("{err}\n{}", f.display()))
                }
                _ => {}
            }
            unmark(f);
        }
    }
    Ok(())
}

/// The Core ML encoder beside the catalog model whose file path is (whole or
/// slim), where it has one.
pub fn encoder_for(dir: &Path, path: &Path) -> Option<PathBuf> {
    if !neural() {
        return None;
    }
    let e = CATALOG
        .iter()
        .find(|e| same_file(&file_in(dir, e), path) || same_file(&slim_in(dir, e), path))?;
    have_encoder(dir, e).then(|| encoder_in(dir, e))
}

/// The Core ML encoder out of its Apple Archive (`aa archive` of the
/// compiled model) into dst, by Apple Archive's own library (apple_archive),
/// on the Mac and on iOS alike: unpacked beside it first and renamed into
/// place whole, so that an encoder in place is a whole one (have_encoder),
/// and the archive deleted after. Only an archive whose SHA-256 checked
/// comes here (editions::settle).
pub fn unpack_encoder(archive: &Path, dst: &Path) -> Result<(), String> {
    let mut work = dst.as_os_str().to_owned();
    work.push(".unpacking");
    let work = PathBuf::from(work);
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).map_err(|err| format!("couldn't make {}: {err}", work.display()))?;
    let fail = |why: String| {
        let _ = fs::remove_dir_all(&work);
        Err(why)
    };
    if let Err(why) = apple_archive::extract(archive, &work) {
        return fail(why);
    }
    if !work.join("model.mil").is_file() {
        return fail(format!("{} holds no Core ML model", archive.display()));
    }
    // the encoder it replaces aside until the new one is in place, so that
    // one cut short between the two is put right (editions::recover)
    let mut old = dst.as_os_str().to_owned();
    old.push(".old");
    let old = PathBuf::from(old);
    let _ = fs::remove_dir_all(&old);
    if dst.exists() {
        fs::rename(dst, &old)
            .map_err(|err| format!("couldn't move {} aside: {err}", dst.display()))?;
    }
    fs::rename(&work, dst)
        .map_err(|err| format!("couldn't put {} in place: {err}", dst.display()))?;
    let _ = fs::remove_file(marker_of(dst));
    let _ = fs::rename(marker_of(archive), marker_of(dst));
    let _ = fs::remove_file(archive);
    let _ = fs::remove_dir_all(&old);
    Ok(())
}

/// Apple Archive's library (libAppleArchive, from macOS 11 and iOS 14),
/// which macOS's aa is a front for: one way to unpack an encoder on the Mac
/// and on iOS, which has no aa to run, so the Mac's tests cover the iPhone's.
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod apple_archive {
    use std::ffi::{c_char, c_int, c_void, CString};
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;

    /// An AAByteStream or AAArchiveStream
    type Stream = *mut c_void;
    /// AA_FLAG_IGNORE_EPERM: an attribute the app may not set, such as an
    /// owner, left as it is rather than failing the whole
    const IGNORE_EPERM: u64 = 1 << 0;
    const O_RDONLY: c_int = 0;

    #[link(name = "AppleArchive")]
    unsafe extern "C" {
        fn AAFileStreamOpenWithPath(path: *const c_char, flags: c_int, mode: u16) -> Stream;
        fn AADecompressionInputStreamOpen(compressed: Stream, flags: u64, threads: c_int)
            -> Stream;
        fn AADecodeArchiveInputStreamOpen(
            stream: Stream,
            msg_data: *mut c_void,
            msg_proc: *const c_void,
            flags: u64,
            threads: c_int,
        ) -> Stream;
        fn AAExtractArchiveOutputStreamOpen(
            dir: *const c_char,
            msg_data: *mut c_void,
            msg_proc: *const c_void,
            flags: u64,
            threads: c_int,
        ) -> Stream;
        fn AAArchiveStreamProcess(
            from: Stream,
            to: Stream,
            msg_data: *mut c_void,
            msg_proc: *const c_void,
            flags: u64,
            threads: c_int,
        ) -> isize;
        fn AAArchiveStreamClose(s: Stream) -> c_int;
        fn AAByteStreamClose(s: Stream) -> c_int;
    }

    /// archive's entries into dir, which is there: aa extract -i archive -d dir.
    pub fn extract(archive: &Path, dir: &Path) -> Result<(), String> {
        let c = |p: &Path| {
            CString::new(p.as_os_str().as_bytes())
                .map_err(|_| format!("{} has a NUL in its name", p.display()))
        };
        let (from, to) = (c(archive)?, c(dir)?);
        let none = std::ptr::null_mut();
        let no_proc = std::ptr::null();
        // SAFETY: each stream reads the one opened before it and is closed
        // before it, each once; a NULL stream is none, which closes as
        // nothing; threads 0 is the library's choice
        let (done, closed) = unsafe {
            let file = AAFileStreamOpenWithPath(from.as_ptr(), O_RDONLY, 0);
            if file.is_null() {
                return Err(format!("couldn't open {}", archive.display()));
            }
            let inflate = AADecompressionInputStreamOpen(file, 0, 0);
            let decode = match inflate.is_null() {
                true => none,
                false => AADecodeArchiveInputStreamOpen(inflate, none, no_proc, 0, 0),
            };
            let out = match decode.is_null() {
                true => none,
                false => {
                    AAExtractArchiveOutputStreamOpen(to.as_ptr(), none, no_proc, IGNORE_EPERM, 0)
                }
            };
            let done = match out.is_null() {
                true => -1,
                false => AAArchiveStreamProcess(decode, out, none, no_proc, 0, 0),
            };
            // the extraction's last writes come as it closes, which says
            // whether they did (AAExtractArchiveOutputStreamOpen)
            let closed = match out.is_null() {
                true => -1,
                false => AAArchiveStreamClose(out),
            };
            AAArchiveStreamClose(decode);
            AAByteStreamClose(inflate);
            AAByteStreamClose(file);
            (done, closed)
        };
        if done < 0 || closed < 0 {
            return Err(format!("couldn't unpack {}", archive.display()));
        }
        Ok(())
    }
}

/// Elsewhere no edition has a Core ML encoder (editions::fit), so none
/// comes to be unpacked.
#[cfg(not(any(target_os = "macos", target_os = "ios")))]
mod apple_archive {
    use std::path::Path;

    pub fn extract(archive: &Path, _dir: &Path) -> Result<(), String> {
        Err(format!(
            "{}: a Core ML encoder unpacks only on Apple's systems",
            archive.display()
        ))
    }
}

/// What the app remembers between runs: the catalog model in use, or a
/// model file of the user's own, used instead when set; how it saves; and
/// the window's size as the user last left it, in logical pixels.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub model: Option<String>,
    /// The model in use is for every recording, chosen by itself where
    /// Automatic was offered in its place. False is Automatic: a recording
    /// that begins in a language another model here takes from the one in
    /// use (editions::beside_here) is that one's (others).
    pub alone: bool,
    pub model_file: Option<PathBuf>,
    /// The catalog model model_file is a copy of, where it is one (copy_of).
    pub model_file_is: Option<String>,
    /// A retired model that settings named, until the window has said its
    /// successor took its place (retire).
    pub replaced: Option<String>,
    /// A retired model's successor the person said Not now to: the window
    /// stops offering it on the start screen, and Manage models still does.
    pub declined: Option<String>,
    /// The window's language where one was chosen in Select language
    /// (strings.rs, choose), by its tag; None for the system's.
    pub language: Option<String>,
    pub prefs: Prefs,
    pub window: Option<[f64; 2]>,
    /// The app version that ran here last (ran_before): what a new model's
    /// announce goes by.
    pub ran: Option<String>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    /// Save beside the file transcribed, with no dialog.
    pub next_to_original: bool,
    /// Each segment's time before its text, in .txt and .md.
    pub times: bool,
    /// Times in frames, not seconds and hundredths.
    pub frames: bool,
    /// The frame rate an audio file's times are counted in.
    pub fps: f64,
    /// A video's frames counted at its own rate; false counts them at fps too.
    pub video_rate: bool,
    /// Playback's speed, one of the window's 0.75 to 2.
    pub speed: f64,
    /// Playback's volume, 0 to 1.
    pub volume: f64,
    /// A wide window's recent list's width in pixels; 0 for its default.
    pub side: f64,
    /// Who said what: a transcription runs the diarizer too, once its model
    /// is here. The ready screen's switch, and only that: a transcript's
    /// own switch shows or hides its speakers and a running file's turns
    /// them off or on for that file. On to begin with
    /// on a desktop, one voice showing nothing more than without; the phones begin with it off, where it takes about
    /// twice as long (the S25: 54 to 57 s against 20 to 28 s).
    pub speakers: bool,
    /// The speakers' names in a line over the transcript, each of which
    /// finds where they speak. Off to begin with: they are in the Speakers
    /// menu, and eight of them were two lines of a 680 px window.
    pub names: bool,
    /// What a recognized name's mark means has been read: the line that
    /// says so under the strip, the first time a name is recognized, was
    /// closed (app.js, voicesShown).
    pub recognized_seen: bool,
    /// What the start screen offered that Not now was said to (app.js,
    /// offers: a better model, a faster or newer edition, a speaker model),
    /// by its key: offered there again only when it is something else.
    pub offers_seen: Vec<String>,
    /// A new model's offer (app.js, moreAccurate), by its key, kept from the
    /// run that first made it, after an upgrade (announced), until Not now,
    /// the model's download or a change of languages it no longer fits.
    pub pending_offer: Option<String>,
    /// The person's languages, Manage models' chips, the first the one a
    /// new transcription's model is chosen for; empty until they change
    /// them, the system's language then (app.js, myLangs).
    pub languages: Vec<String>,
    /// The model chosen in Manage models for each of them, by language:
    /// the first language's is the model in use (choose_model), another's
    /// what Transcribe again starts on for a transcript in it. A language
    /// not here has editions::best_for's.
    pub chosen: std::collections::BTreeMap<String, String>,
    /// Transcripts written clean, the model menu's Transcript choice: the
    /// fillers ("uh", "um") and repeated words left out, by a model that
    /// writes both ways (engine::style_for); verbatim to begin with, as
    /// a transcript is the words said unless someone asks for less.
    pub clean: bool,
}

impl Default for Prefs {
    fn default() -> Prefs {
        Prefs {
            next_to_original: true,
            times: false,
            frames: false,
            fps: 24.0,
            video_rate: true,
            speed: 1.0,
            volume: 1.0,
            side: 0.0,
            speakers: true,
            names: false,
            recognized_seen: false,
            offers_seen: Vec::new(),
            pending_offer: None,
            languages: Vec::new(),
            chosen: Default::default(),
            clean: false,
        }
    }
}

pub fn settings_path(data: &Path) -> PathBuf {
    data.join("settings.json")
}

pub fn load_settings(data: &Path) -> Settings {
    fs::read(settings_path(data))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// The version that ran here before this run, and this one recorded in its
/// place, once a run, before the window asks (main.rs, RAN_BEFORE): none
/// where there were no settings, a first run, whose setup chooses its
/// model; "0.0.0" for settings from before 1.1.0, which recorded none.
pub fn ran_before(data: &Path, now: &str) -> Option<String> {
    let had = settings_path(data).is_file();
    let mut s = load_settings(data);
    let before = had.then(|| s.ran.clone().unwrap_or_else(|| "0.0.0".into()));
    s.ran = Some(now.into());
    let _ = save_settings(data, &s);
    before
}

/// A version as models.json and Cargo.toml write it, "1.1.0", as numbers
/// that order as versions do; a pre-release, "1.1.0-rc.2", as its release
/// (libpiquito's tools/catalog.py, version). None for one that isn't.
pub fn version(v: &str) -> Option<(u32, u32, u32)> {
    let mut n = v.split('-').next()?.split('.').map(|x| x.parse().ok());
    let v = (n.next()??, n.next()??, n.next()??);
    n.next().is_none().then_some(v)
}

/// The languages e is announced to on this run (models.json's announce):
/// its own where it came in after the version that ran here before and no
/// later than this build, else none. A first run, with no version before,
/// is told nothing.
pub fn announced(e: &Entry, before: Option<&str>, build: &str) -> &'static [&'static str] {
    match (
        version(e.announce_since),
        before.and_then(version),
        version(build),
    ) {
        (Some(since), Some(before), Some(build)) if before < since && since <= build => e.announce,
        _ => &[],
    }
}

pub fn save_settings(data: &Path, s: &Settings) -> Result<(), String> {
    fs::create_dir_all(data).map_err(|e| e.to_string())?;
    fs::write(settings_path(data), serde_json::to_vec_pretty(s).unwrap()).map_err(|e| e.to_string())
}

/// Where e lives once it is downloaded into dir.
pub fn file_in(dir: &Path, e: &Entry) -> PathBuf {
    dir.join(format!("{}.pkf", e.name))
}

/// Where e's Core ML encoder lives once it is unpacked into dir (a
/// directory, as Core ML compiles it), named as the iOS app names it.
pub fn encoder_in(dir: &Path, e: &Entry) -> PathBuf {
    dir.join(format!("{}-encoder.mlmodelc", e.name))
}

/// Where e's model file without its encoder lives (Entry::slim), which
/// transcribes only with an NPU's encoder.
pub fn slim_in(dir: &Path, e: &Entry) -> PathBuf {
    dir.join(e.slim().map_or("", |p| p.file))
}

/// Whether e's Core ML edition can run from dir: its encoder and a model
/// file it loads (editions::here_of).
pub fn have_neural(dir: &Path, e: &Entry) -> bool {
    e.coreml()
        .is_some_and(|ed| editions::here_of(dir, e, ed).is_some())
}

/// Whether e's Core ML encoder is in dir: put in place whole, after it was
/// unpacked, so its model file is enough to tell.
pub fn have_encoder(dir: &Path, e: &Entry) -> bool {
    encoder_in(dir, e).join("model.mil").is_file()
}

/// Where its download gathers until it checks.
pub fn part_in(dir: &Path, e: &Entry) -> PathBuf {
    dir.join(format!("{}.pkf.part", e.name))
}

/// Whether e is downloaded into dir. A download is renamed into place only
/// after its SHA-256 checks, so the size is enough to tell.
pub fn have(dir: &Path, e: &Entry) -> bool {
    Wanted::model(dir, e).here()
}

/// The bytes of e a download that stopped has kept.
pub fn partial(dir: &Path, e: &Entry) -> u64 {
    fs::metadata(part_in(dir, e))
        .map(|m| m.len().min(e.whole().bytes))
        .unwrap_or(0)
}

/// Delete e's downloaded file, to free its room. The catalog model in use,
/// if it was e, becomes another one that is downloaded, or none; the model
/// now in use, when that put another catalog model in its place (a file of
/// the user's own, set, stays in use instead).
pub fn delete(data: &Path, e: &Entry) -> Result<Option<&'static Entry>, String> {
    let dir = data.join("models");
    // every edition's files, the encoders' folders, what downloads of them
    // kept or left waiting, and e's refusals
    for p in editions::parts(e) {
        let at = editions::installed(&dir, p);
        let file = dir.join(p.file);
        editions::remove_part(&dir, p);
        for f in [&at, &file] {
            if f.exists() {
                return Err(format!("couldn't delete it\n{}", f.display()));
            }
        }
    }
    editions::forget(&dir, e);
    let mut s = load_settings(data);
    if s.model.as_deref() != Some(e.name) {
        return Ok(None);
    }
    let next = CATALOG
        .iter()
        .find(|x| x.name != e.name && have_any(&dir, x));
    s.model = next.map(|x| x.name.to_string());
    // chosen for every recording, it was; the next one was not
    s.alone = false;
    save_settings(data, &s)?;
    Ok(next.filter(|_| s.model_file.is_none()))
}

/// A file's address names its contents: under the first twelve digits of its
/// SHA-256, so no address ever serves two files. A CDN can keep each one
/// forever, and a model converted again gets a new address instead of a
/// cached copy of the old one that fails the check.
pub fn download_url(e: &Entry) -> String {
    part_url(e.whole())
}

/// The same for a Core ML edition's file, or a graph for an NPU.
pub fn part_url(p: &Part) -> String {
    format!("{}{}/{}", base(), &p.sha256[..12], p.file)
}

/// A file to download from models.piquito.net into a folder: one of an
/// edition's (editions::Edition), a .pkf, a Core ML encoder's archive or a
/// graph. It gathers in part, and is renamed to dst once its size and
/// SHA-256 are the published ones: in place, or beside the file it replaces
/// until that is let go (editions::landing).
#[derive(Clone)]
pub struct Wanted {
    /// what a download of it is called: its model's name
    pub name: String,
    pub url: String,
    pub bytes: u64,
    pub sha256: &'static str,
    pub part: PathBuf,
    pub dst: PathBuf,
}

impl Wanted {
    /// e's .pkf, the whole model, which runs on any CPU.
    pub fn model(dir: &Path, e: &Entry) -> Wanted {
        Wanted {
            name: e.name.into(),
            url: download_url(e),
            bytes: e.whole().bytes,
            sha256: e.whole().sha256,
            part: part_in(dir, e),
            dst: file_in(dir, e),
        }
    }

    /// The file of e's the catalog names file, of any of its editions;
    /// None for a name the catalog does not give e, so that a download asks
    /// for no other file (the Android app's, which names the files of the
    /// edition it wants).
    pub fn named(dir: &Path, e: &Entry, file: &str) -> Option<Wanted> {
        editions::parts(e)
            .into_iter()
            .find(|p| p.file == file)
            .map(|p| Wanted::part(dir, e, p))
    }

    /// A file of one of e's editions, into dir under its own name, or beside
    /// the one it replaces (editions::landing).
    pub fn part(dir: &Path, e: &Entry, p: &Part) -> Wanted {
        Wanted {
            name: e.name.into(),
            url: part_url(p),
            bytes: p.bytes,
            sha256: p.sha256,
            part: dir.join(format!("{}.part", p.file)),
            dst: editions::landing(dir, p),
        }
    }

    /// The diarizer's .pkf, into dir under its own name.
    pub fn diarizer(dir: &Path, d: &Diarizer) -> Wanted {
        Wanted {
            name: d.name.into(),
            url: part_url(&d.model),
            bytes: d.model.bytes,
            sha256: d.model.sha256,
            part: dir.join(format!("{}.part", d.model.file)),
            dst: dir.join(d.model.file),
        }
    }

    /// The bytes of it a download that stopped has kept.
    pub fn partial(&self) -> u64 {
        fs::metadata(&self.part)
            .map(|m| m.len().min(self.bytes))
            .unwrap_or(0)
    }

    /// Whether it is here, checked: renamed into place only after its
    /// SHA-256 checked, so the size is enough to tell.
    pub fn here(&self) -> bool {
        fs::metadata(&self.dst)
            .map(|m| m.len() == self.bytes)
            .unwrap_or(false)
    }
}

fn base() -> String {
    let base = std::env::var("PIQUITO_MODEL_BASE").unwrap_or_else(|_| DEFAULT_BASE.to_string());
    if base.ends_with('/') {
        base
    } else {
        base + "/"
    }
}

/// The program user_agent names: the window's "piquito" (Android's too)
/// unless another of the app's programs says it is the one (piquito-cli).
static CLIENT: OnceLock<&'static str> = OnceLock::new();

/// This program's name in its downloads from now on.
pub fn set_client(name: &'static str) {
    let _ = CLIENT.set(name);
}

/// What a download says it is (User-Agent), "piquito/1.0.0 (Windows; arm64)":
/// the program, its version and the system, for the CDN's logs to count the
/// app's downloads by, where ureq's own ("ureq/2.12.1") said only that some
/// client asked. Nothing in it tells one computer or person from another.
pub fn user_agent() -> String {
    let os = match std::env::consts::OS {
        "macos" => "macOS",
        "windows" => "Windows",
        "linux" => "Linux",
        "android" => "Android",
        other => other,
    };
    let arch = match std::env::consts::ARCH {
        "aarch64" => "arm64",
        other => other,
    };
    let client = CLIENT.get().copied().unwrap_or("piquito");
    format!("{client}/{} ({os}; {arch})", env!("CARGO_PKG_VERSION"))
}

/// The server's name in an address, for saying which one cannot be reached.
pub fn host(url: &str) -> &str {
    let rest = url.split_once("://").map(|(_, r)| r).unwrap_or(url);
    rest.split('/').next().unwrap_or(rest)
}

/// The proxy the environment names for url, read as curl reads it:
/// HTTPS_PROXY (HTTP_PROXY for an http address), else ALL_PROXY, in either
/// case, and none for a host NO_PROXY lists. ureq reads the environment
/// only when asked, ALL_PROXY first and NO_PROXY never; unasked, a sandbox
/// whose only way out is its proxy saw every try at models.piquito.net fail
/// in TLS at an address that was not the server, while curl got the file
/// through the proxy (2026-10-24). A SOCKS ALL_PROXY needs ureq's
/// socks-proxy feature (Cargo.toml).
fn proxy_for(url: &str) -> Option<ureq::Proxy> {
    let var = |name: &str| {
        [name.to_string(), name.to_lowercase()]
            .iter()
            .find_map(|n| std::env::var(n).ok().filter(|v| !v.trim().is_empty()))
    };
    let first = if url.starts_with("http://") {
        "HTTP_PROXY"
    } else {
        "HTTPS_PROXY"
    };
    let p = var(first).or_else(|| var("ALL_PROXY"))?;
    let name = host(url)
        .rsplit_once(':')
        .map_or(host(url), |(h, _)| h)
        .to_lowercase();
    let skip = var("NO_PROXY").is_some_and(|list| {
        list.split(',')
            .map(|s| s.trim().trim_start_matches('.').to_lowercase())
            .any(|s| s == "*" || (!s.is_empty() && (name == s || name.ends_with(&format!(".{s}")))))
    });
    if skip {
        return None;
    }
    ureq::Proxy::new(p.trim()).ok()
}

/// What a model file the engine could not load means to its user, as the
/// catalog's key (strings.rs), from the engine's reason (core/model.c's
/// pk_model_load, os.c's pk_map_file): a newer engine's model, or one for
/// another architecture, wants a newer app; a file that is not one at all
/// is said so; one that is, but cut short or damaged, is told apart from
/// it, as a download that stopped is. The window words it, and the
/// Android app (android.rs, trouble).
pub fn trouble(why: &str) -> &'static str {
    let has = |words: &[&str]| words.iter().any(|w| why.contains(w));
    if has(&["out of memory", "not enough memory"]) {
        "problem.memory"
    } else if has(&["the NPU can't run"]) {
        "model_file.npu"
    } else if has(&["Neural Engine can't run"]) {
        "model_file.neural_engine"
    } else if has(&["model file version", "the architecture is not"]) {
        "model_file.newer"
    } else if has(&[
        "not a Piquito model file",
        "shorter than a header",
        "empty file",
        "no model bytes",
        "larger than any model file",
    ]) {
        "model_file.not_model"
    } else if has(&[
        "cannot map",
        "mmap:",
        "cannot tell its size",
        "No such file",
        "not found",
        "Permission denied",
        "denied",
    ]) {
        "model_file.cant_open"
    } else {
        "model_file.damaged"
    }
}

/// What a download is told while it runs, from another thread.
#[derive(Default)]
pub struct Ctl {
    pub pause: AtomicBool,
    pub cancel: AtomicBool,
}

/// Why a download stopped short of a checked file.
pub enum Stop {
    Paused,
    Cancelled,
    /// The network or the server, for now: worth trying again by itself.
    /// What happened, and the request it happened to as its particulars.
    Net(Problem),
    /// What trying again will not mend by itself.
    Hard(Problem),
}

/// Download e into dir, from where a download that stopped left off,
/// reporting (bytes so far, whether they are all there and being checked)
/// as it goes; the finished file's path, once its size and SHA-256 are the
/// published ones. The SHA-256 is taken of the bytes as they come, so that
/// the last byte's arrival leaves a comparison, not a second reading of
/// the file: being checked is said only of a part that came whole before
/// (a download stopped in its check), which is read again.
pub fn download(
    e: &Entry,
    dir: &Path,
    ctl: &Ctl,
    progress: impl FnMut(u64, bool),
) -> Result<PathBuf, Stop> {
    download_file(&Wanted::model(dir, e), ctl, progress)
}

/// download() for any file models.piquito.net serves.
pub fn download_file(
    w: &Wanted,
    ctl: &Ctl,
    mut progress: impl FnMut(u64, bool),
) -> Result<PathBuf, Stop> {
    let part = w.part.clone();
    let dir = part.parent().unwrap_or(Path::new("."));
    let write_err = |err: io::Error| written(&part, err);
    fs::create_dir_all(dir).map_err(write_err)?;
    let mut file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(&part)
        .map_err(write_err)?;
    let mut got = file.metadata().map_err(write_err)?.len();
    if got > w.bytes {
        got = 0;
    }
    let digest = if got < w.bytes {
        let mut hash = Sha256::new();
        match fetch(w, &part, &mut file, got, ctl, &mut progress, &mut hash) {
            Ok(_) => hex(hash),
            Err(stop) => {
                // nothing kept, nothing to leave behind
                if file.metadata().map(|m| m.len() == 0).unwrap_or(false) {
                    drop(file);
                    let _ = fs::remove_file(&part);
                }
                return Err(stop);
            }
        }
    } else {
        progress(got, true);
        sha256(&mut file, ctl)?
    };
    file.sync_all().map_err(write_err)?;
    drop(file);
    if digest != w.sha256 {
        let _ = fs::remove_file(&part);
        return Err(Stop::Hard(
            Problem::new("download.damaged")
                .detail(format!("SHA-256 {digest}\nexpected {}", w.sha256)),
        ));
    }
    let dst = w.dst.clone();
    fs::rename(&part, &dst).map_err(|err| written(&dst, err))?;
    mark(&dst, w.sha256);
    Ok(dst)
}

/// A download of w that came another way, at got: the iOS app's, whose
/// transfers are URLSession's so that they go on while the app is away.
/// Checked against its SHA-256 and put where it lands with its record, as
/// fetch puts one; deleted where it doesn't check, or can't be put there.
pub fn land(w: &Wanted, got: &Path) -> Result<PathBuf, Problem> {
    let landed = (|| {
        let mut file = File::open(got)
            .map_err(|err| Stop::Hard(Problem::new("download.cant_check").detail(err)))?;
        let digest = sha256(&mut file, &Ctl::default())?;
        drop(file);
        if digest != w.sha256 {
            return Err(Stop::Hard(
                Problem::new("download.damaged")
                    .detail(format!("SHA-256 {digest}\nexpected {}", w.sha256)),
            ));
        }
        fs::rename(got, &w.dst).map_err(|err| written(&w.dst, err))?;
        mark(&w.dst, w.sha256);
        Ok(w.dst.clone())
    })();
    landed.map_err(|stop| {
        let _ = fs::remove_file(got);
        match stop {
            Stop::Hard(p) | Stop::Net(p) => p,
            // no Ctl here asks for either
            Stop::Paused | Stop::Cancelled => Problem::new("download.cant_check"),
        }
    })
}

/// Where the SHA-256 that a file of the catalog's checked against is kept,
/// beside it (its name with .sha256 after it), and beside a Core ML
/// encoder's folder the archive's it was unpacked from: so that a later
/// app can tell the file it has from a newer one its catalog names, even of
/// the same size, without reading 714 MB again. It says something only
/// beside its file.
pub fn marker_of(path: &Path) -> PathBuf {
    let mut m = path.as_os_str().to_owned();
    m.push(".sha256");
    PathBuf::from(m)
}

/// Record the SHA-256 path checked against (marker_of): kept if it can be,
/// a file without one being only a file whose version a later app must
/// read for itself.
fn mark(path: &Path, sha256: &str) {
    let _ = fs::write(marker_of(path), format!("{sha256}\n"));
}

/// Delete path's record too, where there is one (marker_of).
fn unmark(path: &Path) {
    let _ = fs::remove_file(marker_of(path));
}

/// The rest of w into file, which holds its first `got` bytes; how many it
/// holds once the server has sent them all, and hash the SHA-256 of them
/// all: of the bytes kept, read once where the server goes on from them,
/// then of each as it comes.
fn fetch(
    w: &Wanted,
    part: &Path,
    file: &mut File,
    mut got: u64,
    ctl: &Ctl,
    progress: &mut impl FnMut(u64, bool),
    hash: &mut Sha256,
) -> Result<u64, Stop> {
    let url = w.url.clone();
    let host = host(&url).to_string();
    // a connection that goes quiet is a connection lost: without a read
    // timeout, a network that goes away mid-download leaves it waiting
    let mut agent = ureq::AgentBuilder::new()
        .user_agent(&user_agent())
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(30));
    if let Some(p) = proxy_for(&url) {
        agent = agent.proxy(p);
    }
    let agent = agent.build();
    let asked = got;
    let request = |what: &str| {
        let range = if asked > 0 {
            format!("\nRange: bytes={asked}-")
        } else {
            String::new()
        };
        format!("{what}\nGET {url}{range}")
    };
    let mut req = agent.get(&url);
    if got > 0 {
        req = req.set("Range", &format!("bytes={got}-"));
    }
    let resp = match req.call() {
        Ok(r) => r,
        // what the part holds is not the start of this file: start again
        Err(ureq::Error::Status(416, _)) if got > 0 => {
            file.set_len(0).map_err(|err| written(part, err))?;
            return fetch(w, part, file, 0, ctl, progress, hash);
        }
        Err(ureq::Error::Status(code, r)) => {
            let what = format!("{code} {}", r.status_text());
            return Err(if code >= 500 || code == 429 {
                Stop::Net(
                    Problem::new("download.not_answering")
                        .with("host", host.clone())
                        .detail(request(&what)),
                )
            } else {
                Stop::Hard(Problem::new("download.not_found").detail(request(&what)))
            });
        }
        Err(ureq::Error::Transport(t)) => {
            // what ureq says, less the address it puts first: long, and the
            // same every time
            let mut what = t.kind().to_string();
            if let Some(m) = t.message() {
                what += &format!(": {m}");
            }
            if let Some(s) = std::error::Error::source(&t) {
                what += &format!(": {s}");
            }
            return Err(Stop::Net(
                Problem::new("download.cant_reach")
                    .with("host", host.clone())
                    .detail(request(&what)),
            ));
        }
    };
    // a server that ignores the range sends the whole file: take it whole
    let resumed = resp.status() == 206
        && resp
            .header("Content-Range")
            .map(|r| r.starts_with(&format!("bytes {got}-")))
            .unwrap_or(false);
    if !resumed {
        got = 0;
    }
    file.set_len(got).map_err(|err| written(part, err))?;
    // the bytes kept, into the hash before those to come (a second or two
    // for a gigabyte, while the download is said to go on: hashing a whole
    // file after its last byte came stopped the progress between files)
    *hash = Sha256::new();
    if got > 0 {
        file.seek(SeekFrom::Start(0))
            .map_err(|err| written(part, err))?;
        let kept = io::copy(&mut (&mut *file).take(got), &mut HashWriter(hash))
            .map_err(|err| Stop::Hard(Problem::new("download.cant_check").detail(err)))?;
        if kept != got {
            return Err(Stop::Hard(
                Problem::new("download.cant_check").detail(format!("{kept} of {got} bytes")),
            ));
        }
    }
    file.seek(SeekFrom::Start(got))
        .map_err(|err| written(part, err))?;
    let mut body = resp.into_reader();
    let mut buf = vec![0u8; 256 << 10];
    loop {
        if ctl.cancel.load(Ordering::Relaxed) {
            return Err(Stop::Cancelled);
        }
        if ctl.pause.load(Ordering::Relaxed) {
            return Err(Stop::Paused);
        }
        let k = match body.read(&mut buf) {
            Ok(k) => k,
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) => {
                return Err(Stop::Net(
                    Problem::new("download.connection_lost").detail(request(&err.to_string())),
                ))
            }
        };
        if k == 0 {
            break;
        }
        if got + k as u64 > w.bytes {
            // a server that sends more than the file would fill the disk
            file.set_len(0).map_err(|err| written(part, err))?;
            return Err(Stop::Hard(
                Problem::new("download.too_much")
                    .with("host", host.clone())
                    .detail(request(&format!("more than {} bytes", w.bytes))),
            ));
        }
        file.write_all(&buf[..k])
            .map_err(|err| written(part, err))?;
        hash.update(&buf[..k]);
        got += k as u64;
        progress(got, false);
    }
    if got < w.bytes {
        return Err(Stop::Net(Problem::new("download.connection_lost").detail(
            request(&format!("it ended at {got} of {} bytes", w.bytes)),
        )));
    }
    Ok(got)
}

/// A hash as io::copy's writer: the bytes a part kept, hashed in fetch.
struct HashWriter<'a>(&'a mut Sha256);

impl Write for HashWriter<'_> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.0.update(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// A SHA-256 in the catalog's form, 64 lowercase hex digits.
fn hex(hash: Sha256) -> String {
    hash.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn sha256(file: &mut File, ctl: &Ctl) -> Result<String, Stop> {
    let read_err = |err: io::Error| Stop::Hard(Problem::new("download.cant_check").detail(err));
    file.seek(SeekFrom::Start(0)).map_err(read_err)?;
    let mut hash = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        if ctl.cancel.load(Ordering::Relaxed) {
            return Err(Stop::Cancelled);
        }
        let k = file.read(&mut buf).map_err(read_err)?;
        if k == 0 {
            break;
        }
        hash.update(&buf[..k]);
    }
    Ok(hex(hash))
}

/// A file that could not be written, for the window.
fn written(path: &Path, err: io::Error) -> Stop {
    let detail = format!("{err}\n{}", path.display());
    if err.kind() == io::ErrorKind::StorageFull {
        Stop::Hard(Problem::new("download.disk_full").detail(detail))
    } else {
        Stop::Hard(Problem::new("download.cant_save").detail(detail))
    }
}

#[cfg(test)]
mod tests {
    /// The window's models are those models.json has for it, in its order,
    /// each with its languages
    #[test]
    fn catalog_is_models_json() {
        // and every model it offers no longer is a retired one, which
        // names its successor
        let names: Vec<&str> = CATALOG.iter().map(|e| e.name).collect();
        let offered: Vec<&str> = MODELS
            .iter()
            .copied()
            .filter(|m| retired(m).is_none())
            .collect();
        assert_eq!(names, offered);
        for r in RETIRED {
            assert!(
                MODELS.contains(&r.entry.name),
                "{}: not in models.json",
                r.entry.name
            );
            assert!(
                entry(r.by).is_some(),
                "{}: its successor isn't offered",
                r.entry.name
            );
        }
        // the window chooses a model by its languages
        for e in CATALOG {
            assert!(
                !e.languages.is_empty(),
                "{}: no languages in models.json",
                e.name
            );
        }
    }

    use super::*;

    /// A new model is announced where an earlier version ran here and this
    /// build is the one it came in or later: GigaAM, since 1.1.0, to Russian
    /// and Romanian. Not on a first run (nothing before), nor once 1.1.0 has
    /// run, nor in a build before it; settings from before versions were
    /// recorded count as 0.0.0; a pre-release counts as its release
    #[test]
    fn a_new_model_is_announced_once_an_earlier_version_ran() {
        let giga = entry("gigaam-multilingual-v2").unwrap();
        assert_eq!(giga.announce_since, "1.1.0");
        assert_eq!(announced(giga, Some("1.0.1"), "1.1.0"), ["ru", "ro"]);
        assert_eq!(announced(giga, Some("0.0.0"), "1.1.0"), ["ru", "ro"]);
        assert_eq!(announced(giga, Some("1.0.1"), "1.1.0-rc.2"), ["ru", "ro"]);
        assert_eq!(announced(giga, Some("1.0.1"), "1.2.0"), ["ru", "ro"]);
        assert!(announced(giga, None, "1.1.0").is_empty());
        assert!(announced(giga, Some("1.1.0"), "1.1.0").is_empty());
        assert!(announced(giga, Some("1.1.0-rc.1"), "1.1.0").is_empty());
        assert!(announced(giga, Some("1.0.1"), "1.0.1").is_empty());
        assert!(announced(giga, Some("not a version"), "1.1.0").is_empty());
        let ultra = entry("parakeet-ultra").unwrap();
        assert!(announced(ultra, Some("1.0.1"), "1.1.0").is_empty());
        assert_eq!(version("1.1.0-rc.2"), Some((1, 1, 0)));
        assert_eq!(version("1.1"), None);
        assert_eq!(version("1.1.0.4"), None);
    }

    /// The version before: none on a first run, 0.0.0 for settings that
    /// recorded none, else the one recorded; and this one recorded each time
    #[test]
    fn the_version_before_is_read_then_replaced() {
        let d = scratch("ran");
        assert_eq!(ran_before(&d, "1.1.0"), None);
        assert_eq!(load_settings(&d).ran.as_deref(), Some("1.1.0"));
        assert_eq!(ran_before(&d, "1.1.0").as_deref(), Some("1.1.0"));
        let mut s = load_settings(&d);
        s.ran = None;
        s.model = Some("parakeet-ultra".into());
        save_settings(&d, &s).unwrap();
        assert_eq!(ran_before(&d, "1.1.0").as_deref(), Some("0.0.0"));
        let s = load_settings(&d);
        assert_eq!(
            (s.ran.as_deref(), s.model.as_deref()),
            (Some("1.1.0"), Some("parakeet-ultra"))
        );
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_kept_offer_outlasts_the_launch_that_made_it() {
        let d = scratch("pending");
        let mut s = load_settings(&d);
        s.model = Some("parakeet-ultra".into());
        save_settings(&d, &s).unwrap();
        // the launch after the upgrade: announced, and the window keeps it
        assert_eq!(ran_before(&d, "1.1.0").as_deref(), Some("0.0.0"));
        let mut s = load_settings(&d);
        assert_eq!(s.prefs.pending_offer, None);
        s.prefs.pending_offer = Some("accurate:gigaam-multilingual-v2:ru".into());
        save_settings(&d, &s).unwrap();
        // the next: no longer announced, the offer still kept
        assert_eq!(ran_before(&d, "1.1.0").as_deref(), Some("1.1.0"));
        assert_eq!(
            load_settings(&d).prefs.pending_offer.as_deref(),
            Some("accurate:gigaam-multilingual-v2:ru")
        );
        let _ = fs::remove_dir_all(&d);
    }

    /// A data folder of its own under the system's temporary one
    fn scratch(name: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("piquito-model-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// A file whose SHA-256 checked has it beside it, and deleting its model
    /// deletes that too (marker_of)
    #[test]
    fn a_checked_file_keeps_its_sha256_until_deleted() {
        let data = scratch("marker");
        let dir = data.join("models");
        fs::create_dir_all(&dir).unwrap();
        let body = b"not a model, but the bytes it was published as";
        let sha = format!("{:x}", Sha256::digest(body));
        let w = Wanted {
            name: entry("parakeet-tdt-0.6b-v2").unwrap().name.into(),
            url: String::new(),
            bytes: body.len() as u64,
            sha256: Box::leak(sha.clone().into_boxed_str()),
            part: dir.join("x.pkf.part"),
            dst: file_in(&dir, entry("parakeet-tdt-0.6b-v2").unwrap()),
        };
        fs::write(&w.part, body).unwrap();
        // the whole of it is here: no request is made
        assert_eq!(
            download_file(&w, &Ctl::default(), |_, _| {}).ok(),
            Some(w.dst.clone())
        );
        assert_eq!(
            fs::read_to_string(marker_of(&w.dst)).unwrap(),
            format!("{sha}\n")
        );
        delete(&data, entry("parakeet-tdt-0.6b-v2").unwrap()).unwrap();
        assert!(!w.dst.exists() && !marker_of(&w.dst).exists());
        let _ = fs::remove_dir_all(&data);
    }

    /// Automatic: nano's Japanese recordings are Haas's where both are here,
    /// from settings written before alone too; none are where nano is for
    /// every recording, or a file of the person's own is in use; and Haas
    /// alone hands on none. Deleting the one chosen alone leaves the next as
    /// Automatic has it.
    #[test]
    fn a_model_chosen_alone_hands_no_recording_on() {
        let data = scratch("alone");
        let dir = data.join("models");
        fs::create_dir_all(&dir).unwrap();
        let (nano, haas) = (
            entry("cohere-transcribe-2.0-nano").unwrap(),
            entry("haas-ja-v1.5").unwrap(),
        );
        for e in [nano, haas] {
            fs::write(file_in(&dir, e), b"its bytes").unwrap();
        }
        let set = |json: &str| {
            fs::write(settings_path(&data), json).unwrap();
            load_settings(&data)
        };
        let to = |s: &Settings, e: &Entry| -> Vec<&str> {
            others(&data, s, &file_in(&dir, e))
                .iter()
                .map(|(l, _)| *l)
                .collect()
        };
        let s = set(r#"{"model": "cohere-transcribe-2.0-nano"}"#);
        assert!(!s.alone);
        assert_eq!(to(&s, nano), ["ja"]);
        let mut s = set(r#"{"model": "cohere-transcribe-2.0-nano", "alone": true}"#);
        assert_eq!(to(&s, nano), [""; 0]);
        s.alone = false;
        s.model_file = Some(dir.join("own.pkf"));
        assert_eq!(to(&s, nano), [""; 0]);
        let s = set(r#"{"model": "haas-ja-v1.5", "alone": true}"#);
        assert_eq!(to(&s, haas), [""; 0]);
        assert_eq!(
            delete(&data, haas).unwrap().map(|e| e.name),
            Some(nano.name)
        );
        let s = load_settings(&data);
        assert_eq!((s.model.as_deref(), s.alone), (Some(nano.name), false));
        let _ = fs::remove_dir_all(&data);
    }

    #[test]
    fn a_catalog_models_own_file_is_that_model() {
        let data = scratch("catalog");
        let e = &entry("parakeet-ultra").unwrap();
        choose_file(&data, &file_in(&data.join("models"), e)).unwrap();
        let s = load_settings(&data);
        assert_eq!((s.model.as_deref(), s.model_file), (Some(e.name), None));
        let _ = fs::remove_dir_all(&data);
    }

    #[test]
    fn a_catalog_models_file_by_another_path_is_that_model() {
        let data = scratch("another-path");
        let e = &entry("parakeet-tdt-0.6b-v2").unwrap();
        let models = data.join("models");
        fs::create_dir_all(&models).unwrap();
        fs::write(file_in(&models, e), b"its bytes").unwrap();
        choose_file(
            &data,
            &models
                .join("..")
                .join("models")
                .join(format!("{}.pkf", e.name)),
        )
        .unwrap();
        let s = load_settings(&data);
        assert_eq!((s.model.as_deref(), s.model_file), (Some(e.name), None));
        let _ = fs::remove_dir_all(&data);
    }

    #[test]
    fn any_other_file_is_the_users_own() {
        let data = scratch("own");
        let own = data.join("elsewhere").join("tuned.pkf");
        choose_file(&data, &own).unwrap();
        assert_eq!(load_settings(&data).model_file, Some(own));
        let _ = fs::remove_dir_all(&data);
    }

    /// e downloaded into data's models, as have() tells it: a file of its
    /// size, sparse, so that none of it is written
    fn downloaded(data: &Path, e: &Entry) {
        let dir = data.join("models");
        fs::create_dir_all(&dir).unwrap();
        File::create(file_in(&dir, e))
            .unwrap()
            .set_len(e.whole().bytes)
            .unwrap();
        assert!(have(&dir, e));
    }

    /// v3 in use: it transcribes until Ultra is here, Ultra is the one to
    /// download, and once it is here it takes v3's place, v3's file goes,
    /// and the line that says so is due once. A v3 only on disk, which the
    /// window doesn't use, is left alone.
    /// The speaker models are one thing to have, to download and to
    /// delete: with the diarizer here and the embedder not, as after an
    /// update of the app that added it, Speakers has no models, and what
    /// is wanted is the embedder alone, under the set's name.
    #[test]
    fn the_speaker_models_are_a_set() {
        let Some(d) = DIARIZER else { return };
        let data = scratch("speaker-set");
        let dir = data.join("models");
        fs::create_dir_all(&dir).unwrap();
        let put = |p: &Part| {
            fs::File::create(dir.join(p.file))
                .unwrap()
                .set_len(p.bytes)
                .unwrap()
        };
        assert!(!speakers_here(&data));
        assert_eq!(speakers_wanted(&dir).len(), speaker_set().len());
        put(&d.model);
        if let Some(e) = EMBEDDER {
            assert!(!speakers_here(&data), "the diarizer alone is not the set");
            let w = speakers_wanted(&dir);
            assert_eq!(w.len(), 1);
            assert_eq!((w[0].name.as_str(), w[0].bytes), (d.name, e.model.bytes));
            put(&e.model);
        }
        assert!(speakers_here(&data));
        assert!(speakers_wanted(&dir).is_empty());
        delete_speakers(&dir, false).unwrap();
        assert!(!speakers_here(&data));
        assert_eq!(speakers_wanted(&dir).len(), speaker_set().len());
        let _ = fs::remove_dir_all(&data);
    }

    /// The set's download over the network, as the Speakers switch starts
    /// it after an update of the app that added the embedder: the diarizer
    /// here, the embedder fetched from models.piquito.net and checked.
    /// cargo test --lib the_set_downloads -- --ignored
    #[test]
    #[ignore = "downloads the embedder (8.5 MB)"]
    fn the_set_downloads() {
        let (Some(d), Some(e)) = (DIARIZER, EMBEDDER) else {
            return;
        };
        let data = scratch("speaker-set-download");
        let dir = data.join("models");
        fs::create_dir_all(&dir).unwrap();
        fs::File::create(dir.join(d.model.file))
            .unwrap()
            .set_len(d.model.bytes)
            .unwrap();
        let files = speakers_wanted(&dir);
        assert_eq!(files.len(), 1);
        let job = crate::download::Job::files(&files);
        let at = job.run_files(&files, &|_| {}).expect("downloaded");
        assert_eq!(at, dir.join(e.model.file));
        let s = job.state();
        assert_eq!(
            (s.name.as_str(), s.step, s.total),
            (d.name, "done", e.model.bytes)
        );
        assert!(speakers_here(&data));
        let _ = fs::remove_dir_all(&data);
    }

    #[test]
    fn a_retired_model_gives_way_to_its_successor_once_it_is_here() {
        let data = scratch("retire");
        let dir = data.join("models");
        let (v3, ultra) = (&RETIRED[0].entry, entry(RETIRED[0].by).unwrap());
        downloaded(&data, v3);
        let mut s = load_settings(&data);
        s.model = Some(v3.name.into());
        save_settings(&data, &s).unwrap();
        assert_eq!(usable(&data, &s), Some(file_in(&dir, v3)));
        assert_eq!(successor_wanted(&data).map(|e| e.name), Some(ultra.name));
        assert!(retire(&data, |_| false).is_none());
        downloaded(&data, ultra);
        assert!(successor_wanted(&data).is_none());
        assert_eq!(
            retire(&data, |_| false).map(|r| r.entry.name),
            Some(v3.name)
        );
        let s = load_settings(&data);
        assert_eq!(
            (s.model.as_deref(), s.replaced.as_deref()),
            (Some(ultra.name), Some(v3.name))
        );
        assert!(!have(&dir, v3));
        assert_eq!(usable(&data, &s), Some(file_in(&dir, ultra)));
        assert!(retire(&data, |_| false).is_none());
        // v3 downloaded by piquito-cli beside v2 in use
        downloaded(&data, v3);
        choose_file(
            &data,
            &file_in(&dir, entry("parakeet-tdt-0.6b-v2").unwrap()),
        )
        .ok();
        let mut s = load_settings(&data);
        s.model = Some(entry("parakeet-tdt-0.6b-v2").unwrap().name.into());
        save_settings(&data, &s).unwrap();
        assert!(successor_wanted(&data).is_none());
        assert!(retire(&data, |_| false).is_none());
        assert!(have(&dir, v3));
        let _ = fs::remove_dir_all(&data);
    }

    /// A file of the person's own that is v3's copy is named and offered as
    /// v3 is, and gives way to Ultra once it is here: the file let go, kept
    #[test]
    fn an_own_copy_of_a_retired_model_gives_way_to_its_successor() {
        let data = scratch("retire-own");
        let (v3, ultra) = (&RETIRED[0].entry, entry(RETIRED[0].by).unwrap());
        assert_eq!(
            known_copy(v3.whole().bytes, v3.whole().sha256).map(|e| e.name),
            Some(v3.name)
        );
        assert!(known_copy(v3.whole().bytes, ultra.whole().sha256).is_none());
        let own = data.join("v3-copy.pkf");
        fs::write(&own, b"stands in for v3's bytes").unwrap();
        let mut s = load_settings(&data);
        s.model = Some(entry("parakeet-tdt-0.6b-v2").unwrap().name.into());
        (s.model_file, s.model_file_is) = (Some(own.clone()), Some(v3.name.into()));
        save_settings(&data, &s).unwrap();
        assert_eq!(successor_wanted(&data).map(|e| e.name), Some(ultra.name));
        assert!(retire(&data, |_| false).is_none());
        downloaded(&data, ultra);
        assert_eq!(
            retire(&data, |_| false).map(|r| r.entry.name),
            Some(v3.name)
        );
        let s = load_settings(&data);
        assert_eq!(
            (s.model.as_deref(), s.model_file, s.replaced.as_deref()),
            (Some(ultra.name), None, Some(v3.name))
        );
        assert!(own.is_file());
        let _ = fs::remove_dir_all(&data);
    }

    #[test]
    fn deleting_the_model_in_use_puts_another_downloaded_one_in_its_place() {
        let data = scratch("delete");
        let (v2, multi) = (
            &entry("parakeet-tdt-0.6b-v2").unwrap(),
            &entry("parakeet-ultra").unwrap(),
        );
        downloaded(&data, v2);
        downloaded(&data, multi);
        choose_file(&data, &file_in(&data.join("models"), v2)).unwrap();
        assert_eq!(delete(&data, v2).unwrap().map(|e| e.name), Some(multi.name));
        assert!(!have(&data.join("models"), v2));
        assert_eq!(load_settings(&data).model.as_deref(), Some(multi.name));
        // the last one: none in use, and the window back to choosing one
        assert!(delete(&data, multi).unwrap().is_none());
        let s = load_settings(&data);
        assert_eq!((usable(&data, &s), s.model), (None, None));
        let _ = fs::remove_dir_all(&data);
    }

    #[test]
    fn deleting_a_model_not_in_use_leaves_the_one_in_use() {
        let data = scratch("delete-other");
        let (v2, multi) = (
            &entry("parakeet-tdt-0.6b-v2").unwrap(),
            &entry("parakeet-ultra").unwrap(),
        );
        downloaded(&data, v2);
        downloaded(&data, multi);
        choose_file(&data, &file_in(&data.join("models"), v2)).unwrap();
        assert!(delete(&data, multi).unwrap().is_none());
        assert_eq!(load_settings(&data).model.as_deref(), Some(v2.name));
        // a file of the user's own in use: the catalog model under it gives
        // way, and the window has no change to tell
        let own = data.join("tuned.pkf");
        fs::write(&own, b"its bytes").unwrap();
        choose_file(&data, &own).unwrap();
        assert!(delete(&data, v2).unwrap().is_none());
        let s = load_settings(&data);
        assert_eq!((s.model, s.model_file), (None, Some(own)));
        let _ = fs::remove_dir_all(&data);
    }

    /// The data folder by its name before 1.0 moves to DATA_FOLDER, with
    /// what is in it, unless there is one by that name already; where the
    /// rename fails, the old one is used where it is.
    #[test]
    fn the_data_folder_moves_to_its_new_name_once() {
        let parent = scratch("moved-in");
        let (new, old) = (parent.join(DATA_FOLDER), parent.join(DATA_FOLDER_BEFORE));
        // neither there: the new name, for the first write to make
        assert_eq!(moved_in(&parent), new);
        assert!(!new.exists());
        // the old one alone: renamed, its settings in it
        fs::create_dir_all(old.join("models")).unwrap();
        fs::write(old.join("settings.json"), b"{}").unwrap();
        assert_eq!(moved_in(&parent), new);
        assert!(new.join("settings.json").is_file() && new.join("models").is_dir());
        assert!(!old.exists());
        // both: the new one, and the old one left alone
        fs::create_dir_all(&old).unwrap();
        assert_eq!(moved_in(&parent), new);
        assert!(old.is_dir());
        // a rename that fails, in a parent that cannot be written: the old one
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::remove_dir_all(&new).unwrap();
            fs::set_permissions(&parent, fs::Permissions::from_mode(0o555)).unwrap();
            let got = moved_in(&parent);
            fs::set_permissions(&parent, fs::Permissions::from_mode(0o755)).unwrap();
            assert_eq!(got, old);
            assert!(old.is_dir() && !new.exists());
        }
        let _ = fs::remove_dir_all(&parent);
    }

    /// A server of body on 127.0.0.1 for requests requests, each answered
    /// whole (200) or, asked for a range from n, its rest (206); its URL.
    fn serve(body: Vec<u8>, requests: usize) -> String {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/x.pkf", l.local_addr().unwrap());
        std::thread::spawn(move || {
            for s in l.incoming().take(requests) {
                let mut s = s.unwrap();
                let (mut req, mut b) = (Vec::new(), [0u8; 1024]);
                while !req.windows(4).any(|w| w == b"\r\n\r\n") {
                    let k = s.read(&mut b).unwrap();
                    if k == 0 {
                        break;
                    }
                    req.extend_from_slice(&b[..k]);
                }
                let from = String::from_utf8_lossy(&req)
                    .to_lowercase()
                    .lines()
                    .find_map(|l| l.strip_prefix("range: bytes=").map(String::from))
                    .and_then(|r| r.trim_end_matches('-').parse::<usize>().ok());
                let n = body.len();
                let head = match from {
                    Some(f) => format!(
                        "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {f}-{}/{n}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        n - 1,
                        n - f
                    ),
                    None => format!("HTTP/1.1 200 OK\r\nContent-Length: {n}\r\nConnection: close\r\n\r\n"),
                };
                let _ = s.write_all(head.as_bytes());
                let _ = s.write_all(&body[from.unwrap_or(0)..]);
            }
        });
        url
    }

    /// A download's SHA-256 is of its bytes as they come, never said to be
    /// checking (PKT-67: the check of one file stopped the progress before
    /// the next): fresh, and gone on from a part, whose kept bytes count;
    /// a kept part that is not the file's start, and a server's other
    /// bytes, fail it as damaged and leave nothing; a part that came whole
    /// before is read again, said as checking.
    #[test]
    fn a_download_is_checked_as_its_bytes_come() {
        let data = scratch("as-they-come");
        let dir = data.join("models");
        fs::create_dir_all(&dir).unwrap();
        let body: Vec<u8> = (0..300_000u32).map(|i| (i * 7 % 251) as u8).collect();
        let sha: &'static str = Box::leak(format!("{:x}", Sha256::digest(&body)).into_boxed_str());
        let wanted = |url: String| Wanted {
            name: "x".into(),
            url,
            bytes: body.len() as u64,
            sha256: sha,
            part: dir.join("x.pkf.part"),
            dst: dir.join("x.pkf"),
        };
        let run = |w: &Wanted| {
            let mut checking = false;
            let r = download_file(w, &Ctl::default(), |_, c| checking |= c);
            (r, checking)
        };
        let damaged = |r: Result<PathBuf, Stop>| match r {
            Err(Stop::Hard(p)) => p.key == "download.damaged",
            _ => false,
        };
        let again = |w: &Wanted| {
            let _ = fs::remove_file(&w.dst);
            let _ = fs::remove_file(marker_of(&w.dst));
        };
        // fresh
        let w = wanted(serve(body.clone(), 1));
        let (r, checking) = run(&w);
        assert_eq!(fs::read(r.ok().unwrap()).unwrap(), body);
        assert!(!checking && !w.part.exists());
        // gone on from a third of it
        again(&w);
        fs::write(&w.part, &body[..100_000]).unwrap();
        let w = wanted(serve(body.clone(), 1));
        let (r, checking) = run(&w);
        assert_eq!(fs::read(r.ok().unwrap()).unwrap(), body);
        assert!(!checking);
        // a kept part with one bit not the file's
        again(&w);
        let mut kept = body[..100_000].to_vec();
        kept[5] ^= 1;
        fs::write(&w.part, &kept).unwrap();
        let w = wanted(serve(body.clone(), 1));
        assert!(damaged(run(&w).0));
        assert!(!w.part.exists() && !w.dst.exists());
        // a server that sends one bit other
        let mut other = body.clone();
        other[250_000] ^= 1;
        let w = wanted(serve(other, 1));
        assert!(damaged(run(&w).0));
        assert!(!w.part.exists() && !w.dst.exists());
        // a part that came whole before: no request, read again
        fs::write(&w.part, &body).unwrap();
        let w = wanted(String::new());
        let (r, checking) = run(&w);
        assert_eq!(fs::read(r.ok().unwrap()).unwrap(), body);
        assert!(checking);
        let _ = fs::remove_dir_all(&data);
    }

    #[test]
    fn a_download_says_its_program_version_and_system() {
        // the shape the CDN's logs are read by: "piquito/1.0.0 (Windows; arm64)"
        let ua = user_agent();
        let (program, system) = ua.split_once(' ').unwrap();
        assert_eq!(program, format!("piquito/{}", env!("CARGO_PKG_VERSION")));
        let system = system.strip_prefix('(').and_then(|s| s.strip_suffix(')'));
        let (os, arch) = system.and_then(|s| s.split_once("; ")).unwrap();
        assert!(
            ["macOS", "Windows", "Linux", "Android"].contains(&os),
            "{ua}"
        );
        assert!(["arm64", "x86_64"].contains(&arch), "{ua}");
    }

    #[test]
    fn a_file_that_is_no_model_is_refused() {
        let data = scratch("junk");
        let junk = data.join("not-a-model.pkf");
        fs::write(&junk, b"just some bytes, not a Piquito model").unwrap();
        assert!(crate::engine::Model::load(&junk).is_err());
        let _ = fs::remove_dir_all(&data);
    }

    #[test]
    fn a_download_from_elsewhere_lands_checked_with_its_record() {
        let dir = scratch("land");
        let bytes = b"the bytes the catalog names";
        let sha: String = Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let sha: &'static str = Box::leak(sha.into_boxed_str());
        let w = Wanted {
            name: "test".into(),
            url: String::new(),
            bytes: bytes.len() as u64,
            sha256: sha,
            part: dir.join("m.pkf.part"),
            dst: dir.join("m.pkf"),
        };
        let got = dir.join("m.pkf.download");
        fs::write(&got, bytes).unwrap();
        assert_eq!(land(&w, &got).unwrap(), w.dst);
        assert_eq!(fs::read(&w.dst).unwrap(), bytes);
        assert_eq!(
            fs::read_to_string(marker_of(&w.dst)).unwrap(),
            format!("{sha}\n")
        );
        assert!(!got.exists());
        // one that doesn't check is deleted, and what is in place stays
        fs::write(&got, b"other bytes").unwrap();
        assert_eq!(land(&w, &got).unwrap_err().key, "download.damaged");
        assert!(!got.exists());
        assert_eq!(fs::read(&w.dst).unwrap(), bytes);
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn an_encoder_unpacks_by_apple_archive_over_the_one_before() {
        let dir = scratch("unpack");
        // an encoder's shape: model.mil, and its weights in a folder
        let src = dir.join("src");
        fs::create_dir_all(src.join("weights")).unwrap();
        fs::write(src.join("model.mil"), b"program").unwrap();
        fs::write(src.join("weights/weight.bin"), vec![7u8; 1 << 20]).unwrap();
        // archived as models.piquito.net's are, by aa
        let archive = dir.join("e.mlmodelc.aar");
        let made = std::process::Command::new("/usr/bin/aa")
            .args(["archive", "-d"])
            .arg(&src)
            .arg("-o")
            .arg(&archive)
            .status()
            .unwrap();
        assert!(made.success());
        fs::write(marker_of(&archive), "new\n").unwrap();
        // the encoder it replaces
        let dst = dir.join("e.mlmodelc");
        fs::create_dir_all(&dst).unwrap();
        fs::write(dst.join("model.mil"), b"the one before").unwrap();
        fs::write(marker_of(&dst), "old\n").unwrap();
        unpack_encoder(&archive, &dst).unwrap();
        assert_eq!(fs::read(dst.join("model.mil")).unwrap(), b"program");
        assert_eq!(
            fs::read(dst.join("weights/weight.bin")).unwrap(),
            vec![7u8; 1 << 20]
        );
        assert_eq!(fs::read_to_string(marker_of(&dst)).unwrap(), "new\n");
        assert!(!archive.exists() && !marker_of(&archive).exists());
        for left in [".old", ".unpacking"] {
            assert!(!dir.join(format!("e.mlmodelc{left}")).exists());
        }
        // what isn't an archive leaves the encoder in place as it was
        fs::write(&archive, b"not an archive").unwrap();
        assert!(unpack_encoder(&archive, &dst).is_err());
        assert_eq!(fs::read(dst.join("model.mil")).unwrap(), b"program");
        assert!(!dir.join("e.mlmodelc.unpacking").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
