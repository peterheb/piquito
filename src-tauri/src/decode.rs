//! A media file's audio as 16 kHz mono float samples.
//!
//! The engine's own reader (vendor/piquito, core/wav.h) reads WAV and AIFF on
//! every platform, so a server, a sandbox or a Windows without Media
//! Foundation (Server, the N editions) needs nothing more for them, and
//! Windows, whose Media Foundation has no AIFF reader, reads a Mac's AIFF.
//! Everything else goes to the media libraries macOS and Windows already
//! have (AVFoundation, Media Foundation: native/decode_*.{m,c}), and when
//! the OS cannot read a file and ffmpeg is installed, ffmpeg tries it;
//! Linux has no one media library, so there ffmpeg reads everything but
//! WAV and AIFF. PIQUITO_DECODER=ffmpeg
//! uses ffmpeg alone; PIQUITO_DECODER=os the OS alone.
//!
//! Each decoder hands over its samples at their own rate, and the same mix
//! (native/mix.h) brings them to one channel and 16 kHz, so a file reads the
//! same whichever decoder read it. Where the decoders start a file's sound
//! in different places, its samples are cut to one start: an MP4's by its
//! edit list (mp4.rs), an MP3's by its LAME tag (mp3.rs).

// Android reads every file through decode_fd, and none of the desktop's decoders
#![cfg_attr(target_os = "android", allow(dead_code))]

use crate::engine::Growing;
use crate::strings::Problem;
use std::env;
use std::ffi::{c_char, c_int, c_uint, c_void, CStr, CString};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const RATE: usize = 16000;
/// The extensions of the files the app offers to open, and piquito-cli bench
/// takes from a folder.
pub const MEDIA: &[&str] = &[
    "mp3", "mp4", "m4a", "m4v", "mov", "wav", "aac", "aif", "aiff", "caf", "flac", "ogg", "opus",
    "webm", "mkv", "wma", "wmv", "avi", "3gp", "amr",
];

#[derive(Debug)]
pub enum DecodeError {
    /// The file has no audio to transcribe.
    NoAudio,
    /// It could not be read: what happened, as the catalog's key
    /// (strings.rs), and what said so.
    Unreadable(&'static str, String),
    /// The same, where the words take values of their own: a format's name,
    /// ffmpeg's path.
    Worded(Problem),
    /// The reader was told to stop before the end (decode_fd's read, or
    /// decode_into's recording cancelled).
    Stopped,
}

const UNREADABLE: &str = "decode.unreadable";
/// What ffmpeg, which reads nearly every format there is, cannot open as
/// media at all. The OS's media libraries say nothing so clear: Windows'
/// MF_E_UNSUPPORTED_BYTESTREAM_TYPE is also an Ogg file it has no reader
/// for, which ffmpeg reads.
const NOT_MEDIA: &str = "decode.not_media";
/// The Mac's AVFoundation stopped part way through a file that ffmpeg is
/// there to read (decode_into): never shown, the job reads it again.
const PARTIAL: &str = "decode.partial";

impl DecodeError {
    pub fn problem(&self) -> Problem {
        match self {
            DecodeError::NoAudio => Problem::new("decode.no_audio"),
            DecodeError::Unreadable(key, detail) => Problem::new(key).detail(detail),
            DecodeError::Worded(p) => p.clone(),
            // a stop the app asked for, which it says as a stop, never as
            // a problem (android.rs, transcribe)
            DecodeError::Stopped => Problem::new("problem.unexpected").detail("stopped"),
        }
    }

    /// In a line, in English, for piquito-cli.
    pub fn message(&self) -> String {
        self.problem().line()
    }
}

#[cfg(not(target_os = "android"))]
pub fn decode(path: &Path) -> Result<Vec<f32>, DecodeError> {
    // the window queues only files that are there, so this is one moved
    // while it waited; Windows' own words for it are "(0x80070002)"
    if !path.is_file() {
        return Err(DecodeError::Unreadable("decode.not_found", String::new()));
    }
    let forced = env::var("PIQUITO_DECODER")
        .unwrap_or_default()
        .to_lowercase();
    if forced != "ffmpeg" && forced != "os" {
        // more than two channels go to a reader that knows their speakers:
        // the OS's, where it has one, else ffmpeg, if it is there; asked
        // only then, since asking Windows loads Media Foundation
        let other = || {
            if cfg!(any(
                target_os = "macos",
                target_os = "ios",
                target_os = "windows"
            )) {
                os_decoder()
            } else {
                ffmpeg().is_some()
            }
        };
        if let Some(read) = decode_wav(path, other) {
            return read;
        }
    }
    if forced == "ffmpeg"
        || !cfg!(any(
            target_os = "macos",
            target_os = "ios",
            target_os = "windows"
        ))
    {
        return match ffmpeg() {
            Some(ff) => decode_ffmpeg(&ff, path),
            None => Err(DecodeError::Unreadable(
                "decode.needs_ffmpeg",
                String::new(),
            )),
        };
    }
    match decode_os(path) {
        Ok(x) => Ok(flac_cut(path, mp3_cut(path, edited(path, x), OS_READER))),
        Err(DecodeError::NoAudio) => Err(DecodeError::NoAudio),
        // decode_os is told no stop
        Err(DecodeError::Stopped) => Err(DecodeError::Stopped),
        Err(DecodeError::Unreadable(why, detail)) => match (forced.as_str(), ffmpeg()) {
            ("os", _) => Err(DecodeError::Unreadable(why, detail)),
            (_, None) => Err(no_ffmpeg(path, why, detail)),
            (_, Some(ff)) => decode_ffmpeg(&ff, path),
        },
        // decode_os words nothing itself
        Err(e) => Err(e),
    }
}

/// The same samples as decode's into `into` as AVFoundation reads them, for
/// the speakers of a transcript found while its recording is read
/// (transcribe::find_growing; ios.rs, pkapp_find_speakers): run on a thread
/// of its own while another reads `into`. AVFoundation hands them over a
/// buffer at a time, the track's length as the estimate till the end;
/// the engine's WAV reader in one push with the true length. The cuts decode
/// makes of the whole - an MP3's to where its sound starts, a FLAC's to its
/// STREAMINFO length - are made as the samples pass (Cut), so the two give
/// the same samples (into_is_whole checks it on the Mac). On success `into`
/// ends; on an error it fails, and on into.cancel() from outside, seen at
/// the next buffer, the read stops (DecodeError::Stopped).
#[cfg(any(target_os = "ios", target_os = "macos"))]
pub fn decode_into(path: &Path, into: &Growing) -> Result<(), DecodeError> {
    let r = fill_apple(path, into);
    match r {
        Ok(()) => into.end(),
        Err(DecodeError::Stopped) => into.cancel(),
        Err(_) => into.fail(),
    }
    r
}

/// AVFoundation's reading into `into`, as decode_into's; on the Mac, ffmpeg's
/// for a file AVFoundation won't open (MKV, WebM, WMA...), as decode falls
/// back. AVFoundation says so on opening the file, before it hands on a
/// sample, so the choice is made with `into` still empty; one that fails
/// after it has handed some on is that file's error, as decode's would be
/// (the samples it gave are no use to ffmpeg's). ffmpeg's are pushed once
/// it has read them all: the formats it is there for are the rare ones.
/// PIQUITO_DECODER as decode has it.
#[cfg(any(target_os = "ios", target_os = "macos"))]
fn fill_apple(path: &Path, into: &Growing) -> Result<(), DecodeError> {
    #[cfg(target_os = "macos")]
    {
        let forced = env::var("PIQUITO_DECODER")
            .unwrap_or_default()
            .to_lowercase();
        if forced == "ffmpeg" {
            return push_whole(into, decode(path));
        }
        match fill_os(path, into) {
            // AVFoundation stopped part way, as it does on a file cut short
            // ("Invalid sample cursor"): what it read, as a file cut short
            // gives what it has by ffmpeg and the engine's WAV reader
            Err(DecodeError::Unreadable(_, detail)) if !into.is_empty() => match ffmpeg() {
                // ffmpeg reads further into such a file (29.6 s of the media
                // matrix's m4a-cut-short, where AVFoundation gave 16.7): the
                // job starts again with it (main.rs, job), as decode reads it
                Some(_) if forced != "os" => Err(DecodeError::Unreadable(PARTIAL, detail)),
                _ => {
                    eprintln!(
                        "piquito: {}: read to where it stopped: {detail}",
                        path.display()
                    );
                    Ok(())
                }
            },
            Err(DecodeError::Unreadable(why, detail)) if forced != "os" => match ffmpeg() {
                Some(ff) => push_whole(into, decode_ffmpeg(&ff, path)),
                None => Err(no_ffmpeg(path, why, detail)),
            },
            r => r,
        }
    }
    // an iPhone has no ffmpeg: a file AVFoundation stops reading part way,
    // as it does one cut short, gives what it read, as a file cut short
    // does by the engine's WAV reader
    #[cfg(target_os = "ios")]
    match fill_os(path, into) {
        Err(DecodeError::Unreadable(_, detail)) if !into.is_empty() => {
            eprintln!(
                "piquito: {}: read to where it stopped: {detail}",
                path.display()
            );
            Ok(())
        }
        r => r,
    }
}

/// The Mac's decode_into of a file AVFoundation stopped reading part way
/// (PARTIAL): ffmpeg's samples, read whole, as decode falls back to them.
#[cfg(target_os = "macos")]
pub fn decode_into_ffmpeg(path: &Path, into: &Growing) -> Result<(), DecodeError> {
    let r = match ffmpeg() {
        Some(ff) => push_whole(into, decode_ffmpeg(&ff, path)),
        None => Err(DecodeError::Unreadable(UNREADABLE, String::new())),
    };
    match r {
        Ok(()) => into.end(),
        Err(DecodeError::Stopped) => into.cancel(),
        Err(_) => into.fail(),
    }
    r
}

/// Whether decode_into stopped part way through a file that ffmpeg can read
/// whole, for the job to start again with decode_into_ffmpeg.
pub fn partial(e: &DecodeError) -> bool {
    matches!(e, DecodeError::Unreadable(k, _) if *k == PARTIAL)
}

/// A whole decode's samples into `into` in one push, the true length its
/// estimate (the desktop's).
#[cfg(not(any(target_os = "ios", target_os = "android")))]
fn push_whole(into: &Growing, x: Result<Vec<f32>, DecodeError>) -> Result<(), DecodeError> {
    let x = x?;
    into.set_estimate(x.len());
    into.push(&x);
    Ok(())
}

/// decode_into where no reader hands on samples as it goes (Windows' Media
/// Foundation and ffmpeg as decode runs them): the whole decode on the
/// reader's thread, so that the model loads meanwhile, pushed at its end.
#[cfg(not(any(target_os = "ios", target_os = "macos", target_os = "android")))]
pub fn decode_into(path: &Path, into: &Growing) -> Result<(), DecodeError> {
    let r = push_whole(into, decode(path));
    match r {
        Ok(()) => into.end(),
        Err(DecodeError::Stopped) => into.cancel(),
        Err(_) => into.fail(),
    }
    r
}

#[cfg(any(target_os = "ios", target_os = "macos"))]
fn fill_os(path: &Path, into: &Growing) -> Result<(), DecodeError> {
    if !path.is_file() {
        return Err(DecodeError::Unreadable("decode.not_found", String::new()));
    }
    if let Some(read) = decode_wav(path, os_decoder) {
        let x = read?;
        into.set_estimate(x.len());
        into.push(&x);
        return Ok(());
    }
    type Span = unsafe extern "C" fn(*mut c_void, f64);
    type Take = unsafe extern "C" fn(*mut c_void, *const f32, usize);
    type Stop = unsafe extern "C" fn(*mut c_void) -> c_int;
    extern "C" {
        fn pkapp_decode_os_into(
            path: *const c_char,
            rate: c_int,
            err: *mut c_char,
            errlen: usize,
            ctx: *mut c_void,
            span: Option<Span>,
            take: Option<Take>,
            stop: Option<Stop>,
        ) -> c_int;
    }
    struct To<'a> {
        into: &'a Growing,
        cut: Cut,
    }
    unsafe extern "C" fn span(ctx: *mut c_void, seconds: f64) {
        let to = unsafe { &mut *(ctx as *mut To) };
        let n = (seconds.max(0.0) * RATE as f64).round() as usize;
        to.into.set_estimate(to.cut.of(n));
    }
    unsafe extern "C" fn take(ctx: *mut c_void, y: *const f32, n: usize) {
        let to = unsafe { &mut *(ctx as *mut To) };
        let x = unsafe { std::slice::from_raw_parts(y, n) };
        to.cut.pass(x, to.into);
    }
    unsafe extern "C" fn stop(ctx: *mut c_void) -> c_int {
        let to = unsafe { &mut *(ctx as *mut To) };
        to.into.cancelled() as c_int
    }
    let limit = std::fs::File::open(path)
        .ok()
        .and_then(|mut f| flac_samples(&mut f));
    let mut to = To {
        into,
        cut: Cut::new(crate::mp3::edit(path, OS_READER), limit),
    };
    let c = CString::new(path.to_string_lossy().as_bytes())
        .map_err(|_| DecodeError::Unreadable(UNREADABLE, "bad file name".into()))?;
    let mut err = [0 as c_char; 512];
    let rc = unsafe {
        pkapp_decode_os_into(
            c.as_ptr(),
            RATE as c_int,
            err.as_mut_ptr(),
            err.len(),
            &mut to as *mut To as *mut c_void,
            Some(span),
            Some(take),
            Some(stop),
        )
    };
    match rc {
        0 if to.cut.read == 0 => Err(DecodeError::NoAudio),
        0 => Ok(()),
        -1 => Err(DecodeError::NoAudio),
        -3 => Err(DecodeError::Stopped),
        _ => {
            let why = unsafe { CStr::from_ptr(err.as_ptr()) }
                .to_string_lossy()
                .into_owned();
            Err(DecodeError::Unreadable(UNREADABLE, why))
        }
    }
}

/// decode's cuts of a whole recording, made of one that passes a buffer at
/// a time: an edit's (mp4::apply: its silence first, held to mp4's
/// LEAD_MAX, then the samples after its skip, as many as it keeps), then no
/// more than limit of what that leaves (flac_cut).
#[cfg(any(target_os = "ios", target_os = "macos"))]
struct Cut {
    lead: usize,
    skip: usize,
    keep: usize,
    limit: usize,
    /// the decoder's samples so far, and those handed on, the silence too
    read: usize,
    given: usize,
}

#[cfg(any(target_os = "ios", target_os = "macos"))]
impl Cut {
    fn new(e: Option<crate::mp4::Edit>, limit: Option<usize>) -> Cut {
        let rate = RATE as f64;
        let at = |s: f64| (s * rate).round() as usize;
        Cut {
            lead: e.map_or(0, |e| at(e.lead.clamp(0.0, crate::mp4::LEAD_MAX))),
            skip: e.map_or(0, |e| at(e.skip)),
            keep: e.and_then(|e| e.keep).map_or(usize::MAX, at),
            limit: limit.unwrap_or(usize::MAX),
            read: 0,
            given: 0,
        }
    }

    /// What n decoded samples come to.
    fn of(&self, n: usize) -> usize {
        self.lead
            .saturating_add(n.saturating_sub(self.skip).min(self.keep))
            .min(self.limit)
    }

    fn pass(&mut self, x: &[f32], into: &Growing) {
        if self.given == 0 && self.lead > 0 {
            let lead = self.lead.min(self.limit);
            into.push(&vec![0.0; lead]);
            self.given = lead;
        }
        // x is the decoder's samples from read; those wanted are from skip,
        // keep of them
        let from = self.skip.saturating_sub(self.read).min(x.len());
        let end = self.skip.saturating_add(self.keep);
        let to = end.saturating_sub(self.read).min(x.len());
        self.read += x.len();
        if from < to {
            let room = self.limit - self.given.min(self.limit);
            let y = &x[from..to];
            let y = &y[..y.len().min(room)];
            into.push(y);
            self.given += y.len();
        }
    }
}

/// the engine's WAV reader's account of a file (core/wav.h).
#[repr(C)]
struct PkWavInfo {
    rate: u32,
    channels: u32,
    format: u32,
    bytes: u32,
    frames: u64,
}

extern "C" {
    fn pk_wav_open(
        path: *const c_char,
        info: *mut PkWavInfo,
        err: *mut c_char,
        len: usize,
    ) -> *mut c_void;
    fn pk_wav_read_frames(w: *mut c_void, out: *mut f32, n: usize) -> usize;
    fn pk_wav_status(w: *const c_void, err: *mut c_char, len: usize) -> c_int;
    fn pk_wav_close(w: *mut c_void);
}

/// An open pk_wav, closed when dropped.
struct Close(*mut c_void);

impl Drop for Close {
    fn drop(&mut self) {
        unsafe { pk_wav_close(self.0) };
    }
}

/// A WAV or an AIFF, by the engine's reader: every format a recording comes in
/// (PCM, float, A-law and mu-law; WAV's extensible and RF64, AIFF-C's
/// uncompressed kinds), held to the library's
/// docs/MEMORY_SAFETY.md, and through the same mix as every other decoder's
/// samples. None for a file the reader does not open, which goes to the
/// OS's reader or ffmpeg as before. The reader names no speaker layout,
/// which is the usual one up to two channels; more than two go to the other
/// reader, which has the file's own, when there is one (`other`). A file
/// cut short gives what it has, as ffmpeg's does. On Windows the reader's
/// fopen takes the UTF-8 name through the manifest's code page (build.rs),
/// and a path past MAX_PATH in its verbatim form (for_reader); before
/// Windows 10 1903, which ignores the code page, a name past ASCII opens
/// nothing here and goes to Media Foundation.
fn decode_wav(path: &Path, other: impl FnOnce() -> bool) -> Option<Result<Vec<f32>, DecodeError>> {
    let path = for_reader(path);
    let c_path = CString::new(path.as_os_str().as_encoded_bytes()).ok()?;
    let mut info = PkWavInfo {
        rate: 0,
        channels: 0,
        format: 0,
        bytes: 0,
        frames: 0,
    };
    let mut err = [0 as c_char; 256];
    let w = unsafe { pk_wav_open(c_path.as_ptr(), &mut info, err.as_mut_ptr(), err.len()) };
    if w.is_null() {
        return None;
    }
    let w = Close(w);
    if info.channels > 2 && other() {
        return None;
    }
    Some(read_wav(&w, &info))
}

/// What the engine's reader opened, to its end, through the mix.
fn read_wav(w: &Close, info: &PkWavInfo) -> Result<Vec<f32>, DecodeError> {
    let f = WavFormat {
        rate: info.rate,
        ch: info.channels,
        mask: 0,
    };
    let mut mix = Mix::new(&f)?;
    let frames = 4096;
    let mut x = vec![0f32; frames * f.ch as usize];
    let mut total = 0;
    loop {
        let n = unsafe { pk_wav_read_frames(w.0, x.as_mut_ptr(), frames) };
        mix.push(&x[..n * f.ch as usize])?;
        total += n;
        if n < frames {
            break;
        }
    }
    if total == 0 {
        let mut err = [0 as c_char; 256];
        if unsafe { pk_wav_status(w.0, err.as_mut_ptr(), err.len()) } != 0 {
            let why = unsafe { CStr::from_ptr(err.as_ptr()) }
                .to_string_lossy()
                .into_owned();
            return Err(DecodeError::Unreadable(UNREADABLE, why));
        }
        return Err(DecodeError::NoAudio);
    }
    mix.take()
}

/// Android: a recording as the command line names it, opened, and read as
/// the app reads the one the document picker hands over (decode_fd).
#[cfg(target_os = "android")]
pub fn decode(path: &Path) -> Result<Vec<f32>, DecodeError> {
    use std::os::fd::AsRawFd;
    if !path.is_file() {
        return Err(DecodeError::Unreadable("decode.not_found", String::new()));
    }
    let f = std::fs::File::open(path)
        .map_err(|e| DecodeError::Unreadable(UNREADABLE, e.to_string()))?;
    decode_fd(f.as_raw_fd(), &path.to_string_lossy(), &mut |_| false)
}

/// The recording open at fd, which Android's document picker hands over
/// with no name the app may open it by again (android.rs): a WAV or AIFF
/// by the engine's reader, a FLAC by claxon (flac_fd says why), anything else
/// by Android's own decoder (native/decode_android.c). Each reads from the
/// start of a copy of fd, which stays the caller's to close; name says
/// which file a failure was.
///
/// Android's decoders start where ffmpeg's do, priming and all, on every
/// format of scripts/media-matrix.sh's that Android reads (no lag: AAC in
/// MP4, M4A, MOV, 3GP, MKV and ADTS, MP3 tagged or not, Opus, Vorbis,
/// FLAC; the Googlebook, Android 17, its c2.android decoders), so nothing
/// is cut from the start. Two end later than ffmpeg's: an untagged MP3 by
/// the 529 samples of its decoder's delay, which Android gives back at the
/// end, the signal's own tail that ffmpeg drops, and Opus by its last
/// packet's padding, 648 samples at 48 kHz, which Android leaves in; cut
/// or not, neither moved a word or a time of the matrix's transcripts, and
/// they are left. Vorbis in WebM ends earlier, where its sound does
/// (ffmpeg's has 832 samples more). A FLAC is held to its STREAMINFO
/// length, as every decoder's is.
/// read is told how far Android's decoder has got, a fraction, a whole
/// percent at a time: a 39-minute AAC podcast took it about a minute on a
/// Galaxy S24 Ultra (decode_android.c, decoder_for). the engine's readers, a
/// hundred times faster, tell it nothing. read's true stops Android's
/// decoder where it is (DecodeError::Stopped): the app's Stop, which
/// waited out the whole decode while only the chunks heard it (0.9.8,
/// 27 to 31 s on a Galaxy S25 Ultra).
#[cfg(target_os = "android")]
pub fn decode_fd(
    fd: c_int,
    name: &str,
    read: &mut dyn FnMut(f64) -> bool,
) -> Result<Vec<f32>, DecodeError> {
    let into = Growing::new();
    decode_fd_into(fd, name, read, &into)?;
    Ok(into.into_vec())
}

/// The same samples into `into` as they are read, for a transcription that
/// starts on the first of them (engine.rs, Asr::transcribe_growing): run
/// on a thread of its own while others read `into`. Android's decoder
/// hands them over a buffer at a time, its track's length as the estimate
/// till the end (native/decode_android.c); the engine's readers, a hundred
/// times faster, in one push with the true length. decode_fd is this, the
/// pushes put together, so the two give the same samples. On success the
/// end is the length; on an error `into` fails, and on a stop - read's
/// true, or into.cancel() from outside, seen at the next percent - it is
/// cancelled, so that every reader waiting on it wakes.
#[cfg(target_os = "android")]
pub fn decode_fd_into(
    fd: c_int,
    name: &str,
    read: &mut dyn FnMut(f64) -> bool,
    into: &Growing,
) -> Result<(), DecodeError> {
    let r = fill(fd, name, read, into);
    match r {
        Ok(()) => into.end(),
        Err(DecodeError::Stopped) => into.cancel(),
        Err(_) => into.fail(),
    }
    r
}

#[cfg(target_os = "android")]
fn fill(
    fd: c_int,
    name: &str,
    read: &mut dyn FnMut(f64) -> bool,
    into: &Growing,
) -> Result<(), DecodeError> {
    let whole = |x: Vec<f32>| {
        into.set_estimate(x.len());
        into.push(&x);
    };
    if let Some(x) = wav_fd(fd, name) {
        whole(x?);
        return Ok(());
    }
    match flac_fd(fd) {
        Some(x) => whole(flac_cut_in(&mut copy_of(fd)?, x?)),
        None => decode_android(fd, read, into, flac_samples(&mut copy_of(fd)?))?,
    }
    Ok(())
}

/// The FLAC open at fd, decoded here: a lossless file's samples are its
/// own whoever decodes them, ffmpeg's bit for bit, and Android's decoders
/// do not all give them all. Samsung's (c2.sec.flac.decoder, a Galaxy S25
/// Ultra, Android 17), handed buffers of several frames by Samsung's
/// extractor, drops the frames it has read ahead when the stream ends: the
/// matrix's 44.1 kHz FLAC lost its last 1008 samples, and each AliceBench
/// chapter 0.23 to 1.99 s, 8 of 12 then off the reference transcript.
/// Google's decoder takes one frame from each such buffer. None for a file
/// that is not a FLAC, or one claxon cannot read to its end, which goes to
/// Android's decoder.
#[cfg(target_os = "android")]
fn flac_fd(fd: c_int) -> Option<Result<Vec<f32>, DecodeError>> {
    let mut r = match copy_of(fd) {
        Ok(f) => claxon::FlacReader::new(f).ok()?,
        Err(e) => return Some(Err(e)),
    };
    let s = r.streaminfo();
    // full scale at 1, as the engine's WAV reader and ffmpeg's float: a
    // 16-bit sample over 32768
    let scale = 1.0 / (1u64 << (s.bits_per_sample - 1)) as f32;
    let f = WavFormat {
        rate: s.sample_rate,
        ch: s.channels,
        mask: 0,
    };
    let mut mix = match Mix::new(&f) {
        Ok(m) => m,
        Err(e) => return Some(Err(e)),
    };
    let mut blocks = r.blocks();
    let (mut buf, mut x, mut total) = (Vec::new(), Vec::new(), 0);
    loop {
        let block = match blocks.read_next_or_eof(buf) {
            Ok(Some(b)) if b.channels() == s.channels => b,
            Ok(None) => break,
            _ => return None,
        };
        let ch: Vec<&[i32]> = (0..block.channels()).map(|c| block.channel(c)).collect();
        x.clear();
        for i in 0..block.duration() as usize {
            x.extend(ch.iter().map(|c| c[i] as f32 * scale));
        }
        if let Err(e) = mix.push(&x) {
            return Some(Err(e));
        }
        total += block.duration() as usize;
        buf = block.into_buffer();
    }
    if total == 0 {
        return Some(Err(DecodeError::NoAudio));
    }
    Some(mix.take())
}

/// A video's frame rate, as Android's extractor reads the file at fd
/// (native/decode_android.c, pkapp_video_rate_fd), for times in frames;
/// None for a file with no video, or none it can say, as frame_rate.
#[cfg(target_os = "android")]
pub fn frame_rate_fd(fd: c_int) -> Option<f64> {
    extern "C" {
        fn pkapp_video_rate_fd(fd: c_int) -> f64;
    }
    let r = unsafe { pkapp_video_rate_fd(fd) };
    Some(r).filter(|r| r.is_finite() && (1.0..=1000.0).contains(r))
}

/// Starts the binder thread pool Android's decoder answers through, for a
/// program of its own: piquito-cli, when adb's shell runs it. An app's
/// process has one from the start (native/decode_android.c). False if
/// Android had none to start.
#[cfg(target_os = "android")]
pub fn binder_pool() -> bool {
    extern "C" {
        fn pkapp_binder_pool() -> c_int;
    }
    unsafe { pkapp_binder_pool() == 0 }
}

/// A File of its own on fd's file, at its start.
#[cfg(target_os = "android")]
fn copy_of(fd: c_int) -> Result<std::fs::File, DecodeError> {
    use std::io::{Seek, SeekFrom};
    use std::os::fd::BorrowedFd;
    if fd < 0 {
        return Err(DecodeError::Unreadable(UNREADABLE, "no file".into()));
    }
    let copy = unsafe { BorrowedFd::borrow_raw(fd) }
        .try_clone_to_owned()
        .map_err(|e| DecodeError::Unreadable(UNREADABLE, e.to_string()))?;
    let mut f = std::fs::File::from(copy);
    // a pipe has no start to go back to, and is read from where it is
    let _ = f.seek(SeekFrom::Start(0));
    Ok(f)
}

/// The WAV or AIFF open at fd, by the engine's reader; None for a file it does
/// not open, which goes to Android's decoder, as on the desktop to the OS's.
#[cfg(target_os = "android")]
fn wav_fd(fd: c_int, name: &str) -> Option<Result<Vec<f32>, DecodeError>> {
    use std::os::fd::{FromRawFd, IntoRawFd, OwnedFd};
    extern "C" {
        fn fdopen(fd: c_int, mode: *const c_char) -> *mut c_void;
        fn fclose(f: *mut c_void) -> c_int;
        fn pk_wav_open_file(
            f: *mut c_void,
            name: *const c_char,
            info: *mut PkWavInfo,
            err: *mut c_char,
            len: usize,
        ) -> *mut c_void;
    }
    struct Fclose(*mut c_void);
    impl Drop for Fclose {
        fn drop(&mut self) {
            unsafe { fclose(self.0) };
        }
    }
    let copy = match copy_of(fd) {
        Ok(f) => f.into_raw_fd(),
        Err(e) => return Some(Err(e)),
    };
    let f = unsafe { fdopen(copy, c"rb".as_ptr()) };
    if f.is_null() {
        let why = io::Error::last_os_error().to_string();
        drop(unsafe { OwnedFd::from_raw_fd(copy) });
        return Some(Err(DecodeError::Unreadable(UNREADABLE, why)));
    }
    let f = Fclose(f);
    let c_name = CString::new(name).unwrap_or_default();
    let mut info = PkWavInfo {
        rate: 0,
        channels: 0,
        format: 0,
        bytes: 0,
        frames: 0,
    };
    let mut err = [0 as c_char; 256];
    let w =
        unsafe { pk_wav_open_file(f.0, c_name.as_ptr(), &mut info, err.as_mut_ptr(), err.len()) };
    if w.is_null() {
        return None;
    }
    // closed before the FILE it reads: dropped in the reverse of this order
    let w = Close(w);
    Some(read_wav(&w, &info))
}

/// Android's decoder's samples at 16 kHz, into `into` as they come, no
/// more than limit of them (a FLAC's STREAMINFO length, flac_cut_in).
#[cfg(target_os = "android")]
fn decode_android(
    fd: c_int,
    read: &mut dyn FnMut(f64) -> bool,
    into: &Growing,
    limit: Option<usize>,
) -> Result<(), DecodeError> {
    type Span = unsafe extern "C" fn(*mut c_void, i64);
    type Take = unsafe extern "C" fn(*mut c_void, *const f32, usize);
    type Told = unsafe extern "C" fn(*mut c_void, f64) -> c_int;
    extern "C" {
        fn pkapp_decode_fd(
            fd: c_int,
            rate: c_uint,
            err: *mut c_char,
            errlen: usize,
            ctx: *mut c_void,
            span: Option<Span>,
            take: Option<Take>,
            read: Option<Told>,
        ) -> c_int;
    }
    struct To<'a> {
        read: &'a mut dyn FnMut(f64) -> bool,
        into: &'a Growing,
        limit: usize,
        pushed: usize,
    }
    unsafe extern "C" fn span(ctx: *mut c_void, us: i64) {
        let to = unsafe { &mut *(ctx as *mut To) };
        let n = (us.max(0) as u128 * RATE as u128 + 500_000) / 1_000_000;
        to.into
            .set_estimate(usize::try_from(n).unwrap_or(usize::MAX).min(to.limit));
    }
    unsafe extern "C" fn take(ctx: *mut c_void, y: *const f32, n: usize) {
        let to = unsafe { &mut *(ctx as *mut To) };
        let x = unsafe { std::slice::from_raw_parts(y, n) };
        let keep = n.min(to.limit - to.pushed);
        if keep > 0 {
            to.into.push(&x[..keep]);
            to.pushed += keep;
        }
    }
    unsafe extern "C" fn told(ctx: *mut c_void, fraction: f64) -> c_int {
        let to = unsafe { &mut *(ctx as *mut To) };
        ((to.read)(fraction) || to.into.cancelled()) as c_int
    }
    let mut to = To {
        read,
        into,
        limit: limit.unwrap_or(usize::MAX),
        pushed: 0,
    };
    let mut err = [0 as c_char; 512];
    let rc = unsafe {
        pkapp_decode_fd(
            fd,
            RATE as c_uint,
            err.as_mut_ptr(),
            err.len(),
            &mut to as *mut To as *mut c_void,
            Some(span),
            Some(take),
            Some(told),
        )
    };
    match rc {
        0 if to.pushed == 0 => Err(DecodeError::NoAudio),
        0 => Ok(()),
        -1 => Err(DecodeError::NoAudio),
        -3 => Err(DecodeError::Stopped),
        _ => {
            let why = unsafe { CStr::from_ptr(err.as_ptr()) }
                .to_string_lossy()
                .into_owned();
            Err(DecodeError::Unreadable(UNREADABLE, why))
        }
    }
}

extern "C" {
    fn pkapp_mix_new(rate: c_uint) -> *mut c_void;
    fn pkapp_mix_free(m: *mut c_void);
    fn pkapp_mix_format_wave(m: *mut c_void, rate: c_uint, ch: c_uint, mask: c_uint) -> c_int;
    fn pkapp_mix_push(m: *mut c_void, x: *const f32, n: usize) -> c_int;
    fn pkapp_mix_take(m: *mut c_void, y: *mut *mut f32, n: *mut usize) -> c_int;
    fn free(p: *mut c_void);
}

fn out_of_memory() -> DecodeError {
    DecodeError::Unreadable("problem.memory", String::new())
}

/// A malloc'd signal from C, into a Vec, and freed.
fn take_c(y: *mut f32, n: usize) -> Vec<f32> {
    let x = if n > 0 {
        unsafe { std::slice::from_raw_parts(y, n) }.to_vec()
    } else {
        Vec::new()
    };
    unsafe { free(y as *mut c_void) };
    x
}

/// What a WAV says of its samples.
struct WavFormat {
    rate: u32,
    ch: u32,
    /// WAVE's speaker mask; 0 for the usual layout
    mask: u32,
}

/// The mix (native/mix.h), for samples in a WAV's format.
struct Mix {
    m: *mut c_void,
    ch: usize,
}

impl Mix {
    fn new(f: &WavFormat) -> Result<Mix, DecodeError> {
        let m = Mix {
            m: unsafe { pkapp_mix_new(RATE as c_uint) },
            ch: f.ch as usize,
        };
        if m.m.is_null() || unsafe { pkapp_mix_format_wave(m.m, f.rate, f.ch, f.mask) } != 0 {
            return Err(DecodeError::Unreadable(
                "decode.cant_convert",
                format!("{} channels at {} Hz", f.ch, f.rate),
            ));
        }
        Ok(m)
    }

    /// Whole frames, interleaved.
    fn push(&mut self, x: &[f32]) -> Result<(), DecodeError> {
        match unsafe { pkapp_mix_push(self.m, x.as_ptr(), x.len() / self.ch) } {
            0 => Ok(()),
            _ => Err(out_of_memory()),
        }
    }

    fn take(self) -> Result<Vec<f32>, DecodeError> {
        let (mut y, mut n) = (std::ptr::null_mut(), 0);
        match unsafe { pkapp_mix_take(self.m, &mut y, &mut n) } {
            0 => Ok(take_c(y, n)),
            _ => Err(out_of_memory()),
        }
    }
}

impl Drop for Mix {
    fn drop(&mut self) {
        unsafe { pkapp_mix_free(self.m) };
    }
}

/// An MP4, M4A or QuickTime file, the containers with edit lists that
/// Media Foundation reads (and the only ones whose frame rate it reads right).
fn mp4_family(path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    ["mp4", "m4a", "m4v", "mov", "3gp"].contains(&ext.as_str())
}

/// Media Foundation's samples of an MP4 as the file's edit list presents
/// them (mp4.rs), its encoder's priming and padding gone; AVFoundation and
/// ffmpeg apply the list themselves.
fn edited(path: &Path, x: Vec<f32>) -> Vec<f32> {
    if !cfg!(target_os = "windows") || !mp4_family(path) {
        return x;
    }
    match crate::mp4::audio_edit(path) {
        Some(e) => crate::mp4::apply(x, &e, RATE as f64),
        None => x,
    }
}

/// The OS's decoder, for mp3.rs: AVFoundation, or Media Foundation.
const OS_READER: crate::mp3::Reader = if cfg!(target_os = "windows") {
    crate::mp3::Reader::MediaFoundation
} else {
    crate::mp3::Reader::AvFoundation
};

/// An MP3's samples from `by` cut to where its sound starts (mp3.rs), the
/// same place whichever decoder read it.
fn mp3_cut(path: &Path, x: Vec<f32>, by: crate::mp3::Reader) -> Vec<f32> {
    match crate::mp3::edit(path, by) {
        Some(e) => crate::mp4::apply(x, &e, RATE as f64),
        None => x,
    }
}

/// A FLAC's samples cut to the length its STREAMINFO names. macOS 26's
/// decoder fills the last block out to the stream's block size with
/// silence (120 samples more on AliceBench's chapter 1, Mac mini M4, macOS
/// 26.4.1), which moved the last words of six of its twelve chapters;
/// macOS 27 and ffmpeg end where the file does, and are left as they are.
fn flac_cut(path: &Path, x: Vec<f32>) -> Vec<f32> {
    match std::fs::File::open(path) {
        Ok(mut f) => flac_cut_in(&mut f, x),
        Err(_) => x,
    }
}

/// The same of a file already open, from its start.
fn flac_cut_in(f: &mut std::fs::File, mut x: Vec<f32>) -> Vec<f32> {
    if let Some(n) = flac_samples(f) {
        x.truncate(n);
    }
    x
}

/// The samples at 16 kHz a FLAC open in f holds by its STREAMINFO, read
/// from its start; None for a file that is not a FLAC or gives no length.
fn flac_samples(f: &mut std::fs::File) -> Option<usize> {
    use std::io::{Seek, SeekFrom};
    let mut b = [0u8; 26];
    f.seek(SeekFrom::Start(0))
        .and_then(|_| f.read_exact(&mut b))
        .ok()?;
    let (rate, total) = flac_length(&b)?;
    // at 16 kHz, the samples themselves; at another rate, the mix's count
    // of them, to the nearest; a count past usize cuts nothing
    let n = (total as u128 * RATE as u128 + rate as u128 / 2) / rate as u128;
    Some(usize::try_from(n).unwrap_or(usize::MAX))
}

/// A FLAC's sample rate and length in samples, from its STREAMINFO, the
/// block the format puts first: "fLaC", the block's header (type 0, 34
/// bytes), the block and frame sizes, then 20 bits of rate, 3 of channels,
/// 5 of sample size and 36 of samples. None for anything else, and for a
/// stream that gives no length (0).
fn flac_length(b: &[u8]) -> Option<(u32, u64)> {
    if b.len() < 26 || &b[..4] != b"fLaC" || b[4] & 0x7f != 0 || b[5..8] != [0, 0, 34] {
        return None;
    }
    let rate = (b[18] as u32) << 12 | (b[19] as u32) << 4 | (b[20] as u32) >> 4;
    let total = b[21..26].iter().fold(0u64, |t, &v| t << 8 | v as u64) & 0xf_ffff_ffff;
    (rate > 0 && total > 0).then_some((rate, total))
}

/// What to say of a file the OS could not read, with no ffmpeg to try: that
/// the OS has no reader for its format, by name, where it says so, since then
/// the file is likely whole and ffmpeg reads it; else that it can't be
/// opened, the format being one the OS reads. The Mac App Store's copy,
/// which can't run ffmpeg, has words of its own for the first. Why the OS
/// could not read it, in its words, goes along as the particulars.
fn no_ffmpeg(path: &Path, why: &'static str, detail: String) -> DecodeError {
    // an iPhone has no ffmpeg to install, and no Media Foundation has its
    // own words
    if cfg!(target_os = "ios") || why != UNREADABLE {
        return DecodeError::Unreadable(why, detail);
    }
    let Some(format) = unsupported(path) else {
        return DecodeError::Unreadable("decode.cant_open", detail);
    };
    let p = if crate::scoped::sandboxed() {
        Problem::new("decode.unsupported_mac")
    } else {
        Problem::new("decode.install_ffmpeg")
    };
    DecodeError::Worded(p.with("format", format).detail(detail))
}

/// The format of a file by its extension, as it is published, if it is one
/// the app offers to open and the OS has no reader for. Asked of the OS
/// rather than listed here, since it changes with the OS's version.
fn unsupported(path: &Path) -> Option<String> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    (MEDIA.contains(&ext.as_str()) && !os_reads(&ext)).then(|| format_name(&ext))
}

fn format_name(ext: &str) -> String {
    match ext {
        "webm" => "WebM".into(),
        "ogg" => "Ogg".into(),
        "opus" => "Opus".into(),
        _ => ext.to_ascii_uppercase(),
    }
}

/// Whether the OS has a reader for files named .ext: AVFoundation's list of
/// the types it opens (native/decode_macos.m), or Media Foundation's readers
/// as the registry has them.
#[cfg(target_os = "macos")]
fn os_reads(ext: &str) -> bool {
    extern "C" {
        fn pkapp_os_reads(ext: *const c_char) -> c_int;
    }
    CString::new(ext).is_ok_and(|e| unsafe { pkapp_os_reads(e.as_ptr()) } != 0)
}

#[cfg(target_os = "windows")]
fn os_reads(ext: &str) -> bool {
    reg::has(&format!(
        r"SOFTWARE\Microsoft\Windows Media Foundation\ByteStreamHandlers\.{ext}"
    ))
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn os_reads(_ext: &str) -> bool {
    true
}

/// The registry, through advapi32 itself, as editions.rs reads it.
#[cfg(windows)]
mod reg {
    use std::ffi::{c_void, OsString};
    use std::os::windows::ffi::OsStringExt;
    use std::ptr::null_mut;

    type Hkey = *mut c_void;
    // (HKEY)(LONG)0x8000000N, sign-extended
    const HKCU: Hkey = 0x8000_0001u32 as i32 as isize as Hkey;
    const HKLM: Hkey = 0x8000_0002u32 as i32 as isize as Hkey;
    const KEY_READ: u32 = 0x2_0019;
    // a REG_EXPAND_SZ too, its %NAMES% filled in, which is what asking for
    // a REG_SZ means to RegGetValueW
    const RRF_RT_REG_SZ: u32 = 0x2;

    #[link(name = "advapi32")]
    extern "system" {
        fn RegOpenKeyExW(key: Hkey, sub: *const u16, opts: u32, sam: u32, out: *mut Hkey) -> i32;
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

    /// Whether HKEY_LOCAL_MACHINE has the key sub.
    pub fn has(sub: &str) -> bool {
        let mut key: Hkey = null_mut();
        if unsafe { RegOpenKeyExW(HKLM, wide(sub).as_ptr(), 0, KEY_READ, &mut key) } != 0 {
            return false;
        }
        unsafe { RegCloseKey(key) };
        true
    }

    /// The PATH as it is saved now, the user's and then the system's, which
    /// a process started before a change doesn't have.
    pub fn paths() -> Vec<OsString> {
        let system = r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment";
        [(HKCU, "Environment"), (HKLM, system)]
            .into_iter()
            .filter_map(|(key, sub)| {
                // 32,767 characters is the longest a variable can be
                let mut buf = vec![0u16; 32_768];
                let mut len = (buf.len() * 2) as u32;
                let r = unsafe {
                    RegGetValueW(
                        key,
                        wide(sub).as_ptr(),
                        wide("Path").as_ptr(),
                        RRF_RT_REG_SZ,
                        null_mut(),
                        buf.as_mut_ptr() as *mut c_void,
                        &mut len,
                    )
                };
                let n = buf.iter().position(|&c| c == 0)?;
                (r == 0).then(|| OsString::from_wide(&buf[..n]))
            })
            .collect()
    }
}

/// Where Homebrew puts ffmpeg on Apple silicon, then on Intel (and where a
/// build installed by hand goes), and MacPorts. The window names these, and
/// ~/.local/bin (fail.looked_mac_html).
const MAC_DIRS: &[&str] = &["/opt/homebrew/bin", "/usr/local/bin", "/opt/local/bin"];

/// ffmpeg, from the PATH, or where a package manager puts it, since an app
/// may not have a terminal's PATH. On Windows one started from the Start menu
/// has the environment Explorer started with, which PATH may have outgrown.
/// On a Mac one started from Finder or the Dock has
/// /usr/bin:/bin:/usr/sbin:/sbin and nothing a shell's profile adds, so
/// neither Homebrew's ffmpeg nor any other is ever on it.
fn ffmpeg() -> Option<PathBuf> {
    // a sandboxed Mac app (the Mac App Store's copy) can start no program
    // of the user's: it reads what AVFoundation reads
    if crate::scoped::sandboxed() {
        return None;
    }
    let name = if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    };
    let mut dirs: Vec<PathBuf> = env::var_os("PATH")
        .map(|p| env::split_paths(&p).collect())
        .unwrap_or_default();
    // the PATH as it is now: winget puts a link in its Links folder only where
    // it may make one, as an administrator or in developer mode, and adds
    // ffmpeg's own folder to the user's PATH otherwise, which an app already
    // running never sees (winget 1.30, Windows 11, 2026-12-17)
    #[cfg(windows)]
    for p in reg::paths() {
        dirs.extend(env::split_paths(&p));
    }
    if cfg!(windows) {
        for (var, sub) in [
            ("LOCALAPPDATA", r"Microsoft\WinGet\Links"),
            ("USERPROFILE", r"scoop\shims"),
            ("ProgramData", r"chocolatey\bin"),
        ] {
            if let Some(base) = env::var_os(var) {
                dirs.push(PathBuf::from(base).join(sub));
            }
        }
    }
    if cfg!(target_os = "macos") {
        dirs.extend(MAC_DIRS.iter().map(PathBuf::from));
        if let Some(home) = env::var_os("HOME") {
            dirs.push(PathBuf::from(home).join(".local/bin"));
        }
    }
    dirs.into_iter().map(|d| d.join(name)).find(|p| p.is_file())
}

/// ffmpeg, without the console window Windows opens for a console program
/// that a windowed one starts
fn ffmpeg_command(ffmpeg: &Path) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(ffmpeg);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}

/// An ffmpeg that is there but can't run: built for another processor, or
/// missing a library, as Homebrew's is when an update has taken one away.
/// Reinstalling it is the remedy, not another file.
fn cant_start(ffmpeg: &Path, why: &str) -> DecodeError {
    DecodeError::Worded(
        Problem::new("decode.cant_start_ffmpeg")
            .with("path", ffmpeg.to_string_lossy())
            .detail(why),
    )
}

/// Whether ffmpeg ended before any code of its own ran, which the loader or
/// the system said and not ffmpeg.
fn never_ran(status: &std::process::ExitStatus, stderr: &str) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        // the Mac's loader names itself ("dyld[4242]: Library not loaded");
        // Linux's exits with 127; and Gatekeeper kills what it won't run
        // without a word
        stderr.starts_with("dyld")
            || status.code() == Some(127)
            || (status.signal() == Some(9) && stderr.is_empty())
    }
    #[cfg(windows)]
    {
        let _ = stderr;
        // STATUS_DLL_NOT_FOUND, STATUS_ENTRYPOINT_NOT_FOUND and
        // STATUS_INVALID_IMAGE_FORMAT
        status
            .code()
            .is_some_and(|c| [0xc000_0135, 0xc000_0139, 0xc000_007b].contains(&(c as u32)))
    }
}

fn decode_ffmpeg(ffmpeg: &Path, path: &Path) -> Result<Vec<f32>, DecodeError> {
    let failed = |why: &str| {
        DecodeError::Unreadable(
            "decode.ffmpeg_failed",
            format!("{}\n{why}", ffmpeg.display()),
        )
    };
    let mut child = ffmpeg_command(ffmpeg)
        .args(["-nostdin", "-hide_banner", "-loglevel", "error", "-i"])
        .arg(path)
        // the first audio stream as it is, every channel at its own rate, in
        // a WAV that says which; the mix takes it from there
        .args([
            "-map",
            "0:a:0",
            "-vn",
            "-c:a",
            "pcm_f32le",
            "-f",
            "wav",
            "-",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| cant_start(ffmpeg, &e.to_string()))?;
    // read on its own, so that a file ffmpeg complains about at length cannot
    // fill the pipe and stop it while its samples are being read
    let mut stderr = child.stderr.take().unwrap();
    let said = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = stderr.read_to_string(&mut s);
        s
    });
    let mut out = child.stdout.take().unwrap();
    let read = wav_format(&mut out).map(|f| read_samples(&mut out, &f));
    drop(out);
    let status = child.wait().map_err(|e| failed(&e.to_string()))?;
    let stderr = said.join().unwrap_or_default();
    if !status.success() {
        if never_ran(&status, &stderr) {
            // dyld's first lines say which library; the rest is every place
            // it looked
            let said = stderr.lines().take(3).collect::<Vec<_>>().join("\n");
            return Err(cant_start(
                ffmpeg,
                if said.is_empty() {
                    status.to_string()
                } else {
                    said
                }
                .trim(),
            ));
        }
        if stderr.contains("matches no streams") || stderr.contains("does not contain any stream") {
            return Err(DecodeError::NoAudio);
        }
        // ffmpeg's last line is the one that says why. Of a text file named
        // .mp3, ffmpeg 7 says "Error opening input files: Invalid data found
        // when processing input" (the Mac), and the Windows test's
        // "C:\…\fake.mp3: Invalid argument".
        let why = stderr
            .lines()
            .last()
            .unwrap_or("ffmpeg could not read it")
            .trim()
            .trim_end_matches('.');
        let opening = stderr.contains("Error opening input")
            || why.starts_with(&format!("{}: ", path.display()));
        if opening && (why.contains("Invalid data") || why.ends_with("Invalid argument")) {
            return Err(DecodeError::Unreadable(NOT_MEDIA, String::new()));
        }
        return Err(failed(why));
    }
    read.unwrap_or_else(|| Err(failed("ffmpeg returned no audio")))
        .map(|x| mp3_cut(path, x, crate::mp3::Reader::Ffmpeg))
}

/// The format of the float WAV ffmpeg writes, read up to its samples. A
/// pipe cannot be rewound, so the sizes ffmpeg leaves unknown in the header
/// are not needed: the samples run to the end.
fn wav_format(r: &mut impl Read) -> Option<WavFormat> {
    let mut head = [0u8; 12];
    r.read_exact(&mut head).ok()?;
    if &head[0..4] != b"RIFF" || &head[8..12] != b"WAVE" {
        return None;
    }
    let mut format = None;
    loop {
        let mut chunk = [0u8; 8];
        r.read_exact(&mut chunk).ok()?;
        let size = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]) as u64;
        match &chunk[0..4] {
            b"data" => return format,
            b"fmt " if (16..=64).contains(&size) => {
                let mut f = vec![0u8; (size + size % 2) as usize];
                r.read_exact(&mut f).ok()?;
                let u16_at = |i: usize| u16::from_le_bytes([f[i], f[i + 1]]);
                let u32_at = |i: usize| u32::from_le_bytes([f[i], f[i + 1], f[i + 2], f[i + 3]]);
                // IEEE float (3), or WAVE_FORMAT_EXTENSIBLE with a float subformat and a speaker mask
                let mask = match u16_at(0) {
                    3 => 0,
                    0xfffe if size >= 40 && u16_at(24) == 3 => u32_at(20),
                    _ => return None,
                };
                if u16_at(14) != 32 || u16_at(2) == 0 {
                    return None;
                }
                format = Some(WavFormat {
                    rate: u32_at(4),
                    ch: u16_at(2) as u32,
                    mask,
                });
            }
            b"fmt " => return None,
            _ => {
                io::copy(&mut r.take(size + size % 2), &mut io::sink()).ok()?;
            }
        }
    }
}

/// The samples after the header, through the mix a piece at a time.
fn read_samples(r: &mut impl Read, f: &WavFormat) -> Result<Vec<f32>, DecodeError> {
    let mut mix = Mix::new(f)?;
    let frame = 4 * f.ch as usize;
    let mut bytes = vec![0u8; (1 << 16) / frame * frame];
    let mut x = Vec::with_capacity(bytes.len() / 4);
    let mut have = 0; // bytes in hand: at most part of a frame carried over
    loop {
        let got = match r.read(&mut bytes[have..]) {
            Ok(0) => break,
            Ok(got) => got,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => {
                return Err(DecodeError::Unreadable(
                    UNREADABLE,
                    format!("ffmpeg's output: {e}"),
                ))
            }
        };
        have += got;
        let whole = have / frame * frame;
        x.clear();
        x.extend(
            bytes[..whole]
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| f32::from_le_bytes(*b)),
        );
        mix.push(&x)?;
        bytes.copy_within(whole..have, 0);
        have -= whole;
    }
    mix.take()
}

/// A video's frame rate, for the window's times in frames: its first video
/// stream's, as the OS reads it from an MP4 or QuickTime file, else as
/// ffmpeg does; None for a file with no video, or that neither can say.
/// Media Foundation's reading of the other containers is not to be had: it
/// gave every Matroska file half its rate, and a 10 fps .wmv 30, where
/// ffmpeg was right on all of them (the Windows check, 2026-10-22).
pub fn frame_rate(path: &Path) -> Option<f64> {
    let os = if mp4_family(path) { rate_os(path) } else { 0.0 };
    let r = if os > 0.0 {
        Some(os)
    } else {
        ffmpeg().and_then(|ff| rate_ffmpeg(&ff, path))
    };
    r.filter(|r| r.is_finite() && (1.0..=1000.0).contains(r))
}

/// ffmpeg's reading of the rate, from the line it prints for the file's
/// first video stream: "Stream #0:0...: Video: h264 ..., 23.98 fps, ...".
fn rate_ffmpeg(ffmpeg: &Path, path: &Path) -> Option<f64> {
    let out = ffmpeg_command(ffmpeg)
        .args(["-nostdin", "-hide_banner", "-i"])
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .output()
        .ok()?;
    let said = String::from_utf8_lossy(&out.stderr);
    let line = said
        .lines()
        .find(|l| l.contains("Stream #") && l.contains(": Video:"))?;
    let at = line.find(" fps")?;
    line[..at].rsplit([' ', ',']).next()?.parse().ok()
}

/// Win32 holds a path to MAX_PATH, 260 characters with its end, unless the
/// process is longPathAware (windows/app.manifest) and the system's
/// LongPathsEnabled is set, which a fresh Windows 11's is not. Rust's std
/// goes past it on its own, so everything else the app does with a long
/// path works; the C readers are held to it (ERROR_PATH_NOT_FOUND at 268,
/// 318 and 418 characters, the 9950X, rc.7).
#[cfg(target_os = "windows")]
fn past_max_path(path: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt;
    let whole = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    whole.as_os_str().encode_wide().count() >= 260
}

/// The path the engine's reader opens (decode_wav): past MAX_PATH on
/// Windows its verbatim form, \\?\, which fopen takes at any length.
fn for_reader(path: &Path) -> std::borrow::Cow<'_, Path> {
    #[cfg(target_os = "windows")]
    if past_max_path(path) {
        if let Ok(p) = std::fs::canonicalize(path) {
            return std::borrow::Cow::Owned(p);
        }
    }
    std::borrow::Cow::Borrowed(path)
}

/// The file as Media Foundation opens it. It takes no \\?\ path (0x80070035
/// for a short one, 0x80070003 for a long one), so past MAX_PATH it reads
/// a hard link to the file under a short name in the temp folder, free on
/// the same volume, or where there can be no link a copy; either goes when
/// this is dropped.
#[cfg(target_os = "windows")]
struct OsPath(Option<PathBuf>);

#[cfg(target_os = "windows")]
impl OsPath {
    fn of(path: &Path) -> Result<OsPath, DecodeError> {
        use std::sync::atomic::{AtomicU32, Ordering};
        static N: AtomicU32 = AtomicU32::new(0);
        if !past_max_path(path) {
            return Ok(OsPath(None));
        }
        // its extension kept: Media Foundation picks its reader by it
        let ext = path
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_default();
        let short = std::env::temp_dir().join(format!(
            "piquito-{}-{}{ext}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_file(&short);
        if std::fs::hard_link(path, &short).is_err() {
            std::fs::copy(path, &short)
                .map_err(|e| DecodeError::Unreadable(UNREADABLE, e.to_string()))?;
        }
        Ok(OsPath(Some(short)))
    }

    fn or<'a>(&'a self, path: &'a Path) -> &'a Path {
        self.0.as_deref().unwrap_or(path)
    }
}

#[cfg(target_os = "windows")]
impl Drop for OsPath {
    fn drop(&mut self) {
        if let Some(p) = &self.0 {
            let _ = std::fs::remove_file(p);
        }
    }
}

#[cfg(any(target_os = "macos", target_os = "ios", target_os = "windows"))]
fn rate_os(path: &Path) -> f64 {
    use std::ffi::{c_char, CString};
    extern "C" {
        fn pkapp_video_rate_os(path: *const c_char) -> f64;
    }
    #[cfg(target_os = "windows")]
    let short = match OsPath::of(path) {
        Ok(s) => s,
        Err(_) => return 0.0,
    };
    #[cfg(target_os = "windows")]
    let path = short.or(path);
    match CString::new(path.to_string_lossy().as_bytes()) {
        Ok(c) => unsafe { pkapp_video_rate_os(c.as_ptr()) },
        Err(_) => 0.0,
    }
}

#[cfg(not(any(target_os = "macos", target_os = "ios", target_os = "windows")))]
fn rate_os(_path: &Path) -> f64 {
    0.0
}

#[cfg(any(target_os = "macos", target_os = "ios", target_os = "windows"))]
fn decode_os(path: &Path) -> Result<Vec<f32>, DecodeError> {
    use std::ffi::{c_char, CStr, CString};
    extern "C" {
        fn pkapp_decode_os(
            path: *const c_char,
            rate: c_int,
            out: *mut *mut f32,
            n: *mut usize,
            err: *mut c_char,
            errlen: usize,
        ) -> c_int;
    }
    #[cfg(target_os = "windows")]
    let short = OsPath::of(path)?;
    #[cfg(target_os = "windows")]
    let path = short.or(path);
    let c = CString::new(path.to_string_lossy().as_bytes())
        .map_err(|_| DecodeError::Unreadable(UNREADABLE, "bad file name".into()))?;
    let mut out: *mut f32 = std::ptr::null_mut();
    let mut n: usize = 0;
    let mut err = [0 as c_char; 512];
    let rc = unsafe {
        pkapp_decode_os(
            c.as_ptr(),
            RATE as c_int,
            &mut out,
            &mut n,
            err.as_mut_ptr(),
            err.len(),
        )
    };
    match rc {
        0 => {
            let x = take_c(out, n);
            if x.is_empty() {
                return Err(DecodeError::NoAudio);
            }
            Ok(x)
        }
        -1 => Err(DecodeError::NoAudio),
        // the window says what to install; this is for piquito-cli
        -3 => Err(DecodeError::Unreadable(
            "decode.needs_media_foundation",
            "this Windows has no Media Foundation: install the Media Feature Pack, or ffmpeg"
                .into(),
        )),
        _ => Err(DecodeError::Unreadable(
            UNREADABLE,
            unsafe { CStr::from_ptr(err.as_ptr()) }
                .to_string_lossy()
                .into_owned(),
        )),
    }
}

/// Whether the OS's media library is there to read a file: macOS's always
/// is; Windows Server and the N editions have no Media Foundation until the
/// Media Feature Pack adds it (native/decode_windows.c).
#[cfg(target_os = "windows")]
fn os_decoder() -> bool {
    extern "C" {
        fn pkapp_os_decoder() -> c_int;
    }
    unsafe { pkapp_os_decoder() != 0 }
}

#[cfg(not(target_os = "windows"))]
fn os_decoder() -> bool {
    cfg!(any(target_os = "macos", target_os = "ios"))
}

#[cfg(not(any(target_os = "macos", target_os = "ios", target_os = "windows")))]
fn decode_os(_path: &Path) -> Result<Vec<f32>, DecodeError> {
    Err(DecodeError::Unreadable(
        UNREADABLE,
        "no media library to use here".into(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cut's samples are mp4::apply's then a truncation's, however the
    /// buffers fall.
    #[cfg(target_os = "macos")]
    #[test]
    fn cut_is_apply() {
        let x: Vec<f32> = (0..50_000).map(|i| i as f32).collect();
        let at = |n: usize| n as f64 / RATE as f64;
        let edits = [
            None,
            Some((0, 1105, None)),
            Some((0, 1105, Some(40_000))),
            Some((0, 1105, Some(60_000))),
            Some((320, 0, None)),
            Some((320, 2112, Some(100))),
            Some((0, 70_000, None)),
        ];
        for e in edits {
            let e = e.map(
                |(lead, skip, keep): (usize, usize, Option<usize>)| crate::mp4::Edit {
                    lead: at(lead),
                    skip: at(skip),
                    keep: keep.map(at),
                },
            );
            for limit in [None, Some(0), Some(200), Some(45_000), Some(90_000)] {
                let mut whole = match &e {
                    Some(e) => crate::mp4::apply(x.clone(), e, RATE as f64),
                    None => x.clone(),
                };
                if let Some(n) = limit {
                    whole.truncate(n);
                }
                for piece in [1usize, 7, 1024, 4096, 50_000] {
                    let into = Growing::new();
                    let mut cut = Cut::new(e, limit);
                    for b in x.chunks(piece) {
                        cut.pass(b, &into);
                    }
                    assert_eq!(cut.of(x.len()), whole.len(), "{e:?} {limit:?}");
                    assert!(into.into_vec() == whole, "{e:?} {limit:?} by {piece}");
                }
            }
        }
    }

    /// decode_into's samples are decode's, bit for bit, on every file of
    /// PIQUITO_MEDIA (scripts/media-matrix.sh's directory, or any other);
    /// passes with nothing to read where it is not set.
    #[cfg(target_os = "macos")]
    #[test]
    fn into_is_whole() {
        let Ok(dir) = env::var("PIQUITO_MEDIA") else {
            return;
        };
        let mut seen = 0;
        for f in std::fs::read_dir(dir).unwrap().flatten() {
            let path = f.path();
            if !path.is_file() {
                continue;
            }
            let into = Growing::new();
            let (whole, piecewise) = (decode(&path), decode_into(&path, &into));
            match (whole, piecewise) {
                (Ok(x), Ok(())) => {
                    let y = into.into_vec();
                    assert_eq!(x.len(), y.len(), "{path:?}");
                    assert!(
                        x.iter().zip(&y).all(|(a, b)| a.to_bits() == b.to_bits()),
                        "{path:?}"
                    );
                    seen += 1;
                    eprintln!("{path:?}: {} samples, the same", x.len());
                }
                (Err(a), Err(b)) => eprintln!("{path:?}: {} / {}", a.message(), b.message()),
                // read by ffmpeg, which an iPhone has none of, where
                // AVFoundation can't
                (Ok(_), Err(b)) if decode_os(&path).is_err() => {
                    eprintln!("{path:?}: ffmpeg's / {}", b.message())
                }
                (a, b) => panic!("{path:?}: {:?} / {:?}", a.map(|x| x.len()), b),
            }
        }
        eprintln!("{seen} files the same");
    }

    /// A format is named as it is published, and only where the OS has no
    /// reader for it: WebM and Matroska have none on a Mac up to macOS 27,
    /// nor Ogg and CAF on Windows 11.
    #[test]
    fn formats_the_os_has_no_reader_for() {
        let of = |f: &str| unsupported(Path::new(f));
        for f in ["a.mp3", "a.M4A", "a.mp4", "a.mov", "a.flac", "a.xyz", "a"] {
            assert_eq!(of(f), None, "{f}");
        }
        #[cfg(target_os = "macos")]
        for (f, name) in [("a.webm", "WebM"), ("a.MKV", "MKV"), ("b.c.wma", "WMA")] {
            assert_eq!(of(f).as_deref(), Some(name), "{f}");
        }
        #[cfg(target_os = "windows")]
        for (f, name) in [("a.ogg", "Ogg"), ("a.OPUS", "Opus"), ("b.c.caf", "CAF")] {
            assert_eq!(of(f).as_deref(), Some(name), "{f}");
        }
    }

    /// The folders the window says it looked in are the ones ffmpeg() looks in.
    #[test]
    fn the_window_names_where_it_looked() {
        let said = crate::strings::t("fail.looked_mac_html");
        for dir in MAC_DIRS.iter().chain(&["~/.local/bin"]) {
            assert!(said.contains(&format!("<code>{dir}</code>")), "{dir}");
        }
    }

    /// An ffmpeg that can't run is said as one, and one that runs and can't
    /// read the file as that: stand-ins that end as each does.
    #[cfg(unix)]
    #[test]
    fn ffmpeg_that_cannot_run_and_one_that_fails() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("piquito-ffmpeg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let said = |script: &str| {
            let ff = dir.join("ffmpeg");
            std::fs::write(&ff, format!("#!/bin/sh\n{script}\n")).unwrap();
            std::fs::set_permissions(&ff, std::fs::Permissions::from_mode(0o755)).unwrap();
            decode_ffmpeg(&ff, Path::new("a.webm"))
                .unwrap_err()
                .problem()
        };
        let p = said("echo 'dyld[1]: Library not loaded: /opt/x.dylib' >&2; kill -6 $$");
        assert_eq!(p.key, "decode.cant_start_ffmpeg");
        assert!(p.args["path"].ends_with("/ffmpeg"));
        assert!(p.detail.contains("/opt/x.dylib"), "{}", p.detail);
        assert_eq!(said("kill -9 $$").key, "decode.cant_start_ffmpeg");
        let p = said("echo 'Error opening input files: End of file' >&2; exit 1");
        assert_eq!(p.key, "decode.ffmpeg_failed");
        assert!(p.detail.ends_with("End of file"), "{}", p.detail);
        assert_eq!(said("exit 0").key, "decode.ffmpeg_failed");
        let p = decode_ffmpeg(&dir.join("none"), Path::new("a.webm")).unwrap_err();
        assert_eq!(p.problem().key, "decode.cant_start_ffmpeg");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn flac_length_from_streaminfo() {
        // AliceBench's chapter 1: 16 kHz, 10,248,072 samples
        let ch1 = [
            0x66, 0x4c, 0x61, 0x43, 0x00, 0x00, 0x00, 0x22, 0x10, 0x00, 0x10, 0x00, 0x00, 0x07,
            0xae, 0x00, 0x19, 0x8a, 0x03, 0xe8, 0x00, 0xf0, 0x00, 0x9c, 0x5f, 0x88,
        ];
        assert_eq!(flac_length(&ch1), Some((16000, 10_248_072)));
        // a last block of STREAMINFO (0x80) is STREAMINFO still
        let mut last = ch1;
        last[4] = 0x80;
        assert_eq!(flac_length(&last), Some((16000, 10_248_072)));
        // no length given, another block first, not FLAC, too short
        let mut unknown = ch1;
        unknown[21] &= 0xf0;
        unknown[22..26].fill(0);
        assert_eq!(flac_length(&unknown), None);
        let mut padding = ch1;
        padding[4] = 1;
        assert_eq!(flac_length(&padding), None);
        assert_eq!(
            flac_length(b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x80>\0\0"),
            None
        );
        assert_eq!(flac_length(&ch1[..20]), None);
    }
}
