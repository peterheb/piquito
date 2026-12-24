//! Piquito's desktop app: drop audio or video files, read their transcripts.
//! The audio comes out through the OS's media libraries (or ffmpeg, see
//! decode.rs) and is transcribed on this computer by the engine; each finished
//! transcript is kept on the recent list, and its audio in the cache to
//! play it back against.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use piquito_app::strings::{t, Problem};
use piquito_app::{
    audio, audiocache, awake, decode, download, editions, engine, format, model, recent, strings,
    transcribe, voices,
};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder};

/// The model and a transcriber over it, loaded once and kept.
struct Engine {
    model: engine::Model,
    asr: engine::Asr,
    path: PathBuf,
    /// its encoder the Neural Engine's: one loaded before its Core ML
    /// encoder came (Manage models' offer) is loaded again
    neural: bool,
}

/// The diarizer and its model, loaded the first time speakers are asked
/// for and kept, as the engine is. The diarizer goes first, before the
/// model it reads.
struct Diarizer {
    diar: engine::Diar,
    model: engine::Model,
    path: PathBuf,
}

/// The speaker embedder and its model, loaded the first time a
/// transcript's speakers are heard (voices.rs) and kept. The embedder goes
/// first, before the model it reads.
struct Embedder {
    embed: engine::Embed,
    #[allow(dead_code)]
    model: engine::Model,
    path: PathBuf,
}

#[derive(Default)]
struct AppState {
    engine: Mutex<Option<Engine>>,
    diarizer: Mutex<Option<Diarizer>>,
    embedder: Mutex<Option<Embedder>>,
    /// The model download under way, paused or failed: one at a time.
    download: Mutex<Option<Arc<download::Job>>>,
    /// The transcription asked to stop, by id; 0 for none.
    stop: AtomicU32,
    /// The transcription whose speakers the window's switch turned off
    /// while it ran, by id; 0 for none (transcribe::Speakers::off_when).
    quiet: AtomicU32,
    /// The model file the transcription under way uses, from its reading of
    /// the settings to its end (Using): Manage models can't delete it
    /// meanwhile, whichever model is in use by then (delete_model).
    transcribing: Mutex<Option<PathBuf>>,
    /// Files the system asked the app to open (a .pkf double-clicked) before
    /// the page was there to take them (hand_over), and whether it is now;
    /// the lock is held for both, so that none falls between.
    opened: Mutex<Vec<String>>,
    page_ready: AtomicBool,
    /// Transcripts off the recent list whose Undo is still offered: deleted
    /// when it goes, or as the app quits if that is first (forget_recent).
    parting: Mutex<Vec<String>>,
    /// On Linux, the server the player's audio comes from, from the first
    /// file played (serve.rs).
    #[cfg(target_os = "linux")]
    serve: Mutex<Option<piquito_app::serve::Server>>,
}

/// A transcription's model file in AppState.transcribing, until it ends,
/// however it ends.
struct Using<'a>(&'a Mutex<Option<PathBuf>>);

impl<'a> Using<'a> {
    fn new(slot: &'a Mutex<Option<PathBuf>>, path: &Path) -> Using<'a> {
        *slot.lock().unwrap() = Some(path.to_path_buf());
        Using(slot)
    }
}

impl Drop for Using<'_> {
    fn drop(&mut self) {
        *self.0.lock().unwrap() = None;
    }
}

const VIDEO: &[&str] = &["mp4", "m4v", "mov", "webm", "mkv", "wmv", "avi", "3gp"];

/// A video's frame rate, for times in frames; 0 for audio, and for a video
/// whose rate neither the OS nor ffmpeg can say.
fn fps_of(path: &Path) -> f64 {
    let video = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| VIDEO.contains(&e.to_ascii_lowercase().as_str()));
    if video {
        decode::frame_rate(path).unwrap_or(0.0)
    } else {
        0.0
    }
}

/// The app's data folder, the one piquito-cli finds (model::data_dir).
fn data_dir() -> Result<PathBuf, String> {
    model::data_dir().ok_or_else(|| "no data folder for the app on this system".to_string())
}

/// The Microsoft Store edition: the same exes as the setup program's,
/// wrapped in an MSIX package, so they ask Windows whether they run from
/// one, for About; where its data is, data_in_package says. Asked with no
/// buffer, the call answers ERROR_INSUFFICIENT_BUFFER in a
/// package and APPMODEL_ERROR_NO_PACKAGE outside one (appmodel.h).
#[cfg(target_os = "windows")]
fn store_edition() -> bool {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentPackageFullName(len: *mut u32, name: *mut u16) -> i32;
    }
    const APPMODEL_ERROR_NO_PACKAGE: i32 = 15700;
    let mut len = 0u32;
    unsafe {
        GetCurrentPackageFullName(&mut len, std::ptr::null_mut()) != APPMODEL_ERROR_NO_PACKAGE
    }
}

/// On a Mac, the Mac App Store's copy: the one macOS runs in its sandbox
/// (scoped.rs).
#[cfg(not(target_os = "windows"))]
fn store_edition() -> bool {
    piquito_app::scoped::sandboxed()
}

/// Whether the data folder is the package's own, which Explorer outside
/// the package does not show and uninstalling deletes; then the page hides
/// the model's Show in File Explorer and says so in Privacy. Windows
/// redirects only a folder the package makes: where the setup program's
/// copy made the data folder (%APPDATA%\Piquito, model::data_dir) first,
/// the Store's copy reads and writes that real folder (the signed test
/// package on the 9950X, 2026-10-26, with the folder's name before 1.0).
/// The package's copy is under its LocalCache, which is not redirected,
/// and the package sees the two merged, its own first. So the data is its
/// own when that copy is there, or when no folder is there yet, as the
/// first write will make one in the package.
#[cfg(target_os = "windows")]
fn data_in_package(data: &Path) -> bool {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentPackageFamilyName(len: *mut u32, name: *mut u16) -> i32;
    }
    let mut name = [0u16; 65]; // PACKAGE_FAMILY_NAME_MAX_LENGTH + 1, appmodel.h
    let mut len = name.len() as u32;
    if unsafe { GetCurrentPackageFamilyName(&mut len, name.as_mut_ptr()) } != 0 {
        return false; // not in a package
    }
    let family = String::from_utf16_lossy(&name[..len.saturating_sub(1) as usize]);
    let (Some(local), Some(folder)) = (std::env::var_os("LOCALAPPDATA"), data.file_name()) else {
        return false;
    };
    let own = Path::new(&local)
        .join("Packages")
        .join(family)
        .join(r"LocalCache\Roaming")
        .join(folder);
    own.exists() || !data.exists()
}

#[cfg(not(target_os = "windows"))]
fn data_in_package(_: &Path) -> bool {
    false
}

/// Where the recent list's audio is kept: the webview may read this folder
/// and nothing else (tauri.conf.json, assetProtocol). Tauri's cache folder,
/// named for the identifier, net.pktito.app, unlike the data folder
/// (model::data_dir): it is out of sight, beside the webview's own storage,
/// which stays there too, and on Windows the app's name in %LOCALAPPDATA%
/// is the setup program's install folder.
fn audio_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_cache_dir()
        .map(|d| d.join("audio"))
        .map_err(|e| e.to_string())
}

/// Where each transcript's audio is kept as the engine heard it, an LSC1 file
/// (audiocache.rs): what its player's WAV is made from when it is opened,
/// and what finding its speakers reads. The WAVs in audio_dir are for
/// playing only: this run's, and let go at the next start.
fn heard_dir(app: &AppHandle) -> Result<PathBuf, String> {
    audio_dir(app).map(|d| d.join("heard"))
}

/// The transcripts whose WAV the window has been handed since the app
/// started: the start's conversion of 0.9.8's WAVs (convert_wavs) leaves
/// theirs, which may be playing.
static HANDED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The app, for what is said from where no handle is passed: neural's word
/// that Core ML put the encoder on the CPU, from any of the places that
/// load a model.
#[cfg(target_os = "macos")]
static APP: std::sync::OnceLock<tauri::AppHandle> = std::sync::OnceLock::new();

fn handed(id: &str) {
    HANDED.lock().unwrap().push(id.to_string());
}

/// Transcript id's WAV to play, if this run has made it.
fn wav_there(app: &AppHandle, id: &str) -> Option<PathBuf> {
    let wav = audio::wav_in(&audio_dir(app).ok()?, id);
    // handed and looked for at once: convert_wavs lets go of a WAV under the
    // same lock, so never of one this hands the window
    let mut h = HANDED.lock().unwrap();
    h.push(id.to_string());
    wav.is_file().then_some(wav)
}

/// Transcript id's WAV to play, made from its kept audio (heard_dir): a
/// 74-minute transcript's in 0.9 s on the M4 Pro (audio.rs, kept_tests), on
/// reload_audio's thread, the transcript on the screen meanwhile. None
/// where none is kept.
fn wav_from_kept(app: &AppHandle, id: &str) -> Option<PathBuf> {
    let x = audiocache::load_any(&heard_dir(app).ok()?, id)?;
    audio::save(&audio_dir(app).ok()?, id, &x, decode::RATE as u32).ok()
}

/// 0.9.8 kept every transcript's audio as a WAV to play: each one the recent
/// list has, kept as LSC1 instead, and the WAVs let go but those the window
/// has been handed (audio::to_kept). Off the window's thread: this Mac's
/// 10.5 hours took 35 s, to 58% of the WAVs' bytes (music in them; speech
/// is nearer a third).
fn convert_wavs(app: &AppHandle, keep: &[String]) {
    let (Ok(dir), Ok(heard), Ok(data)) = (audio_dir(app), heard_dir(app), data_dir()) else {
        return;
    };
    audio::to_kept(
        &dir,
        &heard,
        keep,
        |id| {
            recent::load(&data, id)
                .map(|t| source_of(&t.item.path))
                .unwrap_or_else(|_| source_of(&audio::wav_in(&dir, id)))
        },
        &HANDED,
    );
}

/// What a kept audio's name says it was made from (audiocache::Source).
fn source_of(path: &Path) -> audiocache::Source {
    let (size, modified) = recent::stamp(path);
    audiocache::Source {
        what: path.to_string_lossy().into_owned(),
        size,
        modified: modified as i64,
    }
}

/// A catalog model as the window offers it (editions::view): its entry,
/// with `bytes` what it takes on this computer.
#[derive(Serialize)]
struct Offer {
    #[serde(flatten)]
    entry: serde_json::Value,
    /// Downloaded and on this computer, in an edition that runs.
    have: bool,
    /// Bytes kept from a download of it that stopped.
    partial: u64,
    /// The bytes of the NPU's edition, which Manage models offers where the
    /// CPU's runs here, or of the whole model where the NPU's runs and the
    /// GPU would outrun it: Faster (editions::Kind).
    faster: Option<u64>,
    /// The bytes of the catalog's newer files for the edition that runs
    /// here, which Manage models offers: Update.
    update: Option<u64>,
    /// Why the NPU refused the edition that fits best, where it did.
    refused: Option<String>,
}

#[derive(Serialize)]
struct Status {
    /// The catalog model in use, by name.
    model: Option<String>,
    /// A retired model's successor, to offer (model::successor_wanted): the
    /// window asks before downloading it, and the retired model transcribes
    /// until it is here.
    upgrade: Option<&'static str>,
    /// The person said Not now to upgrade: only Manage models offers it.
    upgrade_declined: bool,
    /// The retired model whose successor took its place, until the window
    /// has said so (seen_replaced).
    replaced: Option<String>,
    /// A model file of the user's own, used instead when set.
    model_file: Option<PathBuf>,
    /// The model in use is for every recording (model::Settings::alone)
    alone: bool,
    /// The catalog or retired model that file is a copy of, by its name,
    /// for the window to name it as that model; else the window gives the
    /// file's name (model::choose_file). Its name, not its key: Parakeet
    /// v3, retired, has Parakeet Ultra's.
    model_file_is: Option<&'static str>,
    /// There is a model on this computer to transcribe with.
    ready: bool,
    catalog: Vec<Offer>,
    /// A download under way, paused or failed.
    download: Option<download::State>,
    prefs: model::Prefs,
    /// The app's, from Cargo.toml, for About.
    version: &'static str,
    backend: String,
    /// A Mac whose Neural Engine runs a model's Core ML edition
    /// (model::neural), which About names beside the backend, as Android
    /// names the Snapdragon's NPU (PKT-39).
    neural: bool,
    platform: &'static str,
    /// Running from the Microsoft Store's package, or on a Mac in the App
    /// Store's sandbox (store_edition).
    store: bool,
    /// The data folder is that package's own (data_in_package).
    data_in_package: bool,
    /// The file manager can show the models' folder, which the model menu
    /// offers beside Manage models: not where the data is the Store
    /// package's own (data_in_package), which Explorer outside the package
    /// does not show.
    reveal: bool,
    media: &'static [&'static str],
    video: &'static [&'static str],
    /// The model that tells the speakers apart, where this build offers one.
    diarizer: Option<DiarizerOffer>,
    /// Whether speakers can be recognized across recordings: the build
    /// offers the speaker embedder (model::EMBEDDER), or PIQUITO_EMBEDDER
    /// names its file (voices.rs).
    voices: bool,
}

/// The speaker models as the Speakers switch offers them, a set
/// (model::speaker_set) under the diarizer's name: what they come to, and
/// whether they are here.
#[derive(Serialize)]
struct DiarizerOffer {
    name: &'static str,
    license: &'static str,
    /// The set's size.
    bytes: u64,
    /// What of it is still to download: all of it, or after an update of
    /// the app that added a model to the set, that model.
    need: u64,
    /// What a download of it that stopped kept, for Manage models' list and
    /// its total.
    kept: u64,
    /// All of it is here: Speakers can be on.
    have: bool,
}

fn speakers_offer(data: &Path) -> Option<DiarizerOffer> {
    let d = model::DIARIZER?;
    let wanted = model::speakers_wanted(&data.join("models"));
    Some(DiarizerOffer {
        name: d.name,
        license: d.license,
        bytes: model::speaker_set().iter().map(|d| d.model.bytes).sum(),
        need: wanted.iter().map(|w| w.bytes).sum(),
        kept: wanted.iter().map(|w| w.partial()).sum(),
        have: model::speakers_here(data),
    })
}

/// A file dialog owned by the window on Windows, so that it is modal and in
/// front of it: one without an owner opened behind the window in the
/// Windows test (2026-10-21), where it could sit unnoticed. macOS runs its
/// panels modal for the app already.
fn file_dialog(app: &AppHandle) -> FileDialogBuilder<tauri::Wry> {
    let d = app.dialog().file();
    #[cfg(target_os = "windows")]
    if let Some(w) = app.get_webview_window("main") {
        return d.set_parent(&w);
    }
    d
}

/// Load the model at path into the engine, unless it is the one there, on
/// PIQUITO_THREADS's threads (transcribe::threads_wanted); on a Mac with its
/// Core ML encoder where it has one, on Windows on Arm with its graph for
/// the NPU (model::encoder_of, neural).
fn ensure_engine<'a>(
    slot: &'a mut Option<Engine>,
    data: &Path,
    path: &Path,
) -> Result<&'a mut Engine, String> {
    // a download that replaces one of its files, put in place now that
    // nothing is transcribing with it (editions::settle)
    if let Some(e) = model::catalog_file(data, path) {
        let dir = data.join("models");
        if editions::pending(&dir, e) {
            *slot = None;
            if let Err(why) = editions::settle(&dir, e) {
                eprintln!("piquito: {why}");
            }
        }
    }
    let encoder = model::encoder_of(data, path);
    let stale = |e: &Engine| e.path != path || (encoder.is_some() && !e.neural);
    if slot.as_ref().map(stale).unwrap_or(true) {
        *slot = None;
        let model = engine::Model::load(path)?;
        #[allow(unused_mut)]
        let mut asr = engine::Asr::new(&model, transcribe::threads_wanted())?;
        let neural = encoder_for(&mut asr, &model, encoder.as_deref())?;
        *slot = Some(Engine {
            model,
            asr,
            path: path.to_path_buf(),
            neural,
        });
    }
    Ok(slot.as_mut().unwrap())
}

fn ensure_diarizer<'a>(
    slot: &'a mut Option<Diarizer>,
    path: &Path,
) -> Result<&'a mut Diarizer, String> {
    if slot.as_ref().is_none_or(|d| d.path != path) {
        *slot = None;
        let model = engine::Model::load(path)?;
        let diar = engine::Diar::new(&model, transcribe::threads_wanted())?;
        *slot = Some(Diarizer {
            diar,
            model,
            path: path.to_path_buf(),
        });
    }
    Ok(slot.as_mut().unwrap())
}

/// The speaker embedder's model, loaded where it is here; None where it
/// is not. It is one of the speaker models, downloaded with the diarizer
/// when Speakers is turned on (model::speaker_set), and never fetched from
/// here: until 2026-12-04 it was, quietly, the one download the app began
/// by itself.
fn ensure_embedder<'a>(slot: &'a mut Option<Embedder>, data: &Path) -> Option<&'a mut Embedder> {
    let path = model::embedder_file(data)?;
    if slot.as_ref().is_none_or(|e| e.path != path) {
        *slot = None;
        let model = engine::Model::load(&path).ok()?;
        // the library's threads (pk_embed_new: a core of every kind but
        // the slowest, eight at most): a recording's 24 clips at most are
        // 0.45 s of an M4 Pro's eight and 0.8 s of two
        let embed = engine::Embed::new(&model, 0).ok()?;
        *slot = Some(Embedder { embed, model, path });
    }
    slot.as_mut()
}

/// A transcript's speakers heard, off the caller's thread: their clips
/// embedded and kept, and each one recognized; the window told of names
/// that changed ("voices"). Then the voices of transcripts let go from the
/// recent list let go too. With recognizing speakers turned off, none of
/// it: no clip is kept and no model fetched. The window is told when it
/// begins and ends ("voices_hearing"), and says so under the transcript:
/// seconds in which nothing else showed that anything was happening (of the phones: "the app just appears hung").
fn hear_voices(app: &AppHandle, id: &str, x: &[f32], stretches: &[transcribe::Stretch]) {
    if stretches.iter().all(|g| g.speaker == 0) {
        return;
    }
    let Ok(data) = data_dir() else {
        return;
    };
    if !voices::load_store(&data).is_on() {
        return;
    }
    let cut = voices::cut(x, stretches);
    let (app, id) = (app.clone(), id.to_string());
    // "updating": the saved voices made again for a new embedder first
    // (voices::updating), which the window says in other words
    let hearing = |app: &AppHandle, id: &str, on: bool, updating: bool| {
        let _ = app.emit(
            "voices_hearing",
            serde_json::json!({ "recent": id, "on": on, "updating": updating }),
        );
    };
    hearing(&app, &id, true, false);
    std::thread::spawn(move || {
        let state = app.state::<AppState>();
        let mut slot = state.embedder.lock().unwrap();
        let Some(e) = ensure_embedder(&mut slot, &data) else {
            hearing(&app, &id, false, false);
            return;
        };
        if voices::updating(&data, e.embed.model()) {
            hearing(&app, &id, true, true);
        }
        let t = Instant::now();
        match voices::hear(&data, &id, cut, &mut e.embed) {
            Ok(r) => {
                if std::env::var_os("PIQUITO_VOICES_LOG").is_some() {
                    eprintln!("voices: {id} heard in {:.3} s", t.elapsed().as_secs_f64());
                }
                if let Some(r) = r {
                    let _ = app.emit("voices", r);
                }
            }
            Err(why) => eprintln!("voices: {id}: {why}"),
        }
        drop(slot);
        hearing(&app, &id, false, false);
        voices::prune(&data);
    });
}

/// The encoder an NPU runs, where one does (neural), as the engine loads a
/// model: whether it runs there. A file without an encoder of its own (an
/// NPU edition's) runs only with the NPU's, and without it that is the
/// error here, not the "out of memory" pk_asr_transcribe's -1 would read as
/// (an NPU's edition refused here leaves its slim file where no whole one
/// is beside it; pktito-9950x on the X2 Elite, 2026-12-13).
fn encoder_for(
    asr: &mut engine::Asr,
    m: &engine::Model,
    encoder: Option<&Path>,
) -> Result<bool, String> {
    let on = neural(asr, m, encoder)?;
    if !on && !m.has_encoder() {
        return Err(format!(
            "{}'s file here has no encoder of its own and no NPU here runs one: Manage models downloads the whole model",
            m.name()
        ));
    }
    Ok(on)
}

/// On a Mac, the encoder on the Neural Engine, the Core ML model at
/// encoder (model::encoder_of); whether it runs there. Core ML compiles it
/// for this Mac the first time the app loads it (about 10 s for v2 on the
/// M4 Pro), once. Where the Neural Engine can't run it, a whole model file
/// runs its own encoder on the CPU; the Neural Engine edition's file has
/// none, and that is the error.
#[cfg(target_os = "macos")]
fn neural(
    asr: &mut engine::Asr,
    m: &engine::Model,
    encoder: Option<&Path>,
) -> Result<bool, String> {
    let Some(encoder) = encoder else {
        return Ok(false);
    };
    let tried = if editions::refusing_for_test() {
        Err("PIQUITO_REFUSE_NPU=1".to_string())
    } else {
        asr.use_ane(Some(encoder))
    };
    match tried {
        Ok(()) => {
            // its run on silence over twice the least it has taken on this
            // Mac: Core ML put it on the CPU, saying nothing, which a
            // restart ends (transcribe::ane_slow)
            let took = asr.ane_warm_seconds();
            let dir = encoder.parent().unwrap_or(Path::new("."));
            if transcribe::ane_slow(dir, &editions::Device::this().here, encoder, took) {
                eprintln!("piquito: the Neural Engine's run took {took:.3} s, over twice its least here: Core ML's CPU");
                if let Some(app) = APP.get() {
                    let _ = app.emit("slow_npu", ());
                }
            }
            Ok(true)
        }
        Err(why) => {
            let _ = asr.use_ane(None);
            model::refuse_npu(encoder, &why);
            if m.has_encoder() {
                eprintln!(
                    "piquito: the Neural Engine can't run the encoder ({why}); using the CPU"
                );
                Ok(false)
            } else {
                Err(format!(
                    "the Neural Engine can't run the model's encoder: {why}"
                ))
            }
        }
    }
}

/// On Windows on Arm, the encoder on a Snapdragon's NPU, the graph at
/// encoder compiled for its Hexagon (model::encoder_of); whether it runs
/// there. A graph made for another chip of this Hexagon is checked first,
/// once (npucheck.rs). Where QNN refuses it or it fails its check, that is
/// remembered (model::refuse_npu), and a whole model file
/// runs its own encoder on the CPU; a slim one has none, and that is the
/// error, after which Manage models offers the whole file.
#[cfg(all(windows, target_arch = "aarch64"))]
fn neural(
    asr: &mut engine::Asr,
    m: &engine::Model,
    encoder: Option<&Path>,
) -> Result<bool, String> {
    use piquito_app::npucheck::{self, Before};
    let Some(graph) = encoder else {
        return Ok(false);
    };
    let found = model::npu_edition(graph);
    let before = found.map_or(Before::Run, |(dir, e, ed)| {
        npucheck::before(dir, e, ed, editions::Device::this())
    });
    let tried = if editions::refusing_for_test() {
        Err("PIQUITO_REFUSE_NPU=1".to_string())
    } else if let Before::Refused(why) = &before {
        Err(why.clone())
    } else {
        asr.use_qnn(graph)
    };
    let tried = tried.and_then(|()| match (&before, found) {
        (Before::Check(sha), Some((dir, e, ed))) => match npucheck::run(m, asr, sha) {
            Ok(()) => {
                npucheck::passed(dir, e, ed, editions::Device::this());
                Ok(())
            }
            Err(why) => {
                asr.stop_qnn();
                Err(why)
            }
        },
        _ => Ok(()),
    });
    let Err(why) = tried else {
        return Ok(true);
    };
    model::refuse_npu(graph, &why);
    if m.has_encoder() {
        eprintln!("piquito: the NPU can't run the encoder ({why}); using the CPU");
        Ok(false)
    } else {
        Err(format!("the NPU can't run the model's encoder: {why}"))
    }
}

#[cfg(not(any(target_os = "macos", all(windows, target_arch = "aarch64"))))]
fn neural(
    _asr: &mut engine::Asr,
    _m: &engine::Model,
    _encoder: Option<&Path>,
) -> Result<bool, String> {
    Ok(false)
}

/// Downloads that replace a model's files put in place (editions::settle)
/// while nothing is transcribing and no download is under way: the engine
/// lets go of those files first, so that Windows can rename over them, and
/// the next transcription loads the new ones.
fn settle_idle(state: &AppState, dir: &Path) {
    if state.transcribing.lock().unwrap().is_some() {
        return;
    }
    if state
        .download
        .lock()
        .unwrap()
        .as_ref()
        .is_some_and(|j| j.alive())
    {
        return;
    }
    let Ok(mut slot) = state.engine.try_lock() else {
        return;
    };
    for e in model::CATALOG {
        if !editions::pending(dir, e) {
            continue;
        }
        if slot.as_ref().is_some_and(|en| {
            model::catalog_file(dir.parent().unwrap_or(dir), &en.path)
                .is_some_and(|x| x.name == e.name)
        }) {
            *slot = None;
        }
        if let Err(why) = editions::settle(dir, e) {
            eprintln!("piquito: {why}");
        }
    }
}

/// A retired model's successor in its place, once it is here (model::retire),
/// while nothing transcribes: the engine lets go of the retired model's
/// file first, as Delete has it (delete_model).
fn retire_idle(state: &AppState, data: &Path) {
    if state.transcribing.lock().unwrap().is_some() {
        return;
    }
    let Ok(mut slot) = state.engine.try_lock() else {
        return;
    };
    let dir = data.join("models");
    let held = slot.as_ref().is_some_and(|en| {
        model::RETIRED.iter().any(|r| {
            [
                model::file_in(&dir, &r.entry),
                model::slim_in(&dir, &r.entry),
            ]
            .iter()
            .any(|f| model::same_file(&en.path, f))
        })
    });
    if model::successor_wanted(data).is_none() && held {
        *slot = None;
    }
    model::retire(data, |_| false);
}

/// The version that ran here before this run (model::ran_before), read
/// and replaced once at start, before the window asks: what a new model's
/// announce goes by all this run.
static RAN_BEFORE: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();

// async, so Tauri runs it off the window's thread, where a sync command
// runs: editions::view's Device::this() probes the GPU on its first call
// in a run (0.35 to 0.39 s on a GB10), or waits for start-up's probe to
// finish, and the window would stop meanwhile. Each command that reaches
// Device::this() is async for it.
#[tauri::command]
async fn status(state: State<'_, AppState>) -> Result<Status, Problem> {
    let data = data_dir()?;
    let mut s = model::load_settings(&data);
    if s.model_file.as_ref().map(|p| !p.is_file()).unwrap_or(false) {
        // moved or deleted since: the catalog model is in use again, if there is one
        (s.model_file, s.model_file_is) = (None, None);
        model::save_settings(&data, &s)?;
    }
    let dir = data.join("models");
    settle_idle(&state, &dir);
    retire_idle(&state, &data);
    let s = model::load_settings(&data);
    let in_package = data_in_package(&data);
    let download = state
        .download
        .lock()
        .unwrap()
        .as_ref()
        .map(|j| j.state())
        .filter(|d| d.step != "done" && d.step != "cancelled");
    Ok(Status {
        ready: model::usable(&data, &s).is_some(),
        upgrade: model::successor_wanted(&data).map(|e| e.name),
        upgrade_declined: model::successor_wanted(&data)
            .is_some_and(|e| s.declined.as_deref() == Some(e.name)),
        replaced: s.replaced,
        // a retired model, until its successor takes its place, as the
        // successor: the window names the place, which is the successor's
        model: s
            .model
            .map(|m| model::retired(&m).map_or(m.clone(), |r| r.by.to_string())),
        model_file_is: s
            .model_file
            .as_ref()
            .and(s.model_file_is.as_deref())
            .and_then(model::any_entry)
            .map(|e| e.name),
        model_file: s.model_file,
        alone: s.alone,
        catalog: model::CATALOG
            .iter()
            .map(|e| {
                let v = editions::view(&dir, e, editions::Device::this());
                let mut entry = serde_json::to_value(e).unwrap_or_default();
                entry["bytes"] = v.bytes.into();
                entry["beside"] = serde_json::to_value(&v.beside).unwrap_or_default();
                // a new model, announced on this run, where an earlier version
                // ran here: the window offers it, and keeps the offer
                // (prefs.pending_offer) until the person acts on it
                let before = RAN_BEFORE.get().and_then(|b| b.as_deref());
                entry["announced"] =
                    (!model::announced(e, before, env!("CARGO_PKG_VERSION")).is_empty()).into();
                let of = |k| v.offer.as_ref().filter(|o| o.kind == k);
                Offer {
                    entry,
                    have: v.runs.is_some(),
                    partial: of(editions::Kind::Download).map_or(0, |o| o.kept),
                    faster: of(editions::Kind::Faster).map(|o| o.bytes),
                    update: of(editions::Kind::Update).map(|o| o.bytes),
                    refused: v.refused,
                }
            })
            .collect(),
        download,
        prefs: s.prefs,
        version: env!("CARGO_PKG_VERSION"),
        backend: engine::backend(),
        neural: model::neural() && !editions::Device::this().gpu_first,
        platform: std::env::consts::OS,
        store: store_edition(),
        data_in_package: in_package,
        reveal: !in_package,
        media: decode::MEDIA,
        video: VIDEO,
        diarizer: speakers_offer(&data),
        voices: model::EMBEDDER.is_some() || model::embedder_file(&data).is_some(),
    })
}

/// The catalog for the languages someone speaks, the first the one spoken
/// most, in the order the window lists it, each model with whether it is
/// the recommended one and why, its accuracy units in each language, its
/// bolts and download here and whether it would be slow here
/// (editions::ranked).
// async, off the window's thread, as status is: Device::this()
#[tauri::command]
async fn ranked(languages: Vec<String>) -> Result<Vec<editions::Ranked>, Problem> {
    let dir = data_dir()?.join("models");
    // the speeds the probe kept, where they hold here; never measured from a
    // list (probe::load): that is the start-up thread's, after adopt
    piquito_app::probe::load(&dir);
    let languages: Vec<&str> = languages.iter().map(String::as_str).collect();
    Ok(editions::ranked(
        model::CATALOG,
        &languages,
        &editions::Device::this().probed(),
        &editions::Refusals::read(&dir),
    ))
}

/// The window has said that a retired model's successor took its place.
#[tauri::command]
fn seen_replaced() -> Result<(), Problem> {
    let data = data_dir()?;
    let mut s = model::load_settings(&data);
    s.replaced = None;
    Ok(model::save_settings(&data, &s)?)
}

/// Not now, to the successor the start screen offers (Status::upgrade).
#[tauri::command]
fn decline_upgrade(name: String) -> Result<(), Problem> {
    let data = data_dir()?;
    let mut s = model::load_settings(&data);
    s.declined = Some(name);
    Ok(model::save_settings(&data, &s)?)
}

#[tauri::command]
fn set_prefs(prefs: model::Prefs) -> Result<(), Problem> {
    let data = data_dir()?;
    let mut s = model::load_settings(&data);
    s.prefs = prefs;
    Ok(model::save_settings(&data, &s)?)
}

/// What Select language offers (app.js, selectLanguage): the languages there
/// are words in, the one chosen, None for the system's, and which that is.
#[derive(Serialize)]
struct Languages {
    have: Vec<&'static str>,
    chosen: Option<String>,
    system: &'static str,
}

#[tauri::command]
fn languages() -> Result<Languages, Problem> {
    Ok(Languages {
        have: strings::languages(),
        chosen: model::load_settings(&data_dir()?).language,
        system: strings::system(),
    })
}

/// The window in tag's language from now on, None for the system's: kept in
/// the settings, the Mac's menu bar worded again, and the language and its
/// words for the page, which loads itself again with them.
#[tauri::command]
fn choose_language(app: AppHandle, tag: Option<String>) -> Result<(String, String), Problem> {
    let data = data_dir()?;
    let mut s = model::load_settings(&data);
    s.language = tag;
    model::save_settings(&data, &s)?;
    strings::choose(s.language.as_deref());
    #[cfg(target_os = "macos")]
    menu_bar(&app).map_err(|e| e.to_string())?;
    #[cfg(not(target_os = "macos"))]
    let _ = app;
    Ok((strings::lang().to_string(), strings::json()))
}

/// The credit of each model the app can use, for About's Models (build.rs,
/// credits): JSON, [{name, task, by, license, license_url, source, and
/// changes and notice where it has them}].
#[tauri::command]
fn credits() -> &'static str {
    model::CREDITS
}

/// What About's bird sings when it is clicked (chirp.rs): its samples, 16-bit
/// little-endian at chirp::RATE, one channel, as they are and not as JSON. Off
/// the window's thread, since the first call makes them.
#[tauri::command]
async fn chirp() -> tauri::ipc::Response {
    let samples = tauri::async_runtime::spawn_blocking(piquito_app::chirp::samples)
        .await
        .unwrap_or(&[]);
    tauri::ipc::Response::new(
        samples
            .iter()
            .flat_map(|x| x.to_le_bytes())
            .collect::<Vec<u8>>(),
    )
}

/// This machine's GPU as the engine found it (engine::gpu), for About, which
/// asks when it first opens: not part of status, since the first answer in
/// a run of the app is the engine's probe, which opens CUDA and Vulkan and may time the
/// GPU against the CPU. Off the window's thread for that.
#[tauri::command]
async fn gpu() -> Option<engine::Gpu> {
    tauri::async_runtime::spawn_blocking(engine::gpu).await.ok()
}

/// Qualcomm's notice files for the open-source code in the NPU's libraries,
/// where they are beside the exe (scripts/qnn-windows.ps1): the SDK's
/// version, then each file's name and text, for About's licenses. None in
/// any build without them.
#[tauri::command]
fn npu_notice(app: AppHandle) -> Option<(String, Vec<(String, String)>)> {
    let dir = app.path().resource_dir().ok()?.join("licenses");
    let version = fs::read_to_string(dir.join("QNN_VERSION.txt")).ok()?;
    let texts = ["QNN_NOTICE.txt", "QNN_NOTICE_WINDOWS.txt"]
        .iter()
        .filter_map(|f| Some((f.to_string(), fs::read_to_string(dir.join(f)).ok()?)))
        .collect();
    Some((version.trim().to_string(), texts))
}

/// Use a catalog model that is on this computer: with alone, for every
/// recording, or with it false, as Automatic, a language's recordings going
/// to the model here that takes them from it (model::Settings::alone);
/// without it, whichever of the two it was.
// async, off the window's thread, as status is (model::have_any reaches
// Device::this())
#[tauri::command]
async fn choose_model(name: String, alone: Option<bool>) -> Result<(), Problem> {
    let e = model::entry(&name).ok_or("no such model")?;
    let data = data_dir()?;
    if !model::have_any(&data.join("models"), e) {
        return Err(Problem::new("choose.not_downloaded"));
    }
    let mut s = model::load_settings(&data);
    s.model = Some(name);
    s.alone = alone.unwrap_or(s.alone);
    (s.model_file, s.model_file_is) = (None, None);
    Ok(model::save_settings(&data, &s)?)
}

/// Download a catalog model, or go on with its download; once it checks it
/// is the model in use, but with only, for Transcribe again, whose run is
/// the model's alone, and for a model that takes one language's recordings
/// from the one in use. with, the models that come with it in setup
/// (Ranked::beside), in the same download. "download" events say how it
/// goes.
// async, off the window's thread, as status is (model::runs and Job::new
// reach Device::this())
#[tauri::command]
async fn download_model(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    only: Option<bool>,
    with: Option<Vec<String>>,
) -> Result<(), Problem> {
    let e = model::entry(&name).ok_or("no such model")?;
    let with: Vec<&'static model::Entry> = with
        .iter()
        .flatten()
        .filter_map(|n| model::entry(n))
        .collect();
    let dir = data_dir()?.join("models");
    let mut slot = state.download.lock().unwrap();
    if let Some(j) = slot.as_ref() {
        if j.alive() && !j.ctl.cancel.load(Ordering::Relaxed) {
            if j.name() == name {
                j.resume_now();
                return Ok(());
            }
            return Err(Problem::new("download.busy").with("name", j.name()));
        }
        // one cancelled and on its way out: let it delete what it had first
        let t = Instant::now();
        while j.alive() && t.elapsed() < Duration::from_secs(3) {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    // what Manage models offers: a download, Faster or an update
    let fresh = only != Some(true) && (model::runs(&dir, e).is_none() || !with.is_empty());
    let first = model::load_settings(&data_dir()?).model.is_none();
    let Some(job) = download::Job::new(e, &with, &dir, first) else {
        return Ok(());
    };
    let job = Arc::new(job);
    *slot = Some(job.clone());
    let (tell, done) = (app.clone(), app.clone());
    job.start(
        dir,
        move |s| {
            let _ = tell.emit("download", s);
        },
        move |_| {
            if let Ok(data) = data_dir() {
                retire_idle(&done.state::<AppState>(), &data);
            }
            if fresh {
                if let Ok(data) = data_dir() {
                    let mut s = model::load_settings(&data);
                    s.model = Some(e.name.into());
                    // setup's two are for Automatic
                    s.alone &= with.is_empty();
                    (s.model_file, s.model_file_is) = (None, None);
                    let _ = model::save_settings(&data, &s);
                }
            }
            // apart from the download's thread, which is the job's until it ends
            let mut set = with;
            set.push(e);
            std::thread::spawn(move || ready(&done, &set));
        },
    );
    Ok(())
}

/// Models downloaded, or their NPU editions, that transcriptions use, the
/// one in use or one that takes a language's recordings from it
/// (model::others): each loaded now, the one in use last, so that Core ML
/// compiles its encoder for this Mac (QNN loads its graph) while no one
/// waits on it, the window saying so ("preparing", true then false). Left to
/// the first transcription, the compile held it at "Loading the model" with
/// no word of why (after Manage models' Update, 2026-11-18). A transcription
/// meanwhile waits for the engine and finds it ready. Nothing for one with
/// no NPU encoder.
fn ready(app: &AppHandle, set: &[&'static model::Entry]) {
    let Ok(data) = data_dir() else { return };
    let settings = model::load_settings(&data);
    let Some(using) = model::usable(&data, &settings) else {
        return;
    };
    let mut paths: Vec<PathBuf> = model::others(&data, &settings, &using)
        .into_iter()
        .map(|(_, p)| p)
        .collect();
    paths.push(using);
    paths.retain(|p| {
        model::catalog_file(&data, p).is_some_and(|c| set.iter().any(|e| e.name == c.name))
            && model::encoder_of(&data, p).is_some()
    });
    // A graph for another chip of this Hexagon is checked at its first
    // load (npucheck.rs), and that waits for a transcription, which a
    // person starts with the screen on: a download can end with it off, a
    // Windows laptop then in Modern Standby, where QNN's load gives up after
    // 2 s and the check would read as a refusal (pktito-9950x on snappy's
    // X1E, 2026-12-13: "Waiting unloaded timeout! (over 2000 ms)").
    #[cfg(all(windows, target_arch = "aarch64"))]
    paths.retain(|p| {
        !model::encoder_of(&data, p)
            .and_then(|g| model::npu_edition(&g).map(|(d, e, ed)| (d.to_path_buf(), e, ed)))
            .is_some_and(|(d, e, ed)| {
                piquito_app::npucheck::due(&d, e, ed, editions::Device::this())
            })
    });
    if paths.is_empty() {
        return;
    }
    // the computer awake, and its display, while the graph loads
    // (Awake::display)
    let awake = awake::awake("Piquito is preparing a model");
    awake.display(true);
    let state = app.state::<AppState>();
    let _ = app.emit("preparing", true);
    let mut slot = state.engine.lock().unwrap();
    for p in &paths {
        if let Err(why) = ensure_engine(&mut slot, &data, p) {
            eprintln!("piquito: {why}");
        }
    }
    drop(slot);
    let _ = app.emit("preparing", false);
}

/// Download the speaker models (model::speaker_set), after the first model
/// in the setup or when the Speakers switch is turned on without them;
/// "download" events under the diarizer's name say how it goes, as a
/// model's do.
#[tauri::command]
fn download_diarizer(app: AppHandle, state: State<'_, AppState>) -> Result<(), Problem> {
    let d = model::DIARIZER.ok_or("no diarizer in this build")?;
    let dir = data_dir()?.join("models");
    let mut slot = state.download.lock().unwrap();
    if let Some(j) = slot.as_ref() {
        if j.alive() && !j.ctl.cancel.load(Ordering::Relaxed) {
            if j.name() == d.name {
                j.resume_now();
                return Ok(());
            }
            // the first model's, done and on its way out, which the
            // speaker model follows (app.js, the setup's download)
            if j.state().step != "done" {
                return Err(Problem::new("download.busy").with("name", j.name()));
            }
        }
        let t = Instant::now();
        while j.alive() && t.elapsed() < Duration::from_secs(3) {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // what of the set is not here: all of it, or the model an update of
    // the app added to it
    let files = model::speakers_wanted(&dir);
    if files.is_empty() {
        return Ok(());
    }
    let job = Arc::new(download::Job::files(&files));
    *slot = Some(job.clone());
    let tell = app.clone();
    job.start_files(files, move |s| {
        let _ = tell.emit("download", s);
    });
    Ok(())
}

/// Who said what in a finished transcript, from its saved recording without
/// transcribing it again: the diarizer over the whole of it, each word given
/// its speaker by NeMo's rule (pk_speakers), numbered by first word, and a
/// segment that two speakers share cut where the speaker changes, as
/// pk_sentences cuts one. Kept on the recent list, with the bar's stretches.
#[derive(Serialize)]
struct Found {
    segments: Vec<transcribe::Segment>,
    stretches: Vec<transcribe::Stretch>,
    /// The names its speakers had by hand before, if they were found
    /// before (voices::carry).
    names: Vec<String>,
    diarizer: String,
    /// What made it, the diarizer now among it (format::Made); None for a
    /// transcript kept before it was kept.
    made: Option<format::Made>,
}

/// How far find_speakers is through the recording of the transcript at
/// recent: done, 0 to 1, for the window's meter in play's place; and for its
/// speaker bar, the stretches that have ended since the last (closed) and
/// those going where the diarizer has got to (open), as transcribe::SoFar
/// has them; again where the bar started over, closed then all of it, in
/// place of what the window has (transcribe::Sent).
#[derive(Clone, Serialize)]
struct Finding<'a> {
    recent: &'a str,
    done: f64,
    closed: &'a [transcribe::Stretch],
    open: &'a [transcribe::Stretch],
    again: bool,
}

#[tauri::command]
async fn find_speakers(app: AppHandle, id: String) -> Result<Found, Problem> {
    tauri::async_runtime::spawn_blocking(move || speakers_of(&app, &id))
        .await
        .map_err(|e| Problem::from(e.to_string()))?
}

fn speakers_of(app: &AppHandle, id: &str) -> Result<Found, Problem> {
    let _awake = awake::awake("Piquito is finding the speakers");
    let state = app.state::<AppState>();
    let data = data_dir()?;
    // the speaker models are a set: without all of it, none of it runs
    let path = model::diarizer_file(&data)
        .filter(|_| model::speakers_here(&data))
        .ok_or_else(|| Problem::new("speakers.no_model"))?;
    let mut t = recent::load(&data, id)?;
    // the recording as the engine heard it, or the file again if the cache let it go
    let x = match audiocache::load_any(&heard_dir(app)?, id) {
        Some(x) => x,
        None => {
            let wav = audio::wav_in(&audio_dir(app)?, id);
            decode::decode(if wav.is_file() { &wav } else { &t.item.path })
                .map_err(|e| e.problem())?
        }
    };
    let mut slot = state.diarizer.lock().unwrap();
    let d = ensure_diarizer(&mut slot, &path).map_err(Problem::from)?;
    let heard_by = d.model.name();
    let named = format::Named::of(&d.model);
    // a whole percent at a time: a 3-hour recording is fed in hundredths;
    // the stretches ended since the last one sent with each
    let (mut shown, mut sent) = (0, transcribe::Sent::default());
    let tell = |done: f64, bar: &transcribe::SoFar| {
        let pct = (done * 100.0) as u32;
        if pct > shown {
            shown = pct;
            let (again, closed) = sent.more(bar);
            let _ = app.emit(
                "finding",
                Finding {
                    recent: id,
                    done,
                    closed,
                    open: &bar.open,
                    again,
                },
            );
        }
    };
    let (segments, stretches) = transcribe::find(
        &d.model,
        &mut d.diar,
        &x,
        std::mem::take(&mut t.segments),
        tell,
    )?;
    drop(slot);
    // named though it found no one: the JSON's "speakers": []
    // and the names its speakers had, if they were found before
    let (mut segments, mut stretches) = (segments, stretches);
    let names = voices::carry(&data, &t, id, &mut segments, &mut stretches);
    t.diarizer = heard_by;
    if let Some(m) = t.made.as_mut() {
        m.diarizer = Some(named);
    }
    t.segments = segments;
    t.stretches = stretches;
    t.names = names;
    // found because they were asked for: shown
    t.hidden = false;
    recent::replace(&data, &t)?;
    hear_voices(app, id, &x, &t.stretches);
    Ok(Found {
        segments: t.segments,
        stretches: t.stretches,
        names: t.names,
        diarizer: t.diarizer,
        made: t.made,
    })
}

#[tauri::command]
fn pause_download(state: State<'_, AppState>) {
    if let Some(j) = state.download.lock().unwrap().as_ref() {
        j.ctl.pause.store(true, Ordering::Relaxed);
    }
}

/// Stop the download and delete what it had.
// async, off the window's thread, as status is (model::remove_parts
// reaches Device::this())
#[tauri::command]
async fn cancel_download(app: AppHandle, state: State<'_, AppState>) -> Result<(), Problem> {
    match state.download.lock().unwrap().as_ref() {
        Some(j) => cancel(&app, j),
        None => Ok(()),
    }
}

/// j stopped and what it had deleted: by its thread, which says so, while it
/// runs; else here.
fn cancel(app: &AppHandle, j: &download::Job) -> Result<(), Problem> {
    if j.alive() {
        // its thread deletes what it had, and says so
        j.ctl.cancel.store(true, Ordering::Relaxed);
        return Ok(());
    }
    j.undo(&data_dir()?.join("models"));
    j.set_step("cancelled");
    let _ = app.emit("download", j.state());
    Ok(())
}

/// Manage models' Delete: a catalog model's downloaded file,
/// or with part what a download of it that stopped kept, as Cancel deletes
/// it. Deleting the model in use puts another downloaded one in its place,
/// whose name comes back for the window to say so, or none, and the window
/// goes back to choosing one (model::delete). The engine lets go of the file
/// first: Windows deletes no file that is mapped, and macOS and Linux free
/// its room only once nothing maps it. A transcription's model waits for it
/// to end, in use or not: a model chosen during it is in use while the one
/// before is still transcribing. The window greys their Deletes meanwhile.
// async, off the window's thread, as status is (model::remove_parts
// reaches Device::this())
#[tauri::command]
async fn delete_model(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    part: bool,
) -> Result<Option<String>, Problem> {
    if let Some(d) = model::DIARIZER.filter(|d| d.name == name) {
        return delete_diarizer(&state, d, part).map(|_| None);
    }
    let e = model::entry(&name).ok_or("no such model")?;
    let data = data_dir()?;
    let cant = |why: String| Problem::new("manage.cant_delete").detail(why);
    if part {
        if let Some(j) = state.download.lock().unwrap().as_ref() {
            if j.name() == name {
                return cancel(&app, j).map(|_| None);
            }
        }
        return model::remove_parts(&data.join("models"), e)
            .map(|_| None)
            .map_err(cant);
    }
    let dir = data.join("models");
    // its files: the whole one, and on a Mac the Neural Engine edition's
    let files = [model::file_in(&dir, e), model::slim_in(&dir, e)];
    let used = |p: &Path| files.iter().any(|f| model::same_file(p, f));
    let using = state.transcribing.lock().unwrap().clone();
    if using.is_some_and(|p| used(&p)) {
        return Err(Problem::new("manage.busy"));
    }
    // held until the file is gone, so that no transcription loads it
    // meanwhile; a transcription holding it has another model's file
    let mut engine = state.engine.try_lock();
    if let Ok(slot) = engine.as_mut() {
        if slot.as_ref().is_some_and(|en| used(&en.path)) {
            **slot = None;
        }
    }
    let now = model::delete(&data, e).map_err(cant)?;
    drop(engine);
    Ok(now.map(|x| x.name.to_string()))
}

/// Manage models' Delete of the speaker model: what a download of it kept,
/// or the model itself once nothing has it. A find or a transcription with
/// speakers holds the diarizer, which maps the file, and the Delete waits
/// for neither: it says so (manage.speakers_busy), as a model's Delete
/// does while it transcribes. The names already found are the transcripts'
/// own and stay.
fn delete_diarizer(state: &AppState, d: model::Diarizer, part: bool) -> Result<(), Problem> {
    let dir = data_dir()?.join("models");
    let cant = |why: String| Problem::new("manage.cant_delete").detail(why);
    if part {
        if let Some(j) = state.download.lock().unwrap().as_ref() {
            if j.name() == d.name && j.alive() {
                // its thread deletes what it had, and says so
                j.ctl.cancel.store(true, Ordering::Relaxed);
                return Ok(());
            }
        }
        return model::delete_speakers(&dir, true).map_err(cant);
    }
    // held until the files are gone, so that nothing loads them meanwhile
    let (Ok(mut slot), Ok(mut heard)) = (state.diarizer.try_lock(), state.embedder.try_lock())
    else {
        return Err(Problem::new("manage.speakers_busy"));
    };
    (*slot, *heard) = (None, None);
    model::delete_speakers(&dir, false).map_err(cant)
}

/// A .pkf already on this computer, checked by loading it.
#[tauri::command]
async fn use_model_file(app: AppHandle, state: State<'_, AppState>) -> Result<bool, Problem> {
    let Some(file) = file_dialog(&app)
        .add_filter(t("dialog.model_files"), &["pkf"])
        .blocking_pick_file()
    else {
        return Ok(false);
    };
    use_file(&state, &file.into_path().map_err(|e| e.to_string())?)?;
    Ok(true)
}

/// A .pkf opened from outside the window, double-clicked or given on the
/// command line, as Open a model file uses one: its name, to say so.
#[tauri::command]
async fn open_model(state: State<'_, AppState>, path: String) -> Result<String, Problem> {
    let path = PathBuf::from(path);
    use_file(&state, &path)?;
    Ok(path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default())
}

/// path the model in use once the engine has loaded it (model::choose_file):
/// one the engine cannot load leaves the one in use as it was.
fn use_file(state: &AppState, path: &Path) -> Result<(), Problem> {
    {
        let mut slot = state.engine.lock().unwrap();
        ensure_engine(&mut slot, &data_dir()?, path)
            .map_err(|why| Problem::new(model::trouble(&why)).detail(why))?;
    }
    let data = data_dir()?;
    model::choose_file(&data, path)?;
    piquito_app::scoped::keep(&piquito_app::scoped::model(&data), path);
    Ok(())
}

/// Of these paths, the files that are there: the window queues no others.
/// A drop or the command line can name one that is not; Windows' Open
/// dialog refuses a typed name of nothing itself (the Windows test,
/// 2026-10-21), though rfd 0.16 sets only FOS_ALLOWMULTISELECT. Each by
/// its long name (long_name), which a drop past MAX_PATH does not give.
#[tauri::command]
fn existing(paths: Vec<String>) -> Vec<String> {
    paths
        .into_iter()
        .filter(|p| Path::new(p).is_file())
        .map(long_name)
        .collect()
}

/// A path by its long name. Past MAX_PATH, Explorer hands over a file it
/// drops (CF_HDROP) or opens with the app (its command line) by the 8.3
/// alias, C:\...\LONG-P~1\DEEP-F~1.M4A, both held to MAX_PATH; the Add
/// files dialog gives the same file at its 418 characters (the 9950X,
/// rc.7). By the alias, the window showed DEEP-F~1.M4A, Save beside wrote
/// DEEP-F~1.txt, and the file dropped and the file picked were two rows of
/// Recent. GetLongPathNameW expands it, at any length through the verbatim
/// form, which is taken off again; a path with no ~ is left as it came,
/// and one that cannot be expanded too.
#[cfg(windows)]
fn long_name(p: String) -> String {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetLongPathNameW(short: *const u16, long: *mut u16, n: u32) -> u32;
    }
    if !p.contains('~') {
        return p;
    }
    let verbatim = if p.starts_with(r"\\?\") {
        p.clone()
    } else if let Some(unc) = p.strip_prefix(r"\\") {
        format!(r"\\?\UNC\{unc}")
    } else {
        format!(r"\\?\{p}")
    };
    let w: Vec<u16> = verbatim.encode_utf16().chain(Some(0)).collect();
    let n = unsafe { GetLongPathNameW(w.as_ptr(), std::ptr::null_mut(), 0) };
    if n == 0 {
        return p;
    }
    let mut out = vec![0u16; n as usize];
    let got = unsafe { GetLongPathNameW(w.as_ptr(), out.as_mut_ptr(), n) };
    if got == 0 || got >= n {
        return p;
    }
    let long = String::from_utf16_lossy(&out[..got as usize]);
    if p.starts_with(r"\\?\") {
        long
    } else if let Some(unc) = long.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{unc}")
    } else {
        long.strip_prefix(r"\\?\")
            .map(str::to_string)
            .unwrap_or(long)
    }
}

#[cfg(not(windows))]
fn long_name(p: String) -> String {
    p
}

/// Files named on the command line (`piquito a.mp4 b.mp3`, or a .pkf
/// Explorer opens with it), to queue or use at start, and any the system
/// handed over before the page was there (hand_over). From here on they go
/// to the page as they come.
#[tauri::command]
fn initial_files(state: State<'_, AppState>) -> Vec<String> {
    // a name that is not Unicode is left out: the window's IPC cannot carry
    // it (a lone surrogate), and env::args would panic on it
    let mut files = files_in(
        std::env::args_os()
            .skip(1)
            .filter_map(|a| a.into_string().ok()),
        Path::new(""),
    );
    let mut opened = state.opened.lock().unwrap();
    files.append(&mut opened);
    state.page_ready.store(true, Ordering::Release);
    files
}

/// The files among a program's arguments, whole paths, relative to cwd.
/// Made whole as written (std::path::absolute): fs::canonicalize's begin
/// \\?\ on Windows, which the window would show (the Windows test,
/// 2026-10-23); and by their long names, which Explorer's Open with past
/// MAX_PATH does not give (long_name).
fn files_in(args: impl Iterator<Item = String>, cwd: &Path) -> Vec<String> {
    args.filter(|a| !a.starts_with('-'))
        .map(|a| cwd.join(a))
        .filter(|p| p.is_file())
        .map(|p| {
            long_name(
                std::path::absolute(&p)
                    .unwrap_or(p)
                    .to_string_lossy()
                    .into_owned(),
            )
        })
        .collect()
}

/// Files the system hands the app while it runs: macOS's open events, and
/// on Windows and Linux a second start's arguments (the single-instance
/// plugin's), its window brought forward. To the page if it is there, else
/// kept for it (initial_files).
fn hand_over(app: &AppHandle, files: Vec<String>) {
    let state = app.state::<AppState>();
    let mut opened = state.opened.lock().unwrap();
    if !state.page_ready.load(Ordering::Acquire) {
        opened.extend(files);
        return;
    }
    if !files.is_empty() {
        let _ = app.emit("open", files);
    }
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

#[tauri::command]
async fn pick_files(app: AppHandle) -> Result<Vec<String>, Problem> {
    let files = file_dialog(&app)
        .add_filter(t("dialog.media_files"), decode::MEDIA)
        .blocking_pick_files();
    Ok(files
        .unwrap_or_default()
        .into_iter()
        .filter_map(|f| f.into_path().ok())
        .map(|p| p.to_string_lossy().into_owned())
        .collect())
}

/// How a transcription goes. Each event carries what is new: the outline
/// and the audio once read, the segments as each chunk finishes.
#[derive(Clone, Serialize, Default)]
struct JobEvent {
    id: u32,
    /// "reading", "loading", "transcribing", "done", "stopped" or "error";
    /// or "rechecking", which leaves the step as it was: the speakers heard
    /// again as a voice is held, the transcription waiting until the next
    /// "transcribing"
    step: &'static str,
    /// Of the audio, how much is transcribed: 0 to 1.
    done: f64,
    /// Seconds left, as far as can be told; -1 until it can be.
    eta: f64,
    duration: f64,
    segments: Vec<transcribe::Segment>,
    peaks: Vec<u8>,
    /// The audio as the engine heard it, to play.
    audio: Option<String>,
    /// A video's frame rate, 0 for audio: for times in frames.
    fps: f64,
    /// Once it is done: the passages where the model likely failed.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    marks: Vec<transcribe::Mark>,
    /// Once it is done: its words' language ("" where it can't be told),
    /// and the earlier versions kept (Again's keep).
    #[serde(skip_serializing_if = "String::is_empty")]
    language: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    earlier: Vec<recent::Shown>,
    /// Once it is done: the transcript as it ended, which the window shows
    /// in place of the sentences that came as it went. A run with speakers
    /// is made again at the end from the held run's rows as they ended
    /// (transcribe::run_with), so its speakers may differ from those the
    /// sentences came with: a voice held later, "other" (PKT-49).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    whole: Vec<transcribe::Segment>,
    /// With the outline: whether the run finds the speakers too, as the
    /// switch was on and the diarizer downloaded, so that the strip keeps
    /// the speaker bar's place from the start.
    speakers: bool,
    took: f64,
    /// Of that, the seconds transcribing it; while it goes, those so far.
    transcribed: f64,
    model: String,
    /// Its place on the recent list.
    recent: Option<String>,
    /// With speakers, once it is done: each speaker's stretches of speech,
    /// for the speaker bar; the segments say whose each is as they come.
    stretches: Vec<transcribe::Stretch>,
    /// And the names the file's speakers were given by hand in its
    /// transcript of before (voices::carry).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    names: Vec<String>,
    /// And the diarizer that found them, its model's name, for the JSON.
    diarizer: String,
    /// What made it, once it is done, for the JSON (format::Made).
    #[serde(skip_serializing_if = "Option::is_none")]
    made: Option<format::Made>,
    /// An error: what happened.
    problem: Option<Problem>,
}

/// Transcribe again's choices (the window's dialog): the catalog model to
/// run, for this run alone, the app's own staying as it was; the language
/// its words are in, where the person chose one the model takes; and
/// whether the file's transcript now is kept, as an earlier version of the
/// new one.
#[derive(Deserialize, Default)]
struct Again {
    model: String,
    language: Option<String>,
    keep: bool,
    /// whether the transcript run again shows speakers, which this run then
    /// finds or not whatever the ready screen's switch says (app.js, redoGo)
    speakers: Option<bool>,
    /// whether it is written clean, the dialog's Transcript switch, whatever
    /// the model menu's says (Prefs::clean)
    clean: Option<bool>,
}

#[tauri::command]
async fn transcribe(
    app: AppHandle,
    id: u32,
    path: String,
    again: Option<Again>,
) -> Result<(), Problem> {
    tauri::async_runtime::spawn_blocking(move || {
        job(&app, id, Path::new(&path), again.unwrap_or_default())
    })
    .await
    .map_err(|e| Problem::from(e.to_string()))
}

fn job(app: &AppHandle, id: u32, path: &Path, again_with: Again) {
    // the computer awake from the file's reading to its transcript's end,
    // let go on this thread when the job returns (awake.rs)
    let _awake = awake::awake("Piquito is transcribing");
    let state = app.state::<AppState>();
    let send = |ev: JobEvent| {
        let _ = app.emit("job", JobEvent { id, ..ev });
    };
    let fail = |p: Problem| {
        send(JobEvent {
            step: "error",
            problem: Some(p),
            ..Default::default()
        })
    };
    // the engine's own words for why it stopped: memory has words of its own
    let trouble = |key: &'static str, why: String| {
        Problem::new(if why.contains("memory") {
            "problem.memory"
        } else {
            key
        })
        .detail(why)
    };
    // a Stop meant for this file's last run, which failed before it looked
    let _ = state
        .stop
        .compare_exchange(id, 0, Ordering::Relaxed, Ordering::Relaxed);
    let t0 = Instant::now();
    send(JobEvent {
        step: "reading",
        eta: -1.0,
        ..Default::default()
    });
    let fps = fps_of(path);
    let key = recent::new_id();
    let data = match data_dir() {
        Ok(d) => d,
        Err(why) => return fail(Problem::from(why)),
    };
    let settings = model::load_settings(&data);
    let chosen = match again_with.model.as_str() {
        "" => model::usable(&data, &settings),
        name => model::entry(name).and_then(|e| model::file_of(&data.join("models"), e)),
    };
    let Some(mut model_path) = chosen else {
        return fail(Problem::new("transcribe.no_model"));
    };
    // the models here that take a language's recordings from the one in use,
    // each by how the recording begins (transcribe::Opening); none where the
    // person chose this run's model or said its language
    let mut others = match (again_with.model.as_str(), &again_with.language) {
        ("", None) => model::others(&data, &settings, &model_path),
        _ => Vec::new(),
    };
    // who said what too, with the switch on (or, run again, as the
    // transcript had them) and the diarizer downloaded
    let diarizer = match again_with.speakers.unwrap_or(settings.prefs.speakers) {
        true => model::diarizer_file(&data).filter(|_| model::speakers_here(&data)),
        false => None,
    };
    let _using = Using::new(&state.transcribing, &model_path);
    let mut slot = state.engine.lock().unwrap();
    // the diarizer only with speakers: a transcription without them leaves
    // it to a find, and to Manage models' Delete of its model
    let mut dslot = diarizer.as_ref().map(|_| state.diarizer.lock().unwrap());
    // the recording transcribed as it is read (PKT-41), as the phones'
    // are: the reader on a thread of its own fills x while the model loads
    // and the transcription reads x as it fills (transcribe::run_growing);
    // a Stop cancels x, which ends both. Where the reader hands on nothing
    // as it goes (Windows, Linux), it reads the whole file meanwhile, as
    // the model loads (decode::decode_into).
    let mut again = false;
    let (x, (r, decoded, transcribed, name, on_npu, heard_by, stretches, loaded, made)) = loop {
        let loading = slot.as_ref().map(|e| e.path != model_path).unwrap_or(true)
            || dslot
                .as_ref()
                .is_some_and(|d| d.as_ref().map(|d| d.path.as_path()) != diarizer.as_deref());
        let mut opening = transcribe::Opening::of(others.iter().map(|(l, _)| *l));
        let x = engine::Growing::new();
        let stopped = || {
            let s = state.stop.load(Ordering::Relaxed) == id;
            if s {
                x.cancel();
            }
            s
        };
        let got = std::thread::scope(|sc| {
            let decoder = sc.spawn(|| {
                #[cfg(target_os = "macos")]
                if again {
                    return decode::decode_into_ffmpeg(path, &x);
                }
                decode::decode_into(path, &x)
            });
            let ended = |r| {
                // the reader ends x whatever happens, so this returns
                let d = decoder.join().unwrap_or(Err(decode::DecodeError::Stopped));
                (r, d)
            };
            send(JobEvent {
                step: if loading { "loading" } else { "transcribing" },
                eta: -1.0,
                fps,
                speakers: diarizer.is_some(),
                ..Default::default()
            });
            // the display on while a Snapdragon's NPU loads, checks and runs
            // the encoder (Awake::display)
            _awake.display(model::encoder_of(&data, &model_path).is_some());
            let Engine {
                model, asr, neural, ..
            } = match ensure_engine(&mut slot, &data, &model_path) {
                Ok(e) => e,
                Err(why) => {
                    x.cancel();
                    let (r, d) = ended(Err(why.to_string()));
                    return (
                        r,
                        d,
                        0.0,
                        String::new(),
                        false,
                        String::new(),
                        Vec::new(),
                        false,
                        None,
                    );
                }
            };
            _awake.display(*neural);
            // the language a person chose, or the model's own hearing; and
            // clean or verbatim, for a model that writes both
            asr.set_ask(
                model,
                again_with.language.as_deref(),
                again_with.clean.unwrap_or(settings.prefs.clean),
            );
            // what makes the transcript, which the JSON names: the engine,
            // the models and what they are asked
            let mut made = format::Made::of(model, asr);
            // the diarizer's model's name, which the JSON names
            let mut heard_by = String::new();
            let mut speakers = match (&diarizer, dslot.as_mut()) {
                (Some(p), Some(d)) => match ensure_diarizer(d, p) {
                    Ok(Diarizer { diar, model, .. }) => {
                        heard_by = model.name();
                        made.diarizer = Some(format::Named::of(model));
                        Some(
                            transcribe::Speakers::new(model, diar)
                                .off_when(|| state.quiet.load(Ordering::Relaxed) == id)
                                // the transcription waits while a voice is
                                // held and the speakers heard again: said
                                .on_recheck(|_, _| {
                                    send(JobEvent {
                                        step: "rechecking",
                                        ..Default::default()
                                    })
                                }),
                        )
                    }
                    Err(why) => {
                        x.cancel();
                        let (r, d) = ended(Err(why));
                        return (
                            r,
                            d,
                            0.0,
                            String::new(),
                            false,
                            String::new(),
                            Vec::new(),
                            false,
                            None,
                        );
                    }
                },
                _ => None,
            };
            let t1 = Instant::now();
            // the waveform as the reader passes it, over the length it
            // gives until the end, said with each chunk
            let mut rising: Option<audio::Rising> = None;
            let r = transcribe::run_growing(
                model,
                asr,
                &x,
                opening.as_mut(),
                speakers.as_mut(),
                |done, segs| {
                    // the pace so far, the model's loading left out
                    let spent = t1.elapsed().as_secs_f64();
                    let eta = if done < 1.0 {
                        spent / done * (1.0 - done)
                    } else {
                        0.0
                    };
                    let estimate = x.estimate();
                    let w =
                        rising.get_or_insert_with(|| audio::Rising::new(estimate, audio::PEAKS));
                    if let Ok(new) = x.slice(w.seen(), x.len()) {
                        w.add(&new);
                    }
                    send(JobEvent {
                        step: "transcribing",
                        done,
                        eta,
                        duration: estimate as f64 / decode::RATE as f64,
                        peaks: w.peaks(),
                        transcribed: spent,
                        segments: segs.to_vec(),
                        ..Default::default()
                    });
                },
                stopped,
            );
            let transcribed = t1.elapsed().as_secs_f64();
            if r.is_err() || opening.as_ref().is_some_and(|o| o.other.is_some()) {
                x.cancel();
            }
            let (r, d) = ended(r);
            // the diarizer, where it heard the whole recording: not where
            // the switch went off before the end
            if !speakers.as_ref().is_some_and(|s| s.heard) {
                heard_by = String::new();
                made.diarizer = None;
            }
            let stretches = speakers.map(|s| s.stretches).unwrap_or_default();
            if !*neural && matches!(r, Ok((_, _, true))) && asr.gpu().0 {
                model::ran_on_gpu(&data, &model_path);
            }
            (
                r,
                d,
                transcribed,
                model.name(),
                *neural,
                heard_by,
                stretches,
                true,
                Some(made),
            )
        });
        // AVFoundation stopped part way through a file ffmpeg reads further
        // (decode::partial): the job again, from the start, with ffmpeg's
        // reading, the window told to forget what it showed ("reading")
        if !again && matches!(&got.1, Err(e) if decode::partial(e)) {
            again = true;
            send(JobEvent {
                step: "reading",
                eta: -1.0,
                ..Default::default()
            });
            continue;
        }
        // in a language another model here transcribes: the job again, from
        // the start, with that one, which no other takes it from; or, where
        // it was deleted since the run began, with the one in use after all
        // (Android's TranscribeService)
        let theirs = opening
            .and_then(|o| o.other)
            .and_then(|l| others.iter().position(|(m, _)| *m == l));
        if let Some(i) = theirs {
            let its = others.swap_remove(i).1;
            others.clear();
            if its.is_file() {
                model_path = its;
                *state.transcribing.lock().unwrap() = Some(model_path.clone());
            }
            continue;
        }
        break (x, got);
    };
    drop(dslot);
    drop(slot);
    // the reader's trouble before the transcription's: a recording that
    // could not be read is said as one; a Stop while it read is a stop
    match decoded {
        Ok(()) | Err(decode::DecodeError::Stopped) => {}
        Err(e) => return fail(e.problem()),
    }
    if !loaded {
        if let Err(why) = r {
            return fail(trouble("transcribe.cant_load_model", why));
        }
    }
    // stopped before the reader's end: the length it gave, and the
    // waveform as far as it got
    let length = x.estimate();
    let whole = x.ended();
    let x = x.into_vec();
    let duration = length as f64 / decode::RATE as f64;
    let peaks = match whole {
        true => audio::peaks(&x, audio::PEAKS),
        false => {
            let mut w = audio::Rising::new(length, audio::PEAKS);
            w.add(&x);
            w.peaks()
        }
    };
    // the audio as the engine heard it, to play, once all of it is here: the
    // window plays a transcript once it is done
    let audio = audio_dir(app)
        .ok()
        .and_then(|d| audio::save(&d, &key, &x, decode::RATE as u32).ok())
        .map(|p| p.to_string_lossy().into_owned());
    handed(&key);
    // and kept, read to its end, as LSC1 (heard_dir), off this thread: an
    // hour is about 3 s on the M4 Pro (audio::to_kept's measure), which the
    // transcript's end need not wait for
    if whole {
        if let Ok(heard) = heard_dir(app) {
            let (key, src, x) = (key.clone(), source_of(path), x.clone());
            std::thread::spawn(move || audiocache::save(&heard, &key, &src, &x));
        }
    }
    send(JobEvent {
        step: "transcribing",
        done: if whole { 1.0 } else { 0.0 },
        duration,
        peaks: peaks.clone(),
        audio,
        fps,
        transcribed,
        ..Default::default()
    });
    if on_npu && matches!(r, Ok((_, _, true))) {
        model::ran_on_npu(&data, &model_path);
    }
    let _ = state
        .stop
        .compare_exchange(id, 0, Ordering::Relaxed, Ordering::Relaxed);
    let _ = state
        .quiet
        .compare_exchange(id, 0, Ordering::Relaxed, Ordering::Relaxed);
    match r {
        Ok((segments, marks, true)) => {
            let took = t0.elapsed().as_secs_f64();
            let (size, modified) = recent::stamp(path);
            let item = recent::Item {
                id: key.clone(),
                path: path.to_path_buf(),
                name: path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                duration,
                finished: recent::now(),
                took,
                transcribed,
                model: name.clone(),
                fps,
                size,
                modified,
            };
            // the names the file's speakers were given in its transcript of
            // before, which this one takes the place of (voices::carry)
            let (mut segments, mut stretches) = (segments, stretches);
            let old = recent::list(&data)
                .into_iter()
                .find(|i| i.path == path)
                .and_then(|i| recent::load(&data, &i.id).ok());
            let names = old
                .as_ref()
                .map(|old| voices::carry(&data, old, &key, &mut segments, &mut stretches))
                .unwrap_or_default();
            let language = transcribe::language_of(&name, &segments).unwrap_or_default();
            let mut t = recent::Transcript {
                item,
                peaks,
                segments: segments.clone(),
                names: names.clone(),
                stretches: stretches.clone(),
                diarizer: heard_by.clone(),
                hidden: false,
                marks: marks.clone(),
                language: language.clone(),
                made: made.clone(),
                versions: Vec::new(),
                passages: Vec::new(),
            };
            // Transcribe again's: the one before kept, where it is of the
            // file as it is now, whose times it shares
            if let Some(old) = old
                .as_ref()
                .filter(|o| again_with.keep && !o.item.changed(size, modified))
            {
                t.keep(old);
            }
            let earlier = t.shown();
            let kept = recent::add(&data, &t);
            if kept.is_ok() {
                piquito_app::scoped::keep(&piquito_app::scoped::recording(&data, &key), path);
            }
            if kept.is_ok() && whole {
                hear_voices(app, &key, &x, &stretches);
            }
            if let (Ok(gone), Ok(dir), Ok(heard)) = (&kept, audio_dir(app), heard_dir(app)) {
                for g in gone {
                    let _ = fs::remove_file(audio::wav_in(&dir, g));
                    audiocache::remove(&heard, g);
                }
                audio::cap(
                    &dir,
                    &recent::list(&data)
                        .into_iter()
                        .map(|i| i.id)
                        .collect::<Vec<_>>(),
                );
            }
            send(JobEvent {
                step: "done",
                done: 1.0,
                whole: segments,
                duration,
                took,
                transcribed,
                model: name,
                recent: kept.ok().map(|_| key),
                stretches,
                names,
                diarizer: heard_by,
                marks,
                language,
                earlier,
                made,
                ..Default::default()
            });
        }
        Ok((_, _, false)) => send(JobEvent {
            step: "stopped",
            duration,
            ..Default::default()
        }),
        Err(why) => fail(trouble("transcribe.failed", why)),
    }
}

/// Stop a transcription after the chunk it is on.
#[tauri::command]
fn stop(state: State<'_, AppState>, id: u32) {
    state.stop.store(id, Ordering::Relaxed);
}

/// The Speakers switch turned off while a transcription runs: from the
/// chunk after the one it is on, it finds no speakers, and its transcript
/// has none (one who knows a recording has one voice
/// can have it go at the transcription's own speed).
#[tauri::command]
fn quiet(state: State<'_, AppState>, id: u32) {
    state.quiet.store(id, Ordering::Relaxed);
}

#[tauri::command]
fn recent_list() -> Result<Vec<recent::Item>, Problem> {
    Ok(recent::list(&data_dir()?))
}

#[derive(Serialize)]
struct Opened {
    #[serde(flatten)]
    transcript: recent::Transcript,
    /// Its audio, if the cache still has it.
    audio: Option<String>,
    /// Its speakers whose names were proposed (voices.rs), for "Not".
    proposed: Vec<u32>,
    /// Its earlier versions, to switch to (use_version): the window has
    /// their models and times, not their words.
    earlier: Vec<recent::Shown>,
}

impl Opened {
    fn of(app: &AppHandle, data: &Path, id: &str, mut transcript: recent::Transcript) -> Opened {
        let earlier = transcript.shown();
        transcript.versions = Vec::new();
        Opened {
            transcript,
            audio: wav_there(app, id).map(|p| p.to_string_lossy().into_owned()),
            proposed: voices::proposed(data, id),
            earlier,
        }
    }
}

#[tauri::command]
fn open_recent(app: AppHandle, id: String) -> Result<Opened, Problem> {
    let data = data_dir()?;
    let transcript = recent::load(&data, &id)?;
    Ok(Opened::of(&app, &data, &id, transcript))
}

/// A transcript's earlier version n shown in its place (Transcribe again's
/// "you can switch back"), what it showed kept where n was; the transcript
/// as open_recent gives it.
#[tauri::command]
fn use_version(app: AppHandle, id: String, n: usize) -> Result<Opened, Problem> {
    let data = data_dir()?;
    let transcript = recent::use_version(&data, &id, n)?;
    Ok(Opened::of(&app, &data, &id, transcript))
}

/// Transcribe again for a passage (the dialog's "This passage"): the
/// transcript id's words from start to end, a mark's, heard again by the
/// catalog model named, in the language given where the person chose one;
/// the rest of the transcript as it was, what it was kept as an earlier
/// version.
#[derive(Deserialize)]
struct Rehear {
    id: String,
    start: f64,
    end: f64,
    model: String,
    language: Option<String>,
}

#[tauri::command]
async fn transcribe_passage(app: AppHandle, passage: Rehear) -> Result<Opened, Problem> {
    tauri::async_runtime::spawn_blocking(move || rehear(&app, passage))
        .await
        .map_err(|e| Problem::from(e.to_string()))?
}

fn rehear(app: &AppHandle, p: Rehear) -> Result<Opened, Problem> {
    let _awake = awake::awake("Piquito is transcribing");
    let state = app.state::<AppState>();
    let data = data_dir()?;
    let mut t = recent::load(&data, &p.id)?;
    let model_path = model::entry(&p.model)
        .and_then(|e| model::file_of(&data.join("models"), e))
        .ok_or_else(|| Problem::new("transcribe.no_model"))?;
    // the recording as the engine heard it, or the file again if the cache let it go
    let x = match audiocache::load_any(&heard_dir(app)?, &p.id) {
        Some(x) => x,
        None => {
            let wav = audio::wav_in(&audio_dir(app)?, &p.id);
            decode::decode(if wav.is_file() { &wav } else { &t.item.path })
                .map_err(|e| e.problem())?
        }
    };
    let _using = Using::new(&state.transcribing, &model_path);
    let mut slot = state.engine.lock().unwrap();
    // the display on while a Snapdragon's NPU loads, checks and runs the
    // encoder (Awake::display)
    _awake.display(model::encoder_of(&data, &model_path).is_some());
    let Engine {
        model, asr, neural, ..
    } = ensure_engine(&mut slot, &data, &model_path)
        .map_err(|why| Problem::new("transcribe.cant_load_model").detail(why))?;
    _awake.display(*neural);
    // a passage in the transcript's own style, which the rest is in
    asr.set_ask(model, p.language.as_deref(), t.clean());
    recent::hear_again(model, asr, &x, &mut t, p.start, p.end).map_err(Problem::from)?;
    drop(slot);
    recent::put(&data, &t)?;
    Ok(Opened::of(app, &data, &p.id, t))
}

/// Where the window's player gets a cached transcript's audio on Linux: the
/// app's own server on 127.0.0.1, since WebKitGTK's player can't read media
/// by the asset protocol (serve.rs). Only a WAV in the audio cache, and none
/// while GStreamer lacks what the player needs (gstreamer_missing).
#[cfg(target_os = "linux")]
#[tauri::command]
fn audio_url(app: AppHandle, state: State<'_, AppState>, path: String) -> Result<String, Problem> {
    let p = PathBuf::from(&path);
    let dir = audio_dir(&app)?;
    if p.parent() != Some(dir.as_path()) || p.extension().is_none_or(|e| e != "wav") {
        return Err(Problem::new("play.cant"));
    }
    let missing = gstreamer_missing();
    if !missing.is_empty() {
        return Err(Problem::new("play.no_gstreamer").with("what", missing.join(", ")));
    }
    let mut serve = state.serve.lock().unwrap();
    if serve.is_none() {
        let s = piquito_app::serve::Server::start();
        *serve = Some(s.map_err(|e| Problem::new("play.cant").detail(e))?);
    }
    Ok(serve.as_ref().unwrap().url(&p))
}

/// The GStreamer elements WebKitGTK's player needs for the cached WAV that
/// this system lacks, asked of GStreamer itself, once. Arch leaves its
/// plugins optional, and the window hung when its player was handed a
/// transcript's audio without them (the Omarchy VM, 2026-10-25: "GStreamer
/// element autoaudiosink not found"); the play button says what's missing
/// instead. libgstreamer is opened here, not linked: WebKitGTK brings it,
/// and its absence is one more thing to say. On a Pi 5 with the base
/// plugins alone this gives wavparse and autoaudiosink, the good plugins'.
#[cfg(target_os = "linux")]
fn gstreamer_missing() -> &'static [&'static str] {
    use std::ffi::{c_char, c_int, c_void, CStr};
    use std::ptr::null_mut;
    use std::sync::OnceLock;
    static MISSING: OnceLock<Vec<&'static str>> = OnceLock::new();
    const NEEDS: [&CStr; 5] = [
        c"playbin",
        c"wavparse",
        c"autoaudiosink",
        c"audioconvert",
        c"audioresample",
    ];
    extern "C" {
        fn dlopen(name: *const c_char, flags: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
    }
    const RTLD_NOW: c_int = 2;
    MISSING.get_or_init(|| unsafe {
        let gst = dlopen(c"libgstreamer-1.0.so.0".as_ptr(), RTLD_NOW);
        let sym = |name: &CStr| match gst.is_null() {
            true => null_mut(),
            false => dlsym(gst, name.as_ptr()),
        };
        let (init, find, unref) = (
            sym(c"gst_init_check"),
            sym(c"gst_element_factory_find"),
            sym(c"gst_object_unref"),
        );
        if init.is_null() || find.is_null() || unref.is_null() {
            return vec!["GStreamer"];
        }
        let init: extern "C" fn(*mut c_int, *mut c_void, *mut c_void) -> c_int =
            std::mem::transmute(init);
        let find: extern "C" fn(*const c_char) -> *mut c_void = std::mem::transmute(find);
        let unref: extern "C" fn(*mut c_void) = std::mem::transmute(unref);
        if init(null_mut(), null_mut(), null_mut()) == 0 {
            return vec!["GStreamer"];
        }
        NEEDS
            .iter()
            .filter(|name| {
                let factory = find(name.as_ptr());
                if !factory.is_null() {
                    unref(factory);
                }
                factory.is_null()
            })
            .map(|name| name.to_str().unwrap_or("?"))
            .collect()
    })
}

/// Whether a recent transcript's original is where it was: Transcribe
/// again of the whole recording reads it (job), where its passages and its
/// playing have the audio kept, so the window asks before it lets the
/// transcript open go for a run that would fail. In the Mac App Store's
/// sandbox the file can be seen at all only through its bookmark, opened
/// at start (scoped.rs) and here again in case it was not: without it, a
/// recording that is there would be said to be gone.
#[tauri::command]
fn original_here(id: String) -> Result<bool, Problem> {
    let data = data_dir()?;
    piquito_app::scoped::open(&piquito_app::scoped::recording(&data, &id));
    Ok(recent::load(&data, &id)?.item.path.is_file())
}

/// A recent transcript's audio, read again from its original once the cache
/// has let it go.
#[tauri::command]
async fn reload_audio(app: AppHandle, id: String) -> Result<String, Problem> {
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(p) = wav_there(&app, &id).or_else(|| wav_from_kept(&app, &id)) {
            return Ok(p.to_string_lossy().into_owned());
        }
        let t = recent::load(&data_dir()?, &id)?;
        if !t.item.path.is_file() {
            return Err(Problem::new("play.moved"));
        }
        let x = decode::decode(&t.item.path).map_err(|e| e.problem())?;
        // 0.1 s: two of the encoder's frames; a file edited since is longer or shorter by more
        if (x.len() as f64 / decode::RATE as f64 - t.item.duration).abs() > 0.1 {
            return Err(Problem::new("play.changed"));
        }
        let p = audio::save(&audio_dir(&app)?, &id, &x, decode::RATE as u32)
            .map_err(|e| e.to_string())?;
        handed(&id);
        let _ = audiocache::save(&heard_dir(&app)?, &id, &source_of(&t.item.path), &x);
        Ok(p.to_string_lossy().into_owned())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Empty the recent list, once the user says so: the window asks (app.js,
/// askClear), since the system's dialog can't make Cancel its default.
#[tauri::command]
fn clear_recent(app: AppHandle, state: State<'_, AppState>) -> Result<(), Problem> {
    // those whose Undo was offered go with the rest
    state.parting.lock().unwrap().clear();
    let data = data_dir()?;
    let dir = audio_dir(&app)?;
    let heard = heard_dir(&app)?;
    for i in recent::list(&data) {
        let _ = fs::remove_file(audio::wav_in(&dir, &i.id));
        audiocache::remove(&heard, &i.id);
    }
    recent::clear(&data);
    voices::prune(&data);
    Ok(())
}

use format::{free_path, stem_of};

#[derive(Serialize)]
struct Saved {
    path: String,
    /// Beside the original, as asked; false when the dialog chose.
    beside: bool,
}

/// A transcript saved as the original's name with ext: beside the original
/// when next_to (unless its folder cannot be written), else where the
/// dialog says. None if the dialog was cancelled.
#[tauri::command]
async fn save_text(
    app: AppHandle,
    original: String,
    ext: String,
    text: String,
    next_to: bool,
) -> Result<Option<Saved>, Problem> {
    let original = Path::new(&original);
    let stem = stem_of(original);
    if next_to {
        if let Some(dir) = original.parent() {
            let p = free_path(dir, &stem, &ext);
            // a folder it cannot write to, such as a disc's, asks instead
            if fs::write(&p, &text).is_ok() {
                return Ok(Some(Saved {
                    path: p.to_string_lossy().into_owned(),
                    beside: true,
                }));
            }
        }
    }
    let kind = t(match ext.as_str() {
        "srt" | "vtt" => "dialog.subtitles",
        "md" => "dialog.markdown",
        "json" => "dialog.json",
        _ => "dialog.text",
    });
    let mut dialog = file_dialog(&app)
        .set_file_name(format!("{stem}.{ext}"))
        .add_filter(kind, &[ext.as_str()]);
    if let Some(dir) = original.parent().filter(|d| d.is_dir()) {
        dialog = dialog.set_directory(dir);
    }
    let Some(file) = dialog.blocking_save_file() else {
        return Ok(None);
    };
    let path = file.into_path().map_err(|e| e.to_string())?;
    fs::write(&path, text).map_err(|e| {
        Problem::new("save.failed")
            .with("name", stem_of(&path))
            .detail(e)
    })?;
    Ok(Some(Saved {
        path: path.to_string_lossy().into_owned(),
        beside: false,
    }))
}

#[derive(Deserialize)]
struct Export {
    original: String,
    ext: String,
    text: String,
}

/// Transcripts saved by their originals' names: each beside its original, or
/// all into dir when there is one. The paths written.
#[tauri::command]
async fn save_many(dir: Option<String>, files: Vec<Export>) -> Result<Vec<String>, Problem> {
    let mut written = Vec::new();
    for f in files {
        let original = Path::new(&f.original);
        let d = match &dir {
            Some(d) => PathBuf::from(d),
            None => original.parent().map(Path::to_path_buf).unwrap_or_default(),
        };
        let p = free_path(&d, &stem_of(original), &f.ext);
        let name = p
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        fs::write(&p, &f.text)
            .map_err(|e| Problem::new("save.failed").with("name", name).detail(e))?;
        written.push(p.to_string_lossy().into_owned());
    }
    Ok(written)
}

#[tauri::command]
async fn pick_folder(app: AppHandle) -> Result<Option<String>, Problem> {
    let Some(dir) = file_dialog(&app).blocking_pick_folder() else {
        return Ok(None);
    };
    Ok(Some(
        dir.into_path()
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .into_owned(),
    ))
}

/// One transcript off the recent list, with its audio in the cache; the
/// file it was made from is not touched. `later`, while the window offers
/// its Undo: only noted, to be deleted as the app quits if the window has
/// not asked again by then, or taken back (keep_recent). Quit within those
/// seconds, it had come back on the list the next time.
#[tauri::command]
fn forget_recent(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    later: Option<bool>,
) -> Result<(), Problem> {
    let mut parting = state.parting.lock().unwrap();
    parting.retain(|p| p != &id);
    if later == Some(true) {
        parting.push(id);
        return Ok(());
    }
    drop(parting);
    forget(&app, &id)
}

/// A transcript off the recent list kept after all: its Undo.
#[tauri::command]
fn keep_recent(state: State<'_, AppState>, id: String) {
    state.parting.lock().unwrap().retain(|p| p != &id);
}

fn forget(app: &AppHandle, id: &str) -> Result<(), Problem> {
    let data = data_dir()?;
    recent::remove(&data, id)?;
    if let Ok(dir) = audio_dir(app) {
        let _ = fs::remove_file(audio::wav_in(&dir, id));
    }
    if let Ok(heard) = heard_dir(app) {
        audiocache::remove(&heard, id);
    }
    voices::prune(&data);
    Ok(())
}

/// A transcript's speakers as Who's speaking or a rename left them, kept on
/// the recent list: its sentences with their speakers (a cut one may have
/// joined again), the names, the bar's stretches.
#[tauri::command]
fn set_speakers(
    app: AppHandle,
    id: String,
    segments: Vec<transcribe::Segment>,
    names: Vec<String>,
    stretches: Vec<transcribe::Stretch>,
    hidden: bool,
) -> Result<(), Problem> {
    let data = data_dir()?;
    let old = recent::load(&data, &id)?.names;
    let new = names.clone();
    recent::set_speakers(&data, &id, segments, names, stretches, hidden)?;
    // a speaker named: saved as that person, and the people recognized
    // wherever else they speak
    if old != new {
        for r in voices::renamed_by_hand(&data, &id, &old, &new).map_err(Problem::from)? {
            let _ = app.emit("voices", r);
        }
    }
    Ok(())
}

/// Saved speakers: whether recognizing them is on, and the people, by
/// name.
#[derive(Serialize)]
struct VoicesList {
    on: bool,
    people: Vec<voices::Listed>,
}

#[tauri::command]
fn voices_list() -> Result<VoicesList, Problem> {
    let (on, people) = voices::list(&data_dir()?);
    Ok(VoicesList { on, people })
}

/// The transcripts whose names the voices changed, told to the window.
fn voices_changed(app: &AppHandle, changed: Vec<voices::Renamed>) {
    for r in changed {
        let _ = app.emit("voices", r);
    }
}

/// Recognizing speakers turned on or off, by Saved speakers' checkbox. On,
/// the speakers of every transcript already heard are recognized.
#[tauri::command]
fn voices_on(app: AppHandle, on: bool) -> Result<(), Problem> {
    let changed = voices::set_on(&data_dir()?, on).map_err(Problem::from)?;
    voices_changed(&app, changed);
    Ok(())
}

/// A saved speaker renamed in Saved speakers; to another's name, the two
/// made one.
#[tauri::command]
fn voice_rename(app: AppHandle, person: String, name: String) -> Result<(), Problem> {
    let changed = voices::rename_person(&data_dir()?, &person, &name).map_err(Problem::from)?;
    voices_changed(&app, changed);
    Ok(())
}

/// A saved speaker forgotten: the names stay in the transcripts.
#[tauri::command]
fn voice_delete(app: AppHandle, person: String) -> Result<(), Problem> {
    let changed = voices::delete_person(&data_dir()?, &person).map_err(Problem::from)?;
    voices_changed(&app, changed);
    Ok(())
}

/// One voice of a saved speaker's several let go.
#[tauri::command]
fn voice_remove(person: String, voice: String) -> Result<(), Problem> {
    voices::remove_voice(&data_dir()?, &person, &voice).map_err(Problem::from)
}

#[tauri::command]
fn voices_delete_all() -> Result<(), Problem> {
    voices::delete_all(&data_dir()?).map_err(Problem::from)
}

/// src, a voice's clip, to play: a copy by name in the audio cache, where
/// the window's player reads from (the asset protocol's scope, and
/// audio_url on Linux); the copies go with the cache's other WAVs at the
/// next start.
fn clip_to_play(app: &AppHandle, src: &Path, name: &str) -> Result<String, Problem> {
    let dir = audio_dir(app)?;
    fs::create_dir_all(&dir).map_err(|e| Problem::from(e.to_string()))?;
    let dst = audio::wav_in(&dir, name);
    fs::copy(src, &dst).map_err(|_| Problem::new("play.cant"))?;
    Ok(dst.to_string_lossy().into_owned())
}

/// An id of this app's making: digits, and so a file name's part.
fn digits(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())
}

/// A saved speaker's voice, to play.
#[tauri::command]
fn voice_audio(app: AppHandle, voice: String) -> Result<String, Problem> {
    if !digits(&voice) {
        return Err(Problem::new("play.cant"));
    }
    let src = voices::sample_wav(&data_dir()?, &voice);
    clip_to_play(&app, &src, &format!("voice-{voice}"))
}

/// Which of transcript id's speakers have a clip to play (voice_heard_audio).
#[tauri::command]
fn voices_heard(id: String) -> Result<Vec<u32>, Problem> {
    if !digits(&id) {
        return Ok(Vec::new());
    }
    Ok(voices::heard_speakers(&data_dir()?, &id))
}

/// Speaker n of transcript id, as they were heard in it, to play: the
/// speaker's card plays who is being named.
#[tauri::command]
fn voice_heard_audio(app: AppHandle, id: String, n: u32) -> Result<String, Problem> {
    if !digits(&id) {
        return Err(Problem::new("play.cant"));
    }
    let src = voices::heard_wav(&data_dir()?, &id, n);
    clip_to_play(&app, &src, &format!("heard-{id}-{n}"))
}

/// piquito-cli on the PATH, from the macOS menu bar's Install Command Line
/// Tool: elsewhere the installers put it there. What happened, to say; ""
/// when the password was not given.
#[tauri::command]
async fn install_cli() -> Result<String, Problem> {
    #[cfg(target_os = "macos")]
    return tauri::async_runtime::spawn_blocking(link_cli)
        .await
        .map_err(|e| Problem::from(e.to_string()))?;
    #[cfg(not(target_os = "macos"))]
    Err(Problem::new("cli.on_path"))
}

/// A link to the bundle's piquito-cli in /usr/local/bin, which macOS has on
/// every PATH, as VS Code installs code. A folder the user can write to (an
/// Intel Mac's, under Homebrew) takes it at once; else macOS asks for an
/// administrator's password, through osascript's do shell script, which
/// gets the path as an argument, so that nothing in it is read as a command.
#[cfg(target_os = "macos")]
fn link_cli() -> Result<String, Problem> {
    use std::process::Command;
    const DST: &str = "/usr/local/bin/piquito-cli";
    let src = std::env::current_exe()
        .map_err(|e| e.to_string())?
        .with_file_name("piquito-cli");
    if !src.is_file() {
        return Err(Problem::new("cli.missing").detail(src.display()));
    }
    if fs::read_link(DST).map(|t| t == src).unwrap_or(false) {
        return Ok(t("cli.already"));
    }
    let done = t("cli.installed");
    let _ = fs::create_dir_all("/usr/local/bin");
    if Command::new("ln")
        .arg("-sf")
        .arg(&src)
        .arg(DST)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
    {
        return Ok(done);
    }
    // the prompt is an AppleScript string: its quotes and backslashes escaped
    let prompt = t("cli.prompt").replace('\\', "\\\\").replace('"', "\\\"");
    let script = format!(
        "do shell script \"mkdir -p /usr/local/bin && ln -sf \" & quoted form of (item 1 of argv) & \" {DST}\" \
         with prompt \"{prompt}\" with administrator privileges"
    );
    let out = Command::new("osascript")
        .args(["-e", "on run argv", "-e", &script, "-e", "end run"])
        .arg(&src)
        .output()
        .map_err(|e| Problem::new("cli.failed").detail(e))?;
    if out.status.success() {
        return Ok(done);
    }
    let why = String::from_utf8_lossy(&out.stderr);
    // the dialog's Cancel: nothing to say
    if why.contains("(-128)") {
        return Ok(String::new());
    }
    Err(Problem::new("cli.failed").detail(why.trim()))
}

/// A finished transcript in one of Save's formats (format.rs), the bytes
/// piquito-cli writes for it too. Its arguments are the window's call's,
/// one for each field of format::Transcript.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn text_of(
    ext: String,
    name: String,
    duration: f64,
    model: Option<String>,
    segments: Vec<transcribe::Segment>,
    times: bool,
    names: Option<Vec<String>>,
    called: Vec<String>,
    diarizer: Option<String>,
    made: Option<format::Made>,
    marks: Option<Vec<transcribe::Mark>>,
) -> Result<String, Problem> {
    Ok(format::text(
        &format::Transcript {
            name: &name,
            duration,
            model: model.as_deref(),
            segments: &segments,
            names: names.as_deref(),
            called: &called,
            diarizer: diarizer.as_deref().filter(|d| !d.is_empty()),
            name_lone: false,
            made: made.as_ref(),
            marks: marks.as_deref().unwrap_or_default(),
        },
        &ext,
        times,
    )?)
}

/// Show a file in the file manager, selected.
#[tauri::command]
fn reveal(path: String) -> Result<(), Problem> {
    reveal_in_folder(Path::new(&path))
}

/// The model in use, in Finder or Explorer: its file selected, or the
/// folder the app keeps its models in when none is there.
// async, off the window's thread, as status is (model::usable reaches
// Device::this())
#[tauri::command]
async fn reveal_model() -> Result<(), Problem> {
    let data = data_dir()?;
    match model::usable(&data, &model::load_settings(&data)) {
        Some(file) => reveal_in_folder(&file),
        None => {
            let dir = data.join("models");
            fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            reveal_in_folder(&dir)
        }
    }
}

/// The window's menu on Windows, Restore, Move, Size, Minimize, Maximize
/// and Close, as a title bar's right-click or Alt+Space opens it: at the
/// pointer, or under the header's left end. The window draws no title bar
/// (main_window), so the page asks for it. The system's own menu, in the
/// system's language, its items enabled as the window's state allows; if
/// the window has none, the same six in English.
#[tauri::command]
fn window_menu(window: tauri::WebviewWindow, at_cursor: bool) {
    #[cfg(target_os = "windows")]
    unsafe {
        use std::ffi::c_void;
        #[repr(C)]
        struct Point {
            x: i32,
            y: i32,
        }
        #[link(name = "user32")]
        extern "system" {
            fn GetSystemMenu(hwnd: *mut c_void, revert: i32) -> *mut c_void;
            fn CreatePopupMenu() -> *mut c_void;
            fn AppendMenuW(menu: *mut c_void, flags: u32, id: usize, text: *const u16) -> i32;
            fn DestroyMenu(menu: *mut c_void) -> i32;
            fn EnableMenuItem(menu: *mut c_void, id: u32, flags: u32) -> i32;
            fn SetMenuDefaultItem(menu: *mut c_void, id: u32, by_position: u32) -> i32;
            fn TrackPopupMenu(
                menu: *mut c_void,
                flags: u32,
                x: i32,
                y: i32,
                reserved: i32,
                hwnd: *mut c_void,
                rect: *const c_void,
            ) -> i32;
            fn PostMessageW(hwnd: *mut c_void, msg: u32, wparam: usize, lparam: isize) -> i32;
            fn GetCursorPos(p: *mut Point) -> i32;
            fn ClientToScreen(hwnd: *mut c_void, p: *mut Point) -> i32;
            fn IsZoomed(hwnd: *mut c_void) -> i32;
            fn SetForegroundWindow(hwnd: *mut c_void) -> i32;
        }
        const SC_SIZE: u32 = 0xF000;
        const SC_MOVE: u32 = 0xF010;
        const SC_MINIMIZE: u32 = 0xF020;
        const SC_MAXIMIZE: u32 = 0xF030;
        const SC_CLOSE: u32 = 0xF060;
        const SC_RESTORE: u32 = 0xF120;
        const MF_GRAYED: u32 = 0x1;
        const MF_SEPARATOR: u32 = 0x800;
        const TPM_RIGHTBUTTON: u32 = 0x2;
        const TPM_RETURNCMD: u32 = 0x100;
        const WM_SYSCOMMAND: u32 = 0x0112;
        let Ok(hwnd) = window.hwnd() else { return };
        let h = hwnd.0;
        let mut menu = GetSystemMenu(h, 0);
        let own = menu.is_null();
        if own {
            menu = CreatePopupMenu();
            if menu.is_null() {
                return;
            }
            for (id, key) in [
                (SC_RESTORE, "window.restore"),
                (SC_MOVE, "window.move"),
                (SC_SIZE, "window.size"),
                (SC_MINIMIZE, "window.minimize"),
                (SC_MAXIMIZE, "window.maximize"),
                (0, ""),
                (SC_CLOSE, "window.close"),
            ] {
                let text = match id {
                    0 => String::new(),
                    SC_CLOSE => format!("{}\tAlt+F4", t(key)),
                    _ => t(key),
                };
                let w: Vec<u16> = text.encode_utf16().chain([0]).collect();
                AppendMenuW(
                    menu,
                    if id == 0 { MF_SEPARATOR } else { 0 },
                    id as usize,
                    w.as_ptr(),
                );
            }
        }
        let big = IsZoomed(h) != 0;
        for (id, on) in [
            (SC_RESTORE, big),
            (SC_MOVE, !big),
            (SC_SIZE, !big),
            (SC_MINIMIZE, true),
            (SC_MAXIMIZE, !big),
            (SC_CLOSE, true),
        ] {
            EnableMenuItem(menu, id, if on { 0 } else { MF_GRAYED });
        }
        SetMenuDefaultItem(menu, SC_CLOSE, 0);
        let mut p = Point { x: 0, y: 0 };
        if at_cursor {
            GetCursorPos(&mut p);
        } else {
            p.y = (60.0 * window.scale_factor().unwrap_or(1.0)) as i32; // the header's height
            ClientToScreen(h, &mut p);
        }
        SetForegroundWindow(h);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_RETURNCMD,
            p.x,
            p.y,
            0,
            h,
            std::ptr::null(),
        );
        if cmd != 0 {
            PostMessageW(h, WM_SYSCOMMAND, cmd as usize, 0);
        }
        if own {
            DestroyMenu(menu);
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = (window, at_cursor);
}

/// One of About's links, in the browser. An https address and nothing else,
/// so that the page can open no file or program by it.
#[tauri::command]
fn open_link(url: String) -> Result<(), Problem> {
    if !url.starts_with("https://") || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(format!("Not a web address: {url}").into());
    }
    open_in_browser(&url)
}

#[cfg(target_os = "macos")]
fn open_in_browser(url: &str) -> Result<(), Problem> {
    std::process::Command::new("open")
        .arg(url)
        .spawn()
        .map(|_| ())
        .map_err(|e| Problem::new("link.failed").detail(e))
}

/// The shell's own call, as reveal_in_folder's is, which hands the address
/// to the default browser. It returns above 32 when it worked, else an error
/// code (the Win32 documentation of ShellExecuteW).
#[cfg(target_os = "windows")]
fn open_in_browser(url: &str) -> Result<(), Problem> {
    use std::ffi::c_void;
    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            hwnd: *mut c_void,
            op: *const u16,
            file: *const u16,
            params: *const u16,
            dir: *const u16,
            show: i32,
        ) -> isize;
    }
    const SW_SHOWNORMAL: i32 = 1;
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (op, file) = (wide("open"), wide(url));
    let r = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if r <= 32 {
        return Err(Problem::new("link.failed").detail(format!("ShellExecuteW: {r}")));
    }
    Ok(())
}

/// xdg-open, which xdg-utils brings and the .deb recommends. Where it is
/// missing (WSL, a system with no desktop) the spawn's error, "No such file
/// or directory", reads as if the file were missing, so `missing` says what
/// is; any other error is `failed`, with what the system said.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn xdg_open(
    arg: impl AsRef<std::ffi::OsStr>,
    missing: &'static str,
    failed: &'static str,
) -> Result<(), Problem> {
    std::process::Command::new("xdg-open")
        .arg(arg)
        .spawn()
        .map(|_| ())
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => Problem::new(missing),
            _ => Problem::new(failed).detail(e),
        })
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn open_in_browser(url: &str) -> Result<(), Problem> {
    xdg_open(url, "link.needs_xdg", "link.failed")
}

#[cfg(target_os = "macos")]
fn reveal_in_folder(path: &Path) -> Result<(), Problem> {
    std::process::Command::new("open")
        .arg("-R")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|e| Problem::new("reveal.failed").detail(e))
}

/// The shell's own way. `explorer /select,"path"` started from the app
/// opened nothing in the Windows test (2026-10-21, three toasts): the shell
/// call is what Explorer itself answers. Given one item's full ID list and no
/// others, it opens the item's folder with the item selected.
#[cfg(target_os = "windows")]
fn reveal_in_folder(path: &Path) -> Result<(), Problem> {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "shell32")]
    extern "system" {
        fn ILCreateFromPathW(path: *const u16) -> *mut c_void;
        fn ILFree(list: *mut c_void);
        fn SHOpenFolderAndSelectItems(
            folder: *const c_void,
            n: u32,
            items: *const *const c_void,
            flags: u32,
        ) -> i32;
    }
    #[link(name = "ole32")]
    extern "system" {
        fn CoInitializeEx(reserved: *mut c_void, model: u32) -> i32;
        fn CoUninitialize();
    }
    const COINIT_APARTMENTTHREADED: u32 = 0x2;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    unsafe {
        // the window's thread has COM already (S_FALSE), which still wants
        // its CoUninitialize; another thread's model refuses (negative)
        let com = CoInitializeEx(std::ptr::null_mut(), COINIT_APARTMENTTHREADED);
        let list = ILCreateFromPathW(wide.as_ptr());
        let hr = if list.is_null() {
            -1
        } else {
            SHOpenFolderAndSelectItems(list, 0, std::ptr::null(), 0)
        };
        if !list.is_null() {
            ILFree(list);
        }
        if com >= 0 {
            CoUninitialize();
        }
        if hr < 0 {
            return Err(Problem::new("reveal.failed")
                .detail(format!("SHOpenFolderAndSelectItems: 0x{:08x}", hr as u32)));
        }
    }
    Ok(())
}

/// The file manager's own D-Bus call where there is one (GNOME's Files,
/// KDE's Dolphin), which selects it; else its folder, opened.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn reveal_in_folder(path: &Path) -> Result<(), Problem> {
    use std::process::{Command, Stdio};
    let mut uri = String::from("file://");
    for b in path.to_string_lossy().bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' => {
                uri.push(b as char)
            }
            _ => uri.push_str(&format!("%{b:02X}")),
        }
    }
    let shown = Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--dest",
            "org.freedesktop.FileManager1",
            "--object-path",
            "/org/freedesktop/FileManager1",
        ])
        .args([
            "--method",
            "org.freedesktop.FileManager1.ShowItems",
            &format!("['{uri}']"),
            "",
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if shown {
        return Ok(());
    }
    xdg_open(
        path.parent().unwrap_or(Path::new("/")),
        "reveal.needs_xdg",
        "reveal.failed",
    )
}

/// `piquito --transcribe FILE [--model PKF] [--clean] [--json]`: the
/// window's pipeline without the window, printing each segment, or with
/// --json the segments and their words as the window gets them; --clean as
/// the model menu's Clean asks it (Prefs::clean); for checking a build.
fn headless(args: &[String]) -> Result<(), String> {
    let file = args
        .get(1)
        .ok_or("--transcribe FILE [--model PKF] [--clean] [--json]")?;
    let json = args.iter().any(|a| a == "--json");
    let clean = args.iter().any(|a| a == "--clean");
    let model_path = match args.iter().position(|a| a == "--model") {
        Some(i) => PathBuf::from(args.get(i + 1).ok_or("--model needs a path")?),
        None => std::env::var("PIQUITO_MODEL")
            .map(PathBuf::from)
            .map_err(|_| "--model PKF, or PIQUITO_MODEL")?,
    };
    let t0 = Instant::now();
    let x = decode::decode(Path::new(file)).map_err(|e| e.message())?;
    let fps = fps_of(Path::new(file));
    let t1 = Instant::now();
    let model = engine::Model::load(&model_path)?;
    let mut asr = engine::Asr::new(&model, transcribe::threads_wanted())?;
    let data = model::data_dir();
    let encoder = data.and_then(|d| model::encoder_of(&d, &model_path));
    encoder_for(&mut asr, &model, encoder.as_deref())?;
    asr.set_ask(&model, None, clean);
    let (segs, _) = transcribe::run(
        &model,
        &mut asr,
        &x,
        None,
        |_, segs| {
            for s in segs.iter().filter(|_| !json) {
                println!("{:>10.2}  {}", s.start, s.text);
            }
        },
        || false,
    )?;
    if json {
        println!("{}", serde_json::to_string(&segs).unwrap());
    }
    eprintln!(
        "{} segments, {:.3} s of audio{}: decoded in {:.3} s, transcribed in {:.3} s ({}, {}, {} threads)",
        segs.len(),
        x.len() as f64 / decode::RATE as f64,
        if fps > 0.0 { format!(", video at {fps:.3} fps") } else { String::new() },
        (t1 - t0).as_secs_f64(),
        t1.elapsed().as_secs_f64(),
        model.name(),
        engine::backend(),
        asr.threads()
    );
    Ok(())
}

/// `piquito --download NAME[,NAME] DIR`: the window's download alone,
/// setup's of two models too, resuming what a stopped one kept and trying
/// again as the window does.
fn download_alone(args: &[String]) -> Result<PathBuf, String> {
    let names = args.get(1).ok_or("--download NAME DIR")?;
    let set: Vec<_> = names
        .split(',')
        .map(|n| model::entry(n).ok_or("no such model"))
        .collect::<Result<_, _>>()?;
    let dir = PathBuf::from(args.get(2).ok_or("--download NAME DIR")?);
    let job =
        Arc::new(download::Job::new(set[0], &set[1..], &dir, true).ok_or("nothing to download")?);
    let (tx, rx) = std::sync::mpsc::channel();
    job.start(
        dir,
        |s| match s.step {
            "failed" => eprintln!(
                "\n{}{}",
                s.problem.as_ref().map(|p| p.line()).unwrap_or_default(),
                if s.retry { " (trying again)" } else { "" }
            ),
            _ => eprint!(
                "\r{} {} of {} MB   ",
                s.step,
                s.got / 1_000_000,
                s.total / 1_000_000
            ),
        },
        move |p| {
            let _ = tx.send(p);
        },
    );
    while job.alive() {
        std::thread::sleep(Duration::from_millis(100));
    }
    rx.try_recv()
        .map_err(|_| job.state().problem.map(|p| p.line()).unwrap_or_default())
}

/// Where the traffic lights go: AppKit puts their left edge at x and their
/// centre 2 px above y (14 px buttons 23 apart, measured on macOS 26), so
/// their centre is the header row's buttons', 31 px down, and they end at
/// x = 78 (ui/app.css, html[data-chrome=mac] and .pk-head).
#[cfg(target_os = "macos")]
const LIGHTS: (f64, f64) = (18.0, 33.0);

/// The window, as tauri.conf.json has it (which leaves it to this), on
/// macOS and Windows without a title bar of its own: the page runs up to
/// the window's top, and the header row of each screen is the title bar,
/// its empty space dragging the window. On macOS the traffic lights are in
/// its left end; on Windows the page draws minimize, maximize and close at
/// its right, as Windows 11 draws them (ui/app.css, .pk-caption). The page
/// is told which before its first script runs, as html[data-chrome].
/// Linux keeps the title bar its desktop draws.
fn main_window(app: &tauri::App) -> tauri::Result<tauri::WebviewWindow> {
    let config = app
        .config()
        .app
        .windows
        .iter()
        .find(|w| w.label == "main")
        .cloned()
        .unwrap_or_default();
    let builder = tauri::WebviewWindowBuilder::from_config(app.handle(), &config)?;
    #[cfg(target_os = "macos")]
    let builder = builder
        .title_bar_style(tauri::TitleBarStyle::Overlay)
        .hidden_title(true)
        .traffic_light_position(tauri::LogicalPosition::new(LIGHTS.0, LIGHTS.1))
        .initialization_script("window.__PK_CHROME = 'mac';");
    #[cfg(target_os = "windows")]
    let builder = builder
        .decorations(false)
        .shadow(true)
        .initialization_script("window.__PK_CHROME = 'win';");
    builder.build()
}

/// The size the window was given at launch, which a resize to it need not save.
static PLACED: Mutex<Option<(f64, f64)>> = Mutex::new(None);

/// The window, sized by fit_size before it is shown, in the middle of the
/// monitor's work area; on Linux where the desktop puts it. tauri.conf.json
/// makes it hidden until then.
fn place_window(w: &tauri::WebviewWindow, saved: Option<[f64; 2]>) {
    let monitor = w
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| w.primary_monitor().ok().flatten());
    let room = match (monitor, w.outer_size(), w.inner_size()) {
        (Some(m), Ok(outer), Ok(inner)) => {
            let scale = m.scale_factor();
            let area = m.work_area().size.to_logical::<f64>(scale);
            // the title bar and borders lie outside the size set
            let frame = (
                (outer.width.saturating_sub(inner.width)) as f64 / scale,
                (outer.height.saturating_sub(inner.height)) as f64 / scale,
            );
            Some((area.width - frame.0, area.height - frame.1))
        }
        _ => None,
    };
    let (width, height) = fit_size(saved, room);
    *PLACED.lock().unwrap() = Some((width, height));
    let _ = w.set_size(tauri::LogicalSize::new(width, height));
    // Not on Linux, where the desktop places a new window: Wayland lets no
    // app place its own, and an X server can report a screen other than the
    // one shown. WSLg's X gave a 2880 by 1620 panel's physical pixels while
    // Windows showed 1920 by 1080 of them at 150%, and the window, centred
    // on the first, opened mostly off the second (snappy, 2026-10-27).
    #[cfg(not(target_os = "linux"))]
    let _ = w.center();
    let _ = w.show();
}

/// The window's size: as the user last left it, else 680 by 800, 65
/// characters a line of transcript and 20 lines of it. 720 by 1018, a sheet
/// of paper's proportion, took the work area's whole height on the commonest
/// screens, and shrunk in proportion it opened 577 px wide on a 1536 by 864
/// laptop, at 51 characters a line (the window study, 2026-10-23). It stays
/// within room, the work area less the window's frame: shorter where it
/// would take more than nine tenths of its height, 680 by 648 under a 1366
/// by 768 screen's taskbar, and narrower only on a screen narrower than it;
/// a size the user left is cut to fit. Neither goes below the window's
/// minimum, 480 by 480 (tauri.conf.json).
fn fit_size(saved: Option<[f64; 2]>, room: Option<(f64, f64)>) -> (f64, f64) {
    let [mut width, mut height] = saved.unwrap_or([680.0, 800.0]);
    if let Some((w, h)) = room {
        if saved.is_none() {
            height = height.min((h * 0.9).floor());
        }
        (width, height) = (width.min(w), height.min(h));
    }
    (width.max(480.0).round(), height.max(480.0).round())
}

/// The window's size as the user leaves it, saved for the next launch half a
/// second after the last resize: not while it is maximized, minimized or
/// full screen, nor the size it was given.
fn remember_size(window: &tauri::Window) {
    static LAST: AtomicU32 = AtomicU32::new(0);
    let off = |r: tauri::Result<bool>| r.unwrap_or(true);
    if off(window.is_maximized()) || off(window.is_minimized()) || off(window.is_fullscreen()) {
        return;
    }
    let (Ok(size), Ok(scale)) = (window.inner_size(), window.scale_factor()) else {
        return;
    };
    let size = size.to_logical::<f64>(scale);
    let size = (size.width.round(), size.height.round());
    if *PLACED.lock().unwrap() == Some(size) {
        return;
    }
    let n = LAST.fetch_add(1, Ordering::Relaxed) + 1;
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(500));
        if LAST.load(Ordering::Relaxed) != n {
            return;
        }
        if let Ok(data) = data_dir() {
            let mut s = model::load_settings(&data);
            s.window = Some([size.0, size.1]);
            let _ = model::save_settings(&data, &s);
        }
    });
}

/// The window's big icon, which the taskbar and Alt+Tab show, from the exe's
/// own (tauri-build writes it as resource 32512). tao sets the small one
/// alone, and without a big one the taskbar shows what its cache holds for
/// the exe's path: a generic window, for an exe written over at one path
/// (the Windows test, 2026-10-21).
#[cfg(target_os = "windows")]
fn big_icon(window: &tauri::WebviewWindow) {
    use std::ffi::c_void;
    #[link(name = "user32")]
    extern "system" {
        fn LoadImageW(
            inst: *mut c_void,
            name: *const u16,
            kind: u32,
            cx: i32,
            cy: i32,
            load: u32,
        ) -> *mut c_void;
        fn GetSystemMetrics(index: i32) -> i32;
        fn SendMessageW(hwnd: *mut c_void, msg: u32, wparam: usize, lparam: isize) -> isize;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    }
    const IMAGE_ICON: u32 = 1;
    const LR_SHARED: u32 = 0x8000;
    const SM_CXICON: i32 = 11;
    const SM_CYICON: i32 = 12;
    const WM_SETICON: u32 = 0x0080;
    const ICON_BIG: usize = 1;
    let Ok(hwnd) = window.hwnd() else { return };
    unsafe {
        let size = (GetSystemMetrics(SM_CXICON), GetSystemMetrics(SM_CYICON));
        let icon = LoadImageW(
            GetModuleHandleW(std::ptr::null()),
            32512 as *const u16,
            IMAGE_ICON,
            size.0,
            size.1,
            LR_SHARED,
        );
        if !icon.is_null() {
            SendMessageW(hwnd.0, WM_SETICON, ICON_BIG, icon as isize);
        }
    }
}

/// WebView2 as an app's window, not a browser's: its context menu cut to
/// what an app's text has, Cut, Copy, Paste and Select all where they
/// apply (it offered Print, Copy link to highlight, Emoji, passwords and
/// More tools: the Windows recheck, 2026-10-22), and none where none is
/// left; and its accelerator keys off, F5 and Ctrl+R's reload above all,
/// which lost the transcript open. The page stops the menu everywhere but
/// text fields and selected text (app.js), so these are the ones left.
#[cfg(target_os = "windows")]
fn tame_webview(window: &tauri::WebviewWindow) {
    let _ = window.with_webview(|pw| unsafe {
        use webview2_com::Microsoft::Web::WebView2::Win32::{
            ICoreWebView2Settings3, ICoreWebView2_11,
        };
        use windows_core::{Interface, PWSTR};
        let Ok(core) = pw.controller().CoreWebView2() else {
            return;
        };
        if let Ok(settings) = core
            .Settings()
            .and_then(|s| s.cast::<ICoreWebView2Settings3>())
        {
            let _ = settings.SetAreBrowserAcceleratorKeysEnabled(false);
        }
        let Ok(core) = core.cast::<ICoreWebView2_11>() else {
            return;
        };
        let handler =
            webview2_com::ContextMenuRequestedEventHandler::create(Box::new(|_, args| {
                let Some(args) = args else { return Ok(()) };
                let items = args.MenuItems()?;
                let mut n = 0u32;
                items.Count(&mut n)?;
                for i in (0..n).rev() {
                    let mut name = PWSTR::null();
                    items.GetValueAtIndex(i)?.Name(&mut name)?;
                    if !["cut", "copy", "paste", "selectAll"]
                        .contains(&webview2_com::take_pwstr(name).as_str())
                    {
                        items.RemoveValueAtIndex(i)?;
                    }
                }
                items.Count(&mut n)?;
                if n == 0 {
                    args.SetHandled(true)?;
                }
                Ok(())
            }));
        let mut token = 0i64;
        let _ = core.add_ContextMenuRequested(&handler, &mut token);
    });
}

/// Tab to every control and link, as on Windows and Linux. WebKit's own
/// rule is macOS's Keyboard navigation setting, off out of the box, where
/// Tab went from the search field to the search field and passed every
/// button; with it on, Tab still passed links, among them the error
/// screen's other ways to install ffmpeg (the keyboard audit, 2026-12-17;
/// tabFocusesLinks set after the view is made took, either way, in a
/// WKWebView test the same day).
#[cfg(target_os = "macos")]
fn tab_to_everything(window: &tauri::WebviewWindow) {
    let _ = window.with_webview(|pw| unsafe {
        use objc2::{msg_send, runtime::AnyObject};
        let view = pw.inner() as *mut AnyObject;
        let config: *mut AnyObject = msg_send![view, configuration];
        let prefs: *mut AnyObject = msg_send![config, preferences];
        let _: () = msg_send![prefs, setTabFocusesLinks: true];
    });
}

/// The menu bar, on macOS alone, where it is outside the window and its Edit
/// menu is what gives a text field ⌘C and ⌘V. A Windows or Linux window has
/// none: there it only repeated the window's own controls and shortcuts,
/// which the page takes itself, and stayed light in dark mode (the Windows
/// test, 2026-10-21).
#[cfg(target_os = "macos")]
fn menu_bar(app: &AppHandle) -> tauri::Result<()> {
    use tauri::menu::{MenuBuilder, MenuItemBuilder, PredefinedMenuItem, SubmenuBuilder};
    let item = |id: &str, text: &str, key: Option<&str>| {
        let b = MenuItemBuilder::with_id(id, text);
        match key {
            Some(k) => b.accelerator(k).build(app),
            None => b.build(app),
        }
    };
    let file = SubmenuBuilder::new(app, t("menu.file"))
        .item(&item("add", &t("menu.add"), Some("CmdOrCtrl+O"))?)
        .separator()
        .item(&item("save-txt", &t("menu.save_txt"), Some("CmdOrCtrl+S"))?)
        .item(&item(
            "save-srt",
            &t("menu.save_srt"),
            Some("CmdOrCtrl+Shift+S"),
        )?)
        .item(&item("save-vtt", &t("menu.save_vtt"), None)?)
        .item(&item("save-md", &t("menu.save_md"), None)?)
        .item(&item("save-json", &t("menu.save_json"), None)?)
        .separator()
        .item(&PredefinedMenuItem::close_window(app, None)?)
        .build()?;
    let edit = SubmenuBuilder::new(app, t("menu.edit"))
        .item(&PredefinedMenuItem::undo(app, None)?)
        .item(&PredefinedMenuItem::redo(app, None)?)
        .separator()
        .item(&PredefinedMenuItem::cut(app, None)?)
        .item(&PredefinedMenuItem::copy(app, None)?)
        .item(&PredefinedMenuItem::paste(app, None)?)
        .item(&PredefinedMenuItem::select_all(app, None)?)
        .separator()
        .item(&item("find", &t("menu.find"), Some("CmdOrCtrl+F"))?)
        .build()?;
    // the window's own About, which has the credits, not the system's panel
    let piquito = SubmenuBuilder::new(app, "Piquito")
        .item(&item("about", &t("menu.about"), None)?)
        .separator();
    // the Mac App Store's copy carries no piquito-cli, and its sandbox
    // could not link one into /usr/local/bin (scripts/mas.sh)
    let piquito = if store_edition() {
        piquito
    } else {
        piquito
            .item(&item("install-cli", &t("menu.install_cli"), None)?)
            .separator()
    };
    let piquito = piquito
        .item(&PredefinedMenuItem::hide(app, None)?)
        .item(&PredefinedMenuItem::hide_others(app, None)?)
        .separator()
        .item(&PredefinedMenuItem::quit(app, None)?)
        .build()?;
    app.set_menu(
        MenuBuilder::new(app)
            .item(&piquito)
            .item(&file)
            .item(&edit)
            .build()?,
    )?;
    Ok(())
}

fn main() {
    // the data folder by its 1.0 name, a 0.9 install's moved to it, before
    // anything reads it (model::data_dir)
    let _ = model::data_dir();
    // args_os: env::args panics on a name that is not Unicode, which NTFS
    // allows, before the window or a word to say why (initial_files)
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    if args.first().map(|a| a == "--download").unwrap_or(false) {
        match download_alone(&args) {
            Ok(p) => println!("\nverified: {}", p.display()),
            Err(why) => {
                eprintln!("\npiquito: {why}");
                std::process::exit(1);
            }
        }
        return;
    }
    if args.first().map(|a| a == "--transcribe").unwrap_or(false) {
        if let Err(why) = headless(&args) {
            eprintln!("piquito: {why}");
            std::process::exit(1);
        }
        return;
    }
    // the version that ran before, then this one in its place: a window's
    // run, not a --download or --transcribe one
    if let Some(data) = model::data_dir() {
        let _ = RAN_BEFORE.set(model::ran_before(&data, env!("CARGO_PKG_VERSION")));
    }
    // WebKitGTK's DMA-BUF renderer draws the window as stripes on a Pi 5
    // under Raspberry Pi OS 13 (WebKitGTK 2.54, Mesa 26.2's V3D, labwc); with
    // it off the window is right (the pi5a test, 2026-10-23). A value
    // already set is the user's.
    #[cfg(target_os = "linux")]
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }
    // the language chosen in Select language, where one was, and where this
    // run names none of its own
    if std::env::var_os("PIQUITO_LANG").is_none() {
        let chosen = model::data_dir().and_then(|d| model::load_settings(&d).language);
        strings::choose(chosen.as_deref());
    }
    // the catalog and its language, before the page's scripts run: its
    // words are the page's from the first frame (strings.rs)
    let words = tauri::plugin::Builder::<tauri::Wry, ()>::new("strings")
        .js_init_script(format!(
            "window.PK_STRINGS = {}; window.PK_LANG = {};",
            strings::json(),
            serde_json::to_string(strings::lang()).expect("a tag as JSON")
        ))
        .build();
    let builder = tauri::Builder::default().plugin(words);
    // a second start, a .pkf double-clicked while the window is open, hands
    // its files to the first and ends (macOS sends them as open events)
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, argv, cwd| {
        hand_over(app, files_in(argv.into_iter().skip(1), Path::new(&cwd)));
    }));
    let app = builder
        .plugin(tauri_plugin_dialog::init())
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Resized(_) = event {
                remember_size(window);
            }
        })
        .manage(AppState::default())
        .setup(|app| {
            #[cfg(target_os = "macos")]
            let _ = APP.set(app.handle().clone());
            // the Mac App Store's copy, in its sandbox: the user's own model
            // file and the recent list's recordings, readable again by
            // their bookmarks (scoped.rs), before anything looks for them
            if let Ok(data) = data_dir() {
                use piquito_app::scoped;
                scoped::open(&scoped::model(&data));
                for i in recent::list(&data) {
                    scoped::open(&scoped::recording(&data, &i.id));
                }
            }
            // each answer of the speed probe's (probe.rs), read back or
            // measured, told to the window, which ranks its lists again
            let handle = app.handle().clone();
            piquito_app::probe::on_publish(move || {
                let _ = handle.emit("speeds", ());
            });
            // files downloaded before 0.9.6 given their records, once, off
            // the window's thread (editions::adopt); then the speed probe
            // (probe::measure), on this thread after them and after the GPU's
            // probe, so that it times a CPU nothing else of the app's is using
            if let Ok(data) = data_dir() {
                std::thread::spawn(move || {
                    let dir = data.join("models");
                    editions::adopt(&dir);
                    editions::Device::this();
                    piquito_app::probe::measure(&dir);
                });
            }
            // this computer as the model lists read it, its GPU probed (0.35
            // to 0.39 s on a GB10), and the speeds the probe kept, read back
            // (probe::load), off the window's thread before a list asks
            let data = data_dir().ok();
            std::thread::spawn(move || {
                editions::Device::this();
                if let Some(data) = data {
                    piquito_app::probe::load(&data.join("models"));
                }
            });
            // the audio no transcript on the recent list needs, from runs
            // before; before the window opens, so none of this run's goes
            // too. Not where the list can't be read (recent::ids), which
            // would let go of every transcript's.
            if let (Ok(data), Ok(dir), Ok(heard)) =
                (data_dir(), audio_dir(app.handle()), heard_dir(app.handle()))
            {
                if let Some(keep) = recent::ids(&data) {
                    audio::prune(&dir, &keep);
                    audiocache::prune(&heard, &keep);
                    // then the WAVs, 0.9.8's converted (convert_wavs)
                    let app = app.handle().clone();
                    std::thread::spawn(move || convert_wavs(&app, &keep));
                }
            }
            #[cfg(target_os = "macos")]
            {
                menu_bar(app.handle())?;
                app.on_menu_event(|app, event| {
                    let _ = app.emit("menu", event.id().0.as_str());
                });
            }
            let w = main_window(app)?;
            #[cfg(target_os = "windows")]
            {
                big_icon(&w);
                tame_webview(&w);
            }
            #[cfg(target_os = "macos")]
            tab_to_everything(&w);
            let saved = data_dir()
                .map(|d| model::load_settings(&d).window)
                .unwrap_or(None);
            place_window(&w, saved);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            status,
            ranked,
            set_prefs,
            languages,
            choose_language,
            seen_replaced,
            decline_upgrade,
            npu_notice,
            gpu,
            credits,
            chirp,
            choose_model,
            download_model,
            pause_download,
            cancel_download,
            delete_model,
            use_model_file,
            open_model,
            initial_files,
            existing,
            pick_files,
            transcribe,
            stop,
            quiet,
            recent_list,
            open_recent,
            use_version,
            transcribe_passage,
            reload_audio,
            original_here,
            #[cfg(target_os = "linux")]
            audio_url,
            clear_recent,
            save_text,
            save_many,
            pick_folder,
            reveal,
            open_link,
            set_speakers,
            voices_list,
            voices_on,
            voice_remove,
            voices_heard,
            voice_rename,
            voice_delete,
            voices_delete_all,
            voice_audio,
            voice_heard_audio,
            find_speakers,
            download_diarizer,
            text_of,
            install_cli,
            forget_recent,
            keep_recent,
            reveal_model,
            window_menu
        ])
        .build(tauri::generate_context!())
        .expect("Piquito could not start");
    app.run(|app, event| match event {
        // a .pkf double-clicked in Finder or dropped on the Dock's icon
        #[cfg(target_os = "macos")]
        tauri::RunEvent::Opened { urls } => hand_over(
            app,
            urls.iter()
                .filter_map(|u| u.to_file_path().ok())
                .map(|p| p.to_string_lossy().into_owned())
                .collect(),
        ),
        // the transcripts deleted whose Undo was still offered
        tauri::RunEvent::Exit => {
            let parting = std::mem::take(&mut *app.state::<AppState>().parting.lock().unwrap());
            for id in parting {
                let _ = forget(app, &id);
            }
        }
        _ => {
            let _ = app;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An 8.3 alias made long again, as Explorer's drop and Open with give
    /// one past MAX_PATH; on a volume with 8.3 names off there is no alias
    /// to expand, and nothing is asserted.
    #[cfg(windows)]
    #[test]
    fn short_names_are_made_long() {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetShortPathNameW(long: *const u16, short: *mut u16, n: u32) -> u32;
        }
        let dir =
            std::env::temp_dir().join(format!("piquito long name test {}", std::process::id()));
        let file = dir.join("a recording with a long name.m4a");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&file, b"").unwrap();
        let long = file.to_string_lossy().into_owned();
        let w: Vec<u16> = long.encode_utf16().chain(Some(0)).collect();
        let mut out = vec![0u16; 1024];
        let n = unsafe { GetShortPathNameW(w.as_ptr(), out.as_mut_ptr(), 1024) } as usize;
        let short = String::from_utf16_lossy(&out[..n.min(1024)]);
        if n > 0 && short.contains('~') {
            assert_eq!(long_name(short.clone()), long, "{short}");
            assert_eq!(existing(vec![short]), vec![long.clone()]);
        }
        assert_eq!(long_name(long.clone()), long);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn files_named_are_whole_paths_as_written() {
        // the package's folder is the tests' working directory
        let args = ["Cargo.toml", "--flag", "no-such-file"].map(String::from);
        let got = files_in(args.into_iter(), Path::new(""));
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(
            Path::new(&got[0]).is_absolute() && got[0].ends_with("Cargo.toml"),
            "{got:?}"
        );
        assert!(!got[0].starts_with(r"\\?\"), "{got:?}");
    }

    #[test]
    fn shorter_not_narrower() {
        assert_eq!(fit_size(None, Some((2560.0, 1400.0))), (680.0, 800.0));
        // 1366 by 768 under Windows 11's 48 px taskbar: nine tenths of 720
        assert_eq!(fit_size(None, Some((1366.0, 720.0))), (680.0, 648.0));
        // a screen narrower than the window
        assert_eq!(fit_size(None, Some((600.0, 1000.0))), (600.0, 800.0));
        // 1920 by 1080 at 150%
        assert_eq!(fit_size(None, Some((1280.0, 672.0))), (680.0, 604.0));
        // shorter than the window's minimum, which wins
        assert_eq!(fit_size(None, Some((910.0, 464.0))), (680.0, 480.0));
        assert_eq!(fit_size(None, None), (680.0, 800.0));
    }

    #[test]
    fn saved_size_cut_to_fit() {
        assert_eq!(
            fit_size(Some([900.0, 1300.0]), Some((1366.0, 720.0))),
            (900.0, 720.0)
        );
        assert_eq!(
            fit_size(Some([640.0, 600.0]), Some((1366.0, 720.0))),
            (640.0, 600.0)
        );
    }
}
