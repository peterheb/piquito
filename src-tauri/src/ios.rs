//! The iOS app's way in (ios/, in Swift): what android.rs is to the Kotlin
//! app, as C functions over JSON strings, which ios/Core/piquito_app.h
//! declares. Swift owns the screen, the files (each a path it has access
//! to) and the transfers of the downloads (URLSession, which goes on while
//! the app is in the background); this owns what the desktop's Rust owns,
//! the same code: a recording gives the same transcript here as on every
//! other platform, and the models folder is kept by the same rule
//! (editions.rs), each download checked and put in place, a Core ML
//! encoder unpacked, an edition the Neural Engine refused recorded.
//!
//! What can fail comes back as a JSON object with "error", its reason in
//! English, in place of the result. Every string returned is the caller's,
//! to free with pkapp_free_string. A panic is caught and comes back as an
//! error; it never unwinds into Swift.

use crate::{audio, decode, editions, engine, format, model, recent, transcribe, voices};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::ffi::{c_char, c_void, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// What pkapp_load's handle stands for: a model and its transcriber, one
/// transcription at a time.
struct Loaded {
    // declared first, so dropped first: it reads the model
    asr: engine::Asr,
    model: engine::Model,
}

/// A transcript as Swift gets it, and gives back to pkapp_format:
/// android.rs's, with the name of the model that made it.
#[derive(Serialize, Deserialize)]
struct Transcript {
    duration: f64,
    /// false where pkapp_stop ended it before the end
    complete: bool,
    model: String,
    segments: Vec<transcribe::Segment>,
    /// With speakers: the names given in place of Speaker N, by number from
    /// 1 ("" keeps Speaker N), and each speaker's stretches for the bar.
    /// Left out without them, so a transcript without speakers is the JSON
    /// it was.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    names: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    stretches: Vec<transcribe::Stretch>,
    /// And the diarizer that found them, its model's name, for the JSON.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    diarizer: String,
    /// Its speakers hidden by its own switch (recent.rs, Transcript).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    hidden: bool,
    /// The passages where the model likely failed, and the language of its
    /// words, as android.rs's Transcript keeps them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    marks: Vec<transcribe::Mark>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    language: String,
    /// What made it, for the JSON, as android.rs's Transcript keeps it;
    /// Swift keeps it as it comes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    made: Option<format::Made>,
}

impl Transcript {
    /// What format.rs takes of it, named name: with its speakers where the
    /// switch shows them (speakers), as android.rs's has it, and with none
    /// where the diarizer heard no one.
    fn formatted<'t>(
        &'t self,
        name: &'t str,
        speakers: bool,
        called: &'t [String],
    ) -> format::Transcript<'t> {
        let speakers =
            speakers || format::no_one_spoke(&self.diarizer, self.hidden, &self.segments);
        format::Transcript {
            name,
            duration: self.duration,
            model: Some(&self.model),
            segments: &self.segments,
            names: speakers.then_some(&self.names[..]),
            called,
            diarizer: Some(self.diarizer.as_str()).filter(|d| !d.is_empty()),
            name_lone: false,
            made: self.made.as_ref(),
            marks: &self.marks,
        }
    }
}

/// What pkapp_load_diarizer's handle stands for: the diarizer's model and a
/// diarizer for it, for pkapp_transcribe and pkapp_find_speakers; Swift's
/// Speakers loads it for each and lets it go after, one at a time.
struct DiarLoaded {
    // declared first, so dropped first: it reads the model
    diar: engine::Diar,
    model: engine::Model,
    /// Where its race's count is kept, for what, and the threads it was
    /// given (transcribe::diar_threads, diar_ran).
    dir: PathBuf,
    here: String,
    given: i32,
}

impl DiarLoaded {
    /// The diarizer's model at path and a diarizer for it, on the threads a
    /// race kept before on this device (transcribe::diar_threads), from the
    /// device's JSON (Device::here).
    fn load(path: &Path, device: &str) -> Result<DiarLoaded, String> {
        let model = engine::Model::load(path)?;
        let dir = path.parent().unwrap_or(Path::new(".")).to_path_buf();
        let here = self::device(device)?.here;
        let given = transcribe::diar_threads(&dir, &here);
        let diar = engine::Diar::new(&model, given)?;
        Ok(DiarLoaded {
            diar,
            model,
            dir,
            here,
            given,
        })
    }
}

impl Drop for DiarLoaded {
    fn drop(&mut self) {
        transcribe::diar_ran(&self.dir, &self.here, self.given, &self.diar);
    }
}

/// pkapp_stop's word to the transcription running, read before each chunk.
static STOP: AtomicBool = AtomicBool::new(false);
/// pkapp_quiet's: the transcription running goes on without its speakers
/// from its next chunk (transcribe::Speakers::off_when).
static QUIET: AtomicBool = AtomicBool::new(false);

/// The speakers' clips of the recording just transcribed, or whose speakers
/// were just found, cut while its audio was here (voices::cut) and kept
/// until pkapp_hear embeds them, after the transcript is on the screen: the
/// transcript's id on the recent list once it is known (pkapp_keep; a
/// find knows it), "" until then. One at a time, as transcriptions are.
static CUT: Mutex<Option<(String, voices::Cut)>> = Mutex::new(None);

/// x's speakers cut for pkapp_hear, where the build has the model that
/// recognizes them and recognizing is on in data (the folder of the recent
/// list; "" from a caller who would not have them heard): otherwise
/// nothing is kept, as the desktop keeps nothing (main.rs, hear_voices).
fn stash(data: &str, id: &str, x: &[f32], stretches: &[transcribe::Stretch]) {
    let mut cut = CUT.lock().unwrap_or_else(|e| e.into_inner());
    *cut = None;
    if data.is_empty() || model::EMBEDDER.is_none() || stretches.iter().all(|g| g.speaker == 0) {
        return;
    }
    if voices::load_store(Path::new(data)).is_on() {
        *cut = Some((id.to_string(), voices::cut(x, stretches)));
    }
}

fn arg(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

fn give(s: String) -> *mut c_char {
    // a NUL inside would end the string early: JSON escapes every one
    CString::new(s.replace('\0', ""))
        .unwrap_or_default()
        .into_raw()
}

/// f's JSON, or {"error": why}; a panic is an error too.
fn answer(f: impl FnOnce() -> Result<serde_json::Value, String>) -> *mut c_char {
    let v = match catch_unwind(AssertUnwindSafe(f)) {
        Ok(Ok(v)) => v,
        Ok(Err(why)) => json!({ "error": why }),
        Err(_) => json!({ "error": "Piquito stopped on an internal error" }),
    };
    give(v.to_string())
}

/// # Safety
///
/// s is null or a string one of these functions gave, freed once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pkapp_free_string(s: *mut c_char) {
    if !s.is_null() {
        drop(unsafe { CString::from_raw(s) });
    }
}

/// The engine's code for this processor ("neon-dp (ARMv8.2 NEON: SDOT
/// int8, fp32)"), for About's version line.
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_backend() -> *mut c_char {
    give(engine::backend())
}

/// The iPhone or iPad as Swift describes it (Editions.device): editions.rs's
/// Device, in JSON.
fn device(json: &str) -> Result<editions::Device, String> {
    serde_json::from_str(json).map_err(|err| format!("device: {err}"))
}

/// The catalog model name; why not, for one it doesn't list.
fn entry(name: &str) -> Result<&'static model::Entry, String> {
    model::any_entry(name).ok_or_else(|| format!("{name}: no such model"))
}

/// e's edition id; why not, for one it doesn't have.
fn edition(e: &'static model::Entry, id: &str) -> Result<&'static editions::Edition, String> {
    e.editions
        .iter()
        .find(|ed| ed.id == id)
        .ok_or_else(|| format!("{}: no edition {id}", e.name))
}

/// The catalog or retired model a model file copied in is, byte for byte,
/// by its size and SHA-256 (model::known_copy): {"name", "key", "file"},
/// file its whole .pkf's name in the models folder, or null. Models.open
/// puts such a copy where that model's download goes.
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_copy_of(bytes: u64, sha: *const c_char) -> *mut c_char {
    let sha = arg(sha);
    answer(|| {
        Ok(model::known_copy(bytes, &sha).map_or(
            serde_json::Value::Null,
            |e| json!({"name": e.name, "key": e.key, "file": e.whole().file}),
        ))
    })
}

/// The catalog for the languages someone speaks (languages, a JSON array
/// of codes, the first the one spoken most), in the order the screens list
/// it, each model with whether it is the recommended one and why, its
/// accuracy units in each language, its bolts and download here and
/// whether it would be slow here (editions::ranked).
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_ranked(
    dir: *const c_char,
    device: *const c_char,
    languages: *const c_char,
) -> *mut c_char {
    let (dir, device, languages) = (PathBuf::from(arg(dir)), arg(device), arg(languages));
    answer(|| {
        // the speeds the probe kept, where they hold here: read, never
        // measured, since a list may come before pkapp_adopt, which measures
        // after the records (probe::load)
        crate::probe::load(&dir);
        let d = self::device(&device)?.probed();
        let languages: Vec<String> =
            serde_json::from_str(&languages).map_err(|e| format!("languages: {e}"))?;
        let languages: Vec<&str> = languages.iter().map(String::as_str).collect();
        let list = editions::ranked(
            model::CATALOG,
            &languages,
            &d,
            &editions::Refusals::read(&dir),
        );
        Ok(json!(list))
    })
}

/// The models models.piquito.net serves, each as the core's view of it in
/// dir, the app's models folder, for device (editions::view;
/// docs/EDITIONS.md): the edition chosen, what runs, why the Neural Engine
/// refused the one that fits best, and the offer, whose files come with
/// their sizes, SHA-256s and addresses for URLSession (offer.parts). No
/// model is loaded for it.
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_catalog(dir: *const c_char, device: *const c_char) -> *mut c_char {
    let (dir, device) = (PathBuf::from(arg(dir)), arg(device));
    answer(|| {
        let d = self::device(&device)?;
        // and after them a retired model that runs here, with its
        // successor's name (retired_by): what runs until that is here
        let retired = model::retired_here(&dir).map(|r| (&r.entry, Some(r.by)));
        let views: Vec<serde_json::Value> = model::CATALOG
            .iter()
            .map(|e| (e, None))
            .chain(retired)
            .map(|(e, by)| (e, by, editions::view(&dir, e, &d)))
            .map(|(e, by, view)| {
                let mut v = serde_json::to_value(&view).unwrap_or_default();
                if let Some(o) = &view.offer {
                    let parts: Vec<serde_json::Value> = editions::parts(e)
                        .into_iter()
                        .filter(|p| o.files.contains(&p.file))
                        .map(|p| {
                            let mut x = json!(p);
                            x["url"] = json!(model::part_url(p));
                            x
                        })
                        .collect();
                    v["offer"]["parts"] = json!(parts);
                }
                if let Some(by) = by {
                    v["retired_by"] = json!(by);
                }
                v
            })
            .collect();
        Ok(json!(views))
    })
}

/// The models' credits for About's Models (build.rs's CREDITS, from
/// models.json): [{name, task, by, license, license_url, source, changes?,
/// notice?}].
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_credits() -> *mut c_char {
    give(model::CREDITS.to_string())
}

/// What About's bird sings when it is tapped (chirp.rs), as a WAV file's
/// bytes, *len of them: the core's own, never freed.
///
/// # Safety
/// len is a valid pointer to write to.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pkapp_chirp(len: *mut usize) -> *const u8 {
    let wav = crate::chirp::wav();
    unsafe { *len = wav.len() };
    wav.as_ptr()
}

/// The files in dir from before 0.9.6 given their records, and swaps cut
/// short finished (editions::adopt). Once a launch, off the main thread: a
/// whole .pkf takes about 2 s.
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_adopt(dir: *const c_char) {
    let dir = PathBuf::from(arg(dir));
    let _ = catch_unwind(|| editions::adopt(&dir));
    // then the speed probe, on this thread (Models.start's detached task,
    // never the main one), after the records so that it times an idle CPU,
    // and before Models.start's refresh, which ranks with it
    // (probe::measure)
    let _ = catch_unwind(|| crate::probe::measure(&dir));
}

/// How many answers the speed probe has given in this run
/// (probe::generation), 0 before the first: a model list ranked under an
/// older count is ranked again (Models.checkSpeeds).
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_speeds() -> u64 {
    crate::probe::generation()
}

/// name's file that URLSession brought, at got: checked against the
/// catalog's SHA-256 and put where it lands with its record (model::land,
/// editions::landing): in place, or beside the file it replaces until that
/// is let go (pkapp_settle). One that doesn't check is deleted. {"path"},
/// or {"error", "key", "detail"} with the catalog's key for the app's words.
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_land(
    dir: *const c_char,
    name: *const c_char,
    file: *const c_char,
    got: *const c_char,
) -> *mut c_char {
    let (dir, name, file, got) = (PathBuf::from(arg(dir)), arg(name), arg(file), arg(got));
    answer(|| {
        let e = entry(&name)?;
        let w = model::Wanted::named(&dir, e, &file)
            .ok_or_else(|| format!("{name} has no file {file}"))?;
        Ok(match model::land(&w, Path::new(&got)) {
            Ok(path) => json!({ "path": path }),
            Err(p) => json!({ "error": p.line(), "key": p.key, "detail": p.detail }),
        })
    })
}

/// Whether name has a download that checked and waits to be put in place
/// (editions::pending).
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_pending(dir: *const c_char, name: *const c_char) -> bool {
    let (dir, name) = (PathBuf::from(arg(dir)), arg(name));
    catch_unwind(|| model::any_entry(&name).is_some_and(|e| editions::pending(&dir, e)))
        .unwrap_or(false)
}

/// name's downloads that checked put in place over the files they replace,
/// a Core ML encoder unpacked over the one before (editions::settle). Only
/// while no engine holds name's files: the transcriber lets go of it first.
/// {} or {"error"}.
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_settle(dir: *const c_char, name: *const c_char) -> *mut c_char {
    let (dir, name) = (PathBuf::from(arg(dir)), arg(name));
    answer(|| {
        editions::settle(&dir, entry(&name)?)?;
        Ok(json!({}))
    })
}

/// pkapp_settle for what replaces nothing: a Core ML encoder unpacked where
/// none is in place, right after its download, with any engine running
/// (editions::settle_new). {} or {"error"}.
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_settle_new(dir: *const c_char, name: *const c_char) -> *mut c_char {
    let (dir, name) = (PathBuf::from(arg(dir)), arg(name));
    answer(|| {
        editions::settle_new(&dir, entry(&name)?)?;
        Ok(json!({}))
    })
}

/// The Neural Engine refused name's edition for why, here
/// (editions::refuse): its encoder goes either way, and the refusal is
/// recorded for device where the encoder was the catalog's. {"refused":
/// whether it was, as the refusals now say}: an Older encoder refused says
/// nothing of the catalog's, which Manage models then offers.
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_refuse(
    dir: *const c_char,
    name: *const c_char,
    id: *const c_char,
    device: *const c_char,
    why: *const c_char,
) -> *mut c_char {
    let (dir, name, id) = (PathBuf::from(arg(dir)), arg(name), arg(id));
    let (device, why) = (arg(device), arg(why));
    answer(|| {
        let e = entry(&name)?;
        let ed = edition(e, &id)?;
        let d = self::device(&device)?;
        editions::refuse(&dir, e, ed, &d, &why);
        let refused = editions::Refusals::read(&dir).holds(e, ed, &d).is_some();
        Ok(json!({ "refused": refused }))
    })
}

/// A transcription finished on name's edition with the model file at
/// model; the whole .pkf deleted once the Neural Engine's edition has run
/// from its own slim file (editions::ran). Whether it was.
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_ran(
    dir: *const c_char,
    name: *const c_char,
    id: *const c_char,
    model: *const c_char,
) -> bool {
    let (dir, name, id, model) = (PathBuf::from(arg(dir)), arg(name), arg(id), arg(model));
    catch_unwind(|| {
        entry(&name)
            .and_then(|e| Ok((e, edition(e, &id)?)))
            .is_ok_and(|(e, ed)| editions::ran(&dir, e, ed, Path::new(&model)))
    })
    .unwrap_or(false)
}

/// Every file of name's editions in dir, their records, parts and
/// replacements waiting, and its refusals (editions::remove_part, forget).
/// The engine lets go of it first.
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_delete(dir: *const c_char, name: *const c_char) {
    let (dir, name) = (PathBuf::from(arg(dir)), arg(name));
    let _ = catch_unwind(|| {
        if let Some(e) = model::any_entry(&name) {
            for p in editions::parts(e) {
                editions::remove_part(&dir, p);
            }
            editions::forget(&dir, e);
        }
    });
}

/// The model at path and a transcriber for it, on one thread a core (the
/// engine's choice among them), as the window's: {"handle", "name",
/// "encoder": whether the file holds one (not a slim one), "threads"}.
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_load(path: *const c_char) -> *mut c_char {
    let path = arg(path);
    answer(|| {
        let model = engine::Model::load(Path::new(&path))?;
        let asr = engine::Asr::new(&model, transcribe::threads_wanted())?;
        let about = json!({
            "name": model.name(),
            "encoder": model.has_encoder(),
            "threads": asr.threads(),
        });
        let handle = Box::into_raw(Box::new(Loaded { asr, model })) as usize as u64;
        let mut v = about;
        v["handle"] = json!(handle);
        Ok(v)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn pkapp_free(handle: u64) {
    if handle != 0 {
        drop(unsafe { Box::from_raw(handle as usize as *mut Loaded) });
    }
}

/// The encoder on the Neural Engine for handle's model: the compiled Core
/// ML model at path (a directory, NAME.mlmodelc), made from the model's own
/// checkpoint, loaded and run once on silence, so that a device that can't
/// run it says so here, with Core ML's reason, before any recording; NULL
/// for the model's own encoder again. {"slow"}: whether that run took over
/// twice the least it has on device (the device's JSON, Editions.device),
/// Core ML having put the encoder on the CPU (transcribe::ane_slow); or
/// {"error"}.
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_use_ane(
    handle: u64,
    path: *const c_char,
    device: *const c_char,
) -> *mut c_char {
    let path = (!path.is_null()).then(|| PathBuf::from(arg(path)));
    let device = arg(device);
    answer(|| {
        let l = unsafe { &mut *(handle as usize as *mut Loaded) };
        l.asr.use_ane(path.as_deref())?;
        let slow = match &path {
            Some(p) => transcribe::ane_slow(
                p.parent().unwrap_or(Path::new(".")),
                &self::device(&device)?.here,
                p,
                l.asr.ane_warm_seconds(),
            ),
            None => false,
        };
        Ok(json!({ "slow": slow }))
    })
}

/// The recording at path (name: what to call it in an error), read and
/// transcribed, as a Transcript's JSON; with diar, a pkapp_load_diarizer
/// handle (0 for none), who said what too, fed ahead in the same pass
/// (transcribe::Speakers), each segment one speaker's, with the speakers'
/// stretches. It is transcribed as AVFoundation reads it (PKT-41), as
/// Android's is: the reader on a thread of its own fills a Growing that the
/// transcription reads as it fills (transcribe::run_growing). audio(ctx,
/// seconds, a video's frame rate or 0, the loudness in audio::PEAKS slices,
/// their count) draws the strip: with each chunk over the length the track
/// gives and the slices read so far, and once more at the end with the
/// recording's own; update(ctx, fraction, the segments just done, in JSON)
/// after each chunk. All on this thread. Stopped (pkapp_stop) while it is
/// read, the reader stops at its next buffer and the transcript is what was
/// done, not complete. With voices, the folder of the recent list, a
/// complete transcript's speakers are cut for pkapp_hear (stash). language,
/// where it is not "", is told to a model that takes one (Transcribe again);
/// clean, a model that writes both ways asked for clean (engine::style_for).
/// others, the languages another model here transcribes (Core.catalog's
/// beside), comma-separated, "" for none: a recording that begins in one of
/// them ends the run as soon as that is known, nothing of it said, and the
/// answer is {"other": its language}, for that model to transcribe
/// (transcribe::Opening).
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_transcribe(
    handle: u64,
    diar: u64,
    path: *const c_char,
    name: *const c_char,
    voices: *const c_char,
    language: *const c_char,
    others: *const c_char,
    clean: bool,
    ctx: *mut c_void,
    audio_fn: extern "C" fn(*mut c_void, f64, f64, *const u8, usize),
    update_fn: extern "C" fn(*mut c_void, f64, *const c_char),
) -> *mut c_char {
    let path = PathBuf::from(arg(path));
    let name = arg(name);
    let voices = arg(voices);
    let language = arg(language);
    let mut opening = transcribe::Opening::of(arg(others).split(',').filter(|l| !l.is_empty()));
    answer(|| {
        let l = unsafe { &mut *(handle as usize as *mut Loaded) };
        // Transcribe again's language, told to a model that takes one; "" for
        // each chunk's own; and the style. Set every run so that what one run
        // was told is not the next one's.
        l.asr.set_ask(
            &l.model,
            (!language.is_empty()).then_some(language.as_str()),
            clean,
        );
        let mut d = (diar != 0).then(|| unsafe { &mut *(diar as usize as *mut DiarLoaded) });
        // the diarizer's model's name, which the JSON names
        let heard_by = d.as_ref().map(|d| d.model.name()).unwrap_or_default();
        // what makes the transcript, which the JSON names: the engine, the
        // models and what they are asked
        let made = format::Made::of(&l.model, &l.asr);
        let made_by = d.as_ref().map(|d| format::Named::of(&d.model));
        let mut speakers = d.as_mut().map(|d| {
            transcribe::Speakers::new(&d.model, &mut d.diar)
                .off_when(|| QUIET.load(Ordering::Relaxed))
        });
        STOP.store(false, Ordering::Relaxed);
        QUIET.store(false, Ordering::Relaxed);
        let fps = decode::frame_rate(&path).unwrap_or(0.0);
        let x = engine::Growing::new();
        let (run, decoded) = std::thread::scope(|sc| {
            let decoder = sc.spawn(|| decode::decode_into(&path, &x));
            // the waveform as the reader passes it, over the length the
            // track gives until the end, said with each chunk
            let mut rising: Option<audio::Rising> = None;
            let run = transcribe::run_growing(
                &l.model,
                &mut l.asr,
                &x,
                opening.as_mut(),
                speakers.as_mut(),
                |done, segs| {
                    let estimate = x.estimate();
                    let r =
                        rising.get_or_insert_with(|| audio::Rising::new(estimate, audio::PEAKS));
                    if let Ok(new) = x.slice(r.seen(), x.len()) {
                        r.add(&new);
                    }
                    let peaks = r.peaks();
                    let duration = estimate as f64 / decode::RATE as f64;
                    audio_fn(ctx, duration, fps, peaks.as_ptr(), peaks.len());
                    let segs = CString::new(
                        serde_json::to_string(segs)
                            .unwrap_or_default()
                            .replace('\0', ""),
                    )
                    .unwrap_or_default();
                    update_fn(ctx, done, segs.as_ptr());
                },
                || {
                    let stop = STOP.load(Ordering::Relaxed);
                    if stop {
                        x.cancel();
                    }
                    stop
                },
            );
            // the transcription failed, or is another model's: the reader
            // goes no further
            if run.is_err() || opening.as_ref().is_some_and(|o| o.other.is_some()) {
                x.cancel();
            }
            // the reader ends x whatever happens, so this returns
            let decoded = decoder.join().unwrap_or(Err(decode::DecodeError::Stopped));
            (run, decoded)
        });
        // the reader's trouble before the transcription's: a file that can't
        // be read, its words' key and what said so, for the app's catalog to
        // word (Words.swift), the line for a log
        match decoded {
            Ok(()) | Err(decode::DecodeError::Stopped) => {}
            Err(e) => {
                let p = e.problem();
                let line = if name.is_empty() {
                    p.line()
                } else {
                    format!("{name}: {}", p.line())
                };
                return Ok(json!({ "error": line, "key": p.key, "detail": p.detail }));
            }
        }
        if let Some(l) = opening.and_then(|o| o.other) {
            return Ok(json!({ "other": l }));
        }
        // stopped before the reader's end: the length the track gives, and
        // the waveform as far as it got
        let length = x.estimate();
        let whole = x.ended();
        let x = x.into_vec();
        let duration = length as f64 / decode::RATE as f64;
        let peaks = match whole {
            true => audio::peaks(&x, audio::PEAKS),
            false => {
                let mut r = audio::Rising::new(length, audio::PEAKS);
                r.add(&x);
                r.peaks()
            }
        };
        audio_fn(ctx, duration, fps, peaks.as_ptr(), peaks.len());
        let (segments, marks, complete) = run?;
        let language = transcribe::language_of(&l.model.name(), &segments).unwrap_or_default();
        // the diarizer, where it heard the whole recording: not where the
        // switch went off before the end
        let (diarizer, made_by) = match speakers.as_ref().is_some_and(|s| s.heard) {
            true => (heard_by, made_by),
            false => (String::new(), None),
        };
        let t = Transcript {
            duration,
            complete,
            model: l.model.name(),
            segments,
            names: Vec::new(),
            stretches: speakers.map(|s| s.stretches).unwrap_or_default(),
            diarizer,
            hidden: false,
            language,
            marks,
            made: Some(format::Made {
                diarizer: made_by,
                ..made
            }),
        };
        // its speakers' clips, while the audio is here: heard once the
        // transcript is kept and shown (pkapp_keep, pkapp_hear)
        let heard = complete && whole && !t.diarizer.is_empty();
        stash(if heard { &voices } else { "" }, "", &x, &t.stretches);
        serde_json::to_value(&t).map_err(|e| e.to_string())
    })
}

/// The transcription running ends before its next chunk.
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_stop() {
    STOP.store(true, Ordering::Relaxed);
}

/// The transcription running goes on without its speakers from its next
/// chunk, its transcript as one made without them.
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_quiet() {
    QUIET.store(true, Ordering::Relaxed);
}

fn parse(transcript: *const c_char) -> Result<Transcript, String> {
    serde_json::from_str(&arg(transcript)).map_err(|e| e.to_string())
}

/// A Transcript's JSON as a file of the kind ext names (txt, md, srt, vtt,
/// json), the desktop's; times puts each sentence's time before it in txt
/// and md, and speakers each turn's name, where the switch shows them;
/// called, a JSON array, what the screen calls each speaker unnamed
/// (format::Transcript). {"text"}.
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_format(
    transcript: *const c_char,
    ext: *const c_char,
    name: *const c_char,
    times: bool,
    speakers: bool,
    called: *const c_char,
) -> *mut c_char {
    let (ext, name, called) = (arg(ext), arg(name), format::called(&arg(called)));
    answer(|| {
        let t = parse(transcript)?;
        let text = format::text(&t.formatted(&name, speakers, &called), &ext, times)?;
        Ok(json!({ "text": text }))
    })
}

/// The speaker models the app offers, a set (model::speaker_set: the
/// diarizer, and where the build has one the model that recognizes a
/// speaker across recordings), for the speakers' switch, Manage models and
/// URLSession: {"offer": {name, license, file: the diarizer's, have:
/// whether the whole set is in dir, the models folder, some: whether part
/// of it is and the rest is to come (an update of the app added to the
/// set), parts: the files still to download, each {file, bytes, url},
/// bytes: theirs together, or the set's once it is all here, kept: what a
/// download that stopped kept of them}}, or {"offer": null} where this
/// build offers none.
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_diarizer(dir: *const c_char) -> *mut c_char {
    let dir = PathBuf::from(arg(dir));
    answer(|| {
        let offer = model::DIARIZER.map(|d| {
            let wanted = model::speakers_wanted(&dir);
            let file = |w: &model::Wanted| {
                w.dst
                    .file_name()
                    .map(|f| f.to_string_lossy().into_owned())
                    .unwrap_or_default()
            };
            let bytes: u64 = match wanted.is_empty() {
                true => model::speaker_set().iter().map(|d| d.model.bytes).sum(),
                false => wanted.iter().map(|w| w.bytes).sum(),
            };
            json!({
                "name": d.name,
                "license": d.license,
                "file": d.model.file,
                "bytes": bytes,
                "parts": wanted
                    .iter()
                    .map(|w| json!({ "file": file(w), "bytes": w.bytes, "url": w.url }))
                    .collect::<Vec<_>>(),
                "kept": wanted.iter().map(|w| w.partial()).sum::<u64>(),
                "have": wanted.is_empty(),
                "some": !wanted.is_empty() && wanted.len() < model::speaker_set().len(),
            })
        });
        Ok(json!({ "offer": offer }))
    })
}

/// One of the speaker models' files, file, that URLSession brought, at got:
/// checked against the catalog's SHA-256 and put in place in dir
/// (model::land), as pkapp_land puts a model's. {"path"}, or {"error",
/// "key", "detail"}.
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_land_diarizer(
    dir: *const c_char,
    file: *const c_char,
    got: *const c_char,
) -> *mut c_char {
    let (dir, file, got) = (PathBuf::from(arg(dir)), arg(file), arg(got));
    answer(|| {
        let w = model::speakers_wanted(&dir)
            .into_iter()
            .find(|w| {
                w.dst
                    .file_name()
                    .is_some_and(|f| f.to_string_lossy() == file)
            })
            .ok_or("this build offers no such speaker model")?;
        Ok(match model::land(&w, Path::new(&got)) {
            Ok(path) => json!({ "path": path }),
            Err(p) => json!({ "error": p.line(), "key": p.key, "detail": p.detail }),
        })
    })
}

/// The speaker model's files in dir deleted for Manage models
/// (model::delete_diarizer): the model and what a download of it kept, or
/// with part what the download kept alone. Nothing may have it loaded.
/// {} or {"error"}.
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_delete_diarizer(dir: *const c_char, part: bool) -> *mut c_char {
    let dir = PathBuf::from(arg(dir));
    answer(|| {
        if let Some(d) = model::DIARIZER {
            model::delete_diarizer(&dir, &d, part)?;
        }
        Ok(json!({}))
    })
}

/// The diarizer's model at path and a diarizer for it, on the threads its
/// race kept before on device (the device's JSON, Editions.device;
/// DiarLoaded::load): {"handle"}, for pkapp_transcribe and
/// pkapp_find_speakers, let go with pkapp_free_diarizer, which keeps what a
/// race kept.
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_load_diarizer(path: *const c_char, device: *const c_char) -> *mut c_char {
    let (path, device) = (arg(path), arg(device));
    answer(|| {
        let loaded = DiarLoaded::load(Path::new(&path), &device)?;
        let handle = Box::into_raw(Box::new(loaded)) as usize as u64;
        Ok(json!({ "handle": handle }))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn pkapp_free_diarizer(handle: u64) {
    if handle != 0 {
        drop(unsafe { Box::from_raw(handle as usize as *mut DiarLoaded) });
    }
}

/// Who said what in a finished transcript (a Transcript's JSON), from its
/// recording at path, without transcribing it again (transcribe::find): the
/// transcript with each segment one speaker's, its speakers' stretches and
/// no names yet. done(ctx, fraction of the recording heard, the bar so far)
/// a whole percent at a time, on this thread: the bar's JSON is the
/// stretches ended since the last ("closed") and those going ("open"), as
/// transcribe::SoFar has them, and "again" where the bar started over:
/// "closed" then all of it, in place of what the caller has. A recording that can't be read answers as
/// pkapp_transcribe's does. With data, the folder of the recent list, and
/// id, the transcript's place on it: the names its speakers were given by
/// hand before, if they were found before (voices::carry, as the window's
/// find), the transcript kept there with its speakers, and their clips cut
/// for pkapp_hear (stash).
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_find_speakers(
    diar: u64,
    path: *const c_char,
    name: *const c_char,
    transcript: *const c_char,
    data: *const c_char,
    id: *const c_char,
    ctx: *mut c_void,
    done_fn: extern "C" fn(*mut c_void, f64, *const c_char),
) -> *mut c_char {
    let path = PathBuf::from(arg(path));
    let name = arg(name);
    let (data, id) = (arg(data), arg(id));
    answer(|| {
        let d = unsafe { &mut *(diar as usize as *mut DiarLoaded) };
        let heard_by = d.model.name();
        let named = format::Named::of(&d.model);
        let mut t = parse(transcript)?;
        // the recording as AVFoundation reads it, the diarizer hearing it
        // as it fills (transcribe::find_growing), as Android's: the meter
        // moves from the start, where the audio was 3 s read first, and a
        // 10:40 video's speakers are found in 9.4 to 9.8 s for 10.4 to
        // 10.8 (an iPhone 16e, two runs each, 2026-11-20; the same
        // speakers and stretches)
        let x = engine::Growing::new();
        let segments = std::mem::take(&mut t.segments);
        let (mut shown, mut sent) = (0, transcribe::Sent::default());
        let tell = |done: f64, bar: &transcribe::SoFar| {
            let pct = (done * 100.0) as u32;
            if pct <= shown {
                return;
            }
            shown = pct;
            // the bar's stretches ended since the last, and those going, as
            // the window's find has them (main.rs, Finding): all of them,
            // "again", where the bar started over
            let (again, closed) = sent.more(bar);
            let json = json!({ "closed": closed, "open": &bar.open, "again": again }).to_string();
            let json = CString::new(json.replace('\0', "")).unwrap_or_default();
            done_fn(ctx, done, json.as_ptr());
        };
        let (found, decoded) = std::thread::scope(|sc| {
            let decoder = sc.spawn(|| decode::decode_into(&path, &x));
            let found = transcribe::find_growing(&d.model, &mut d.diar, &x, segments, tell);
            // the diarizer failed: the decoder goes no further
            if found.is_err() {
                x.cancel();
            }
            // the decoder ends x whatever happens, so this returns
            let decoded = decoder.join().unwrap_or(Err(decode::DecodeError::Stopped));
            (found, decoded)
        });
        // the decoder's trouble before the diarizer's: a recording that
        // could not be read answers as pkapp_transcribe's does
        match decoded {
            Ok(()) | Err(decode::DecodeError::Stopped) => {}
            Err(e) => {
                let p = e.problem();
                let line = if name.is_empty() {
                    p.line()
                } else {
                    format!("{name}: {}", p.line())
                };
                return Ok(json!({ "error": line, "key": p.key, "detail": p.detail }));
            }
        }
        let (mut segments, mut stretches) = found?;
        let whole = x.ended();
        let x = x.into_vec();
        // the names its speakers had, if they were found before, and the
        // transcript kept with them here, as the window's find keeps it
        // (main.rs, speakers_of): kept by pkapp_keep_speakers, names that
        // moved from one number to another would read as given by hand
        let old = match data.is_empty() {
            true => None,
            false => recent::load(Path::new(&data), &id).ok(),
        };
        let names = old
            .as_ref()
            .map(|old| voices::carry(Path::new(&data), old, &id, &mut segments, &mut stretches))
            .unwrap_or_default();
        // named though it found no one: the JSON's "speakers": []
        t.diarizer = heard_by;
        if let Some(m) = t.made.as_mut() {
            m.diarizer = Some(named.clone());
        }
        t.segments = segments;
        t.stretches = stretches;
        t.names = names;
        // found because they were asked for: shown
        t.hidden = false;
        if let Some(mut k) = old {
            k.segments = t.segments.clone();
            k.names = t.names.clone();
            k.stretches = t.stretches.clone();
            k.diarizer = t.diarizer.clone();
            if let Some(m) = k.made.as_mut() {
                m.diarizer = Some(named);
            }
            k.hidden = false;
            recent::replace(Path::new(&data), &k).map_err(|p| p.line())?;
            stash(if whole { &data } else { "" }, &id, &x, &t.stretches);
        }
        serde_json::to_value(&t).map_err(|e| e.to_string())
    })
}

/// A kept transcript's speakers as transcript (a Transcript's JSON) has
/// them now, found or changed on the screen: its segments, names, stretches
/// and diarizer in place of the ones it was kept with, as android.rs's
/// keepSpeakers keeps them. A speaker named by hand is saved as that
/// person, or told to be them, and the people recognized wherever else they
/// speak (voices::renamed_by_hand, as the window's set_speakers):
/// {"changed": the transcripts whose names that changed, each {recent,
/// names, proposed}}, or {"error"}.
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_keep_speakers(
    data: *const c_char,
    id: *const c_char,
    transcript: *const c_char,
) -> *mut c_char {
    let (data, id) = (PathBuf::from(arg(data)), arg(id));
    answer(|| {
        let t = parse(transcript)?;
        let mut k = recent::load(&data, &id).map_err(|p| p.line())?;
        let (old, new) = (std::mem::take(&mut k.names), t.names.clone());
        k.segments = t.segments;
        k.names = t.names;
        k.stretches = t.stretches;
        k.diarizer = t.diarizer;
        k.hidden = t.hidden;
        recent::replace(&data, &k).map_err(|p| p.line())?;
        let changed = match old != new && model::EMBEDDER.is_some() {
            true => voices::renamed_by_hand(&data, &id, &old, &new)?,
            false => Vec::new(),
        };
        Ok(json!({ "changed": changed }))
    })
}

/// unreadable where the list can't be read (recent::read): the screen
/// shows none and lets go of nothing for not being on it (Recents.prune).
fn listed(data: &Path) -> serde_json::Value {
    match recent::read(data) {
        Ok(items) => json!({ "items": items }),
        Err(_) => json!({ "items": [], "unreadable": true }),
    }
}

/// The recent list (recent.rs), newest first: {"items"}. data is the app's
/// folder for it (Recents.data), which iOS backs up, as it does the
/// settings.
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_recent(data: *const c_char) -> *mut c_char {
    let data = PathBuf::from(arg(data));
    answer(|| Ok(listed(&data)))
}

/// A finished transcript at the top of the recent list, in place of an
/// earlier one of the same file: item is recent.rs's Item, as JSON,
/// transcript what pkapp_transcribe gave, peaks its loudness. The names
/// the file's speakers were given by hand in the transcript this one takes
/// the place of are this one's (voices::carry, as the window's job). The
/// list after, {"items"}, and where names were carried, the transcript's
/// speakers with them: {"carried": {segments, names, stretches}}. With
/// again (Transcribe again), the transcript it takes the place of is kept
/// in it as its newest earlier version, where the file has not changed
/// since, and {"opened": the transcript as pkapp_open_recent gives it}.
///
/// # Safety
///
/// peaks is null or n bytes the caller holds for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pkapp_keep(
    data: *const c_char,
    item: *const c_char,
    transcript: *const c_char,
    peaks: *const u8,
    n: usize,
    again: bool,
) -> *mut c_char {
    let (data, item) = (PathBuf::from(arg(data)), arg(item));
    let peaks = if peaks.is_null() {
        Vec::new()
    } else {
        unsafe { std::slice::from_raw_parts(peaks, n) }.to_vec()
    };
    answer(|| {
        let item: recent::Item = serde_json::from_str(&item).map_err(|e| e.to_string())?;
        let t = parse(transcript)?;
        let (mut segments, mut stretches) = (t.segments, t.stretches);
        let names = match stretches.is_empty() || model::EMBEDDER.is_none() {
            true => t.names,
            false => recent::list(&data)
                .into_iter()
                .find(|i| i.path == item.path && i.id != item.id)
                .and_then(|i| recent::load(&data, &i.id).ok())
                .map(|old| voices::carry(&data, &old, &item.id, &mut segments, &mut stretches))
                .unwrap_or_default(),
        };
        let carried = (!names.is_empty())
            .then(|| json!({ "segments": segments, "names": names, "stretches": stretches }));
        // the clips cut from it are this transcript's (pkapp_hear)
        if let Some((of, _)) = CUT.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            if of.is_empty() {
                *of = item.id.clone();
            }
        }
        let old = again
            .then(|| {
                recent::list(&data)
                    .into_iter()
                    .find(|i| i.path == item.path && i.id != item.id)
            })
            .flatten()
            .and_then(|i| recent::load(&data, &i.id).ok())
            .filter(|o| !o.item.changed(item.size, item.modified));
        let mut t = recent::Transcript {
            item,
            peaks,
            segments,
            names,
            stretches,
            diarizer: t.diarizer,
            hidden: t.hidden,
            marks: t.marks,
            language: t.language,
            made: t.made,
            versions: Vec::new(),
            passages: Vec::new(),
        };
        if let Some(old) = &old {
            t.keep(old);
        }
        recent::add(&data, &t)?;
        let mut out = listed(&data);
        if let Some(c) = carried {
            out["carried"] = c;
        }
        if again {
            out["opened"] = recent::opened(t);
        }
        Ok(out)
    })
}

/// A transcript of the recent list as recent.rs keeps it: its Item's
/// fields, its loudness (peaks) and its segments.
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_open_recent(data: *const c_char, id: *const c_char) -> *mut c_char {
    let (data, id) = (PathBuf::from(arg(data)), arg(id));
    answer(|| {
        let t = recent::load(&data, &id).map_err(|p| p.line())?;
        Ok(recent::opened(t))
    })
}

/// A transcript's earlier version n shown in its place, what it showed kept
/// where n was (recent::use_version): the transcript as pkapp_open_recent
/// gives it.
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_use_version(data: *const c_char, id: *const c_char, n: u32) -> *mut c_char {
    let (data, id) = (PathBuf::from(arg(data)), arg(id));
    answer(|| {
        let t = recent::use_version(&data, &id, n as usize).map_err(|p| p.line())?;
        Ok(recent::opened(t))
    })
}

/// Transcribe again for a passage (recent::hear_again): the transcript id
/// of the recent list in data, its words from start to end heard again by
/// the model loaded at handle, told language where it is not "", from the
/// recording at path; kept with the one before as an earlier version, and
/// given as pkapp_open_recent gives it. A recording that can't be read is
/// {"error", "key", "detail"}, as pkapp_transcribe says it.
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_hear_again(
    handle: u64,
    path: *const c_char,
    data: *const c_char,
    id: *const c_char,
    start: f64,
    end: f64,
    language: *const c_char,
) -> *mut c_char {
    let (path, data, id, language) = (
        PathBuf::from(arg(path)),
        PathBuf::from(arg(data)),
        arg(id),
        arg(language),
    );
    answer(|| {
        let l = unsafe { &mut *(handle as usize as *mut Loaded) };
        let mut t = recent::load(&data, &id).map_err(|p| p.line())?;
        let g = engine::Growing::new();
        if let Err(e) = decode::decode_into(&path, &g) {
            let p = e.problem();
            return Ok(json!({ "error": p.line(), "key": p.key, "detail": p.detail }));
        }
        let x = g.into_vec();
        // a passage in the transcript's own style, which the rest is in
        l.asr.set_ask(
            &l.model,
            (!language.is_empty()).then_some(language.as_str()),
            t.clean(),
        );
        recent::hear_again(&l.model, &mut l.asr, &x, &mut t, start, end)?;
        recent::put(&data, &t).map_err(|p| p.line())?;
        Ok(recent::opened(t))
    })
}

/// One transcript off the recent list; the file it was made from is not
/// touched. The list after.
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_forget(data: *const c_char, id: *const c_char) -> *mut c_char {
    let (data, id) = (PathBuf::from(arg(data)), arg(id));
    answer(|| {
        recent::remove(&data, &id)?;
        voices::prune(&data);
        Ok(listed(&data))
    })
}

/// The recent list emptied, once the person says so.
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_clear_recent(data: *const c_char) {
    let data = PathBuf::from(arg(data));
    let _ = catch_unwind(AssertUnwindSafe(|| {
        recent::clear(&data);
        voices::prune(&data);
    }));
}

/// A transcript's file found again, at path, with its size and its last
/// change in seconds since 1970, in place of the ones it was kept with
/// (recent::relink). The list after.
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_relink(
    data: *const c_char,
    id: *const c_char,
    path: *const c_char,
    size: u64,
    modified: u64,
) -> *mut c_char {
    let (data, id, path) = (PathBuf::from(arg(data)), arg(id), PathBuf::from(arg(path)));
    answer(|| {
        recent::relink(&data, &id, &path, size, modified)?;
        Ok(listed(&data))
    })
}

/// What a model file that pkapp_load refused for why means to its user, as
/// the catalog's key ("model_file.not_model"), for the app's words, as the
/// window words it (model::trouble): {"key"}.
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_trouble(why: *const c_char) -> *mut c_char {
    let why = arg(why);
    answer(|| Ok(json!({ "key": model::trouble(&why) })))
}

/// The speakers of transcript id heard, after it is kept and shown: the
/// clips pkapp_transcribe or pkapp_find_speakers cut from its recording
/// embedded with the model in dir, the models folder, and kept, and each
/// speaker recognized (voices::hear). {"names", "proposed"} where that
/// named someone, the transcript's names then and the speakers whose names
/// were recognized; {} where it named no one, no clips wait for id, or
/// the model is not here. Seconds, off the main thread.
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_hear(
    data: *const c_char,
    dir: *const c_char,
    id: *const c_char,
) -> *mut c_char {
    let (data, dir, id) = (PathBuf::from(arg(data)), PathBuf::from(arg(dir)), arg(id));
    answer(|| {
        let cut = {
            let mut c = CUT.lock().unwrap_or_else(|e| e.into_inner());
            match c.as_ref().is_some_and(|(of, _)| *of == id) {
                true => c.take().map(|(_, cut)| cut),
                false => None,
            }
        };
        let (Some(cut), Some(e)) = (cut, model::EMBEDDER) else {
            return Ok(json!({}));
        };
        let path = dir.join(e.model.file);
        if !path.is_file() {
            return Ok(json!({}));
        }
        let model = engine::Model::load(&path)?;
        // the library's threads (pk_embed_new: a phone's prime and big
        // cores, eight at most): a Galaxy S24's six take 106 ms a clip of
        // 4 s where two take 194, and a recording has 24 clips at most
        let mut embed = engine::Embed::new(&model, 0)?;
        let r = voices::hear(&data, &id, cut, &mut embed)?;
        voices::prune(&data);
        Ok(match r {
            Some(r) => json!({ "names": r.names, "proposed": r.proposed }),
            None => json!({}),
        })
    })
}

/// Saved speakers (voices.rs): {"offered": whether this build recognizes
/// speakers across recordings at all, "on": whether it is turned on,
/// "people": each {id, name, transcripts, voices: [{id, audio, file}]}, by
/// name}.
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_voices(data: *const c_char) -> *mut c_char {
    let data = PathBuf::from(arg(data));
    answer(|| {
        let (on, people) = voices::list(&data);
        Ok(json!({ "offered": model::EMBEDDER.is_some(), "on": on, "people": people }))
    })
}

/// What a change to the saved speakers changed of the transcripts' names,
/// for the one on the screen: {"changed": [{recent, names, proposed}]}.
fn changed(r: Result<Vec<voices::Renamed>, String>) -> Result<serde_json::Value, String> {
    Ok(json!({ "changed": r? }))
}

/// Recognizing speakers turned on or off (voices::set_on).
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_voices_on(data: *const c_char, on: bool) -> *mut c_char {
    let data = PathBuf::from(arg(data));
    answer(|| changed(voices::set_on(&data, on)))
}

/// A saved person renamed; to another person's name, the two made one
/// (voices::rename_person).
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_voice_rename(
    data: *const c_char,
    person: *const c_char,
    name: *const c_char,
) -> *mut c_char {
    let (data, person, name) = (PathBuf::from(arg(data)), arg(person), arg(name));
    answer(|| changed(voices::rename_person(&data, &person, &name)))
}

/// A saved person forgotten (voices::delete_person).
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_voice_forget(data: *const c_char, person: *const c_char) -> *mut c_char {
    let (data, person) = (PathBuf::from(arg(data)), arg(person));
    answer(|| changed(voices::delete_person(&data, &person)))
}

/// Every saved voice let go, the people and each transcript's clips
/// (voices::delete_all). {}.
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_voices_delete_all(data: *const c_char) -> *mut c_char {
    let data = PathBuf::from(arg(data));
    answer(|| {
        voices::delete_all(&data)?;
        Ok(json!({}))
    })
}

/// One voice of a person's several let go (voices::remove_voice). {}.
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_voice_remove(
    data: *const c_char,
    person: *const c_char,
    voice: *const c_char,
) -> *mut c_char {
    let (data, person, voice) = (PathBuf::from(arg(data)), arg(person), arg(voice));
    answer(|| {
        voices::remove_voice(&data, &person, &voice)?;
        Ok(json!({}))
    })
}

/// An id of this app's making: digits, and so a file name's part.
fn digits(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit())
}

/// A saved voice's clip, a WAV to play: {"path"}, or {"error"} where it is
/// not there.
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_voice_wav(data: *const c_char, voice: *const c_char) -> *mut c_char {
    let (data, voice) = (PathBuf::from(arg(data)), arg(voice));
    answer(|| {
        let p = voices::sample_wav(&data, &voice);
        match digits(&voice) && p.is_file() {
            true => Ok(json!({ "path": p })),
            false => Err("no clip of this voice".into()),
        }
    })
}

/// {"updating": whether pkapp_hear will first make the saved voices again
/// for this build's embedder (voices::updating)}.
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_voices_updating(data: *const c_char) -> *mut c_char {
    let data = PathBuf::from(arg(data));
    answer(|| {
        let on = model::EMBEDDER.is_some_and(|e| voices::updating(&data, e.name));
        Ok(json!({ "updating": on }))
    })
}

/// Transcript id's speakers as they were heard: {"speakers": those with a
/// clip to play, "proposed": those whose names were recognized}.
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_heard(data: *const c_char, id: *const c_char) -> *mut c_char {
    let (data, id) = (PathBuf::from(arg(data)), arg(id));
    answer(|| {
        if !digits(&id) {
            return Ok(json!({ "speakers": [], "proposed": [] }));
        }
        Ok(json!({
            "speakers": voices::heard_speakers(&data, &id),
            "proposed": voices::proposed(&data, &id),
        }))
    })
}

/// Speaker n of transcript id as they were heard in it, a WAV to play:
/// {"path"}, or {"error"}.
#[unsafe(no_mangle)]
pub extern "C" fn pkapp_heard_wav(data: *const c_char, id: *const c_char, n: u32) -> *mut c_char {
    let (data, id) = (PathBuf::from(arg(data)), arg(id));
    answer(|| {
        let p = voices::heard_wav(&data, &id, n);
        match digits(&id) && p.is_file() {
            true => Ok(json!({ "path": p })),
            false => Err("no clip of this speaker".into()),
        }
    })
}
