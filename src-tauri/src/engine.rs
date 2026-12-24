//! libpiquito's C API (vendor/piquito/core/piquito.h), and safe wrappers for the
//! parts the app uses: a model, a transcriber and its transcription of a
//! whole recording, sentences, captions.

use std::ffi::{c_char, c_int, c_long, c_void, CStr, CString};
use std::path::Path;
use std::ptr;

#[repr(C)]
pub struct RawModel {
    _private: [u8; 0],
}
#[repr(C)]
pub struct RawAsr {
    _private: [u8; 0],
}
/// A token (pk_tok): a piece of the vocabulary and when the model wrote
/// it, [start, end) in samples from its stretch's first; for a model whose
/// tokens have no times of their own, its share of its word's.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Tok {
    pub id: i32,
    pub start: i32,
    pub end: i32,
}

/// A word as the transcriber heard it (pk_word): bytes [text, text + len)
/// of its stretch's text, when it was said, [start, end) in samples from
/// the stretch's first, said where its letters end, and its tokens [tok,
/// tok + ntok). start -1: the model has no time for it.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Word {
    pub text: i32,
    pub len: i32,
    pub start: i32,
    pub end: i32,
    pub said: i32,
    pub tok: i32,
    pub ntok: i32,
}

/// What was heard in a stretch (pk_heard), as the transcriber hands it
/// over: it lasts until the transcriber's next call.
#[repr(C)]
struct RawHeard {
    text: *const c_char,
    text_len: usize,
    language: *const c_char,
    words: *const Word,
    n_words: c_long,
    toks: *const Tok,
    n_toks: c_long,
}

/// What was heard in a stretch, kept (pk_heard copied): its text, the
/// language it was asked in or the model gave, its words and its tokens.
/// The same for every recognizer: what downstream reads is the text and
/// the words, never the tokens alone (libpiquito's docs/API-1.0.md).
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Heard {
    pub text: String,
    pub language: Option<String>,
    pub words: Vec<Word>,
    pub toks: Vec<Tok>,
}

impl Heard {
    fn of(h: &RawHeard) -> Heard {
        let slice = |p: *const u8, n: usize| match n {
            0 => &[][..],
            n => unsafe { std::slice::from_raw_parts(p, n) },
        };
        let text = if h.text.is_null() {
            String::new()
        } else {
            // c_char is u8 on Arm Linux and Android, i8 elsewhere
            #[allow(clippy::unnecessary_cast)]
            let bytes = slice(h.text as *const u8, h.text_len);
            String::from_utf8_lossy(bytes).into_owned()
        };
        let words = match h.n_words {
            n if n > 0 => unsafe { std::slice::from_raw_parts(h.words, n as usize) }.to_vec(),
            _ => Vec::new(),
        };
        let toks = match h.n_toks {
            n if n > 0 => unsafe { std::slice::from_raw_parts(h.toks, n as usize) }.to_vec(),
            _ => Vec::new(),
        };
        let language = (!h.language.is_null()).then(|| {
            unsafe { CStr::from_ptr(h.language) }
                .to_string_lossy()
                .into_owned()
        });
        Heard {
            text,
            language,
            words,
            toks,
        }
    }

    /// A word's text, with the punctuation it carries.
    pub fn word(&self, w: &Word) -> &str {
        let (a, b) = (w.text.max(0) as usize, (w.text + w.len).max(0) as usize);
        self.text.get(a..b.min(self.text.len())).unwrap_or("")
    }

    /// Its words in the recording's time, for a stretch that starts at
    /// sample `at` of a recording at `rate` samples a second (pk_twords):
    /// each with its own text, its times in milliseconds (a half rounded
    /// up), and whether no space goes before it, as the stretch's text has
    /// them; the first word, which follows another stretch's last, glued
    /// where it starts with a Chinese character or a kana.
    pub fn twords(&self, at: i64, rate: usize) -> Vec<TWord> {
        if self.words.is_empty() {
            return Vec::new();
        }
        let text = CString::new(self.text.replace('\0', " ")).unwrap();
        let raw = RawHeard {
            text: text.as_ptr(),
            text_len: self.text.len(),
            language: ptr::null(),
            words: self.words.as_ptr(),
            n_words: self.words.len() as c_long,
            toks: self.toks.as_ptr(),
            n_toks: self.toks.len() as c_long,
        };
        let cap = self.text.len() + self.words.len();
        let mut buf = vec![0u8; cap.max(1)];
        let mut out: Vec<RawTWord> = (0..self.words.len())
            .map(|_| RawTWord {
                text: ptr::null(),
                start: 0,
                end: 0,
                said: 0,
                glued: 0,
            })
            .collect();
        unsafe {
            pk_twords(
                &raw,
                at,
                rate as c_int,
                buf.as_mut_ptr() as *mut c_char,
                cap,
                out.as_mut_ptr(),
            )
        };
        out.iter()
            .map(|w| TWord {
                text: if w.text.is_null() {
                    String::new()
                } else {
                    unsafe { CStr::from_ptr(w.text) }
                        .to_string_lossy()
                        .into_owned()
                },
                start: w.start,
                end: w.end,
                said: w.said,
                glued: w.glued != 0,
            })
            .collect()
    }
}

/// A word of a transcript, for what works on one whatever model wrote it
/// (pk_tword: pk_captions, pk_sentences, pk_language_guess): its text, with
/// the punctuation it carries; when it was said, in milliseconds of the
/// recording; where its letters end (said); and whether no space goes
/// between it and the word before (glued: Japanese and Chinese are written
/// so).
#[derive(Clone, Default, Debug, PartialEq)]
pub struct TWord {
    pub text: String,
    pub start: i64,
    pub end: i64,
    pub said: i64,
    pub glued: bool,
}

#[repr(C)]
struct RawTWord {
    text: *const c_char,
    start: i64,
    end: i64,
    said: i64,
    glued: c_int,
}

/// TWords as the library reads them, their texts NUL-terminated copies
/// that last as long as the second of the pair.
fn raw_twords(words: &[TWord]) -> (Vec<RawTWord>, Vec<CString>) {
    // a NUL inside a word would end it early: none comes from the engine
    let texts: Vec<CString> = words
        .iter()
        .map(|w| CString::new(w.text.replace('\0', "")).unwrap())
        .collect();
    let raw = words
        .iter()
        .zip(&texts)
        .map(|(w, t)| RawTWord {
            text: t.as_ptr(),
            start: w.start,
            end: w.end,
            said: w.said,
            glued: w.glued as c_int,
        })
        .collect();
    (raw, texts)
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Span {
    pub start: i64,
    pub end: i64,
}

/// A chunk as pk_asr_transcribe hands it over (pk_chunk_out)
#[repr(C)]
struct ChunkOut {
    i: usize,
    n: usize,
    at: Span,
    heard: RawHeard,
    retried: c_int,
    done: i64,
    total: i64,
    provisional: c_int,
    speech: *const Span,
    n_speech: usize,
}

/// A chunk of a recording, transcribed: its samples in the recording, what
/// was heard in it (its times in samples from its start, a retried
/// stretch's among them), how many stretches of it were heard again,
/// whether it is the last, and the samples of the chunks done so far, of
/// all of them.
pub struct Done<'a> {
    /// its place among the chunks, from 0, on a first coming as on a second
    pub i: usize,
    /// a recording still being read (Growing): this chunk comes again after
    /// the last, its words as the retry leaves them (pk_chunk_out.provisional)
    pub provisional: bool,
    pub start: i64,
    pub end: i64,
    pub heard: &'a Heard,
    pub retried: i32,
    pub last: bool,
    pub done: i64,
    pub total: i64,
    /// Silero's speech segments that meet the chunk, in the recording's
    /// samples, for marks(); a segment that meets two chunks comes with both
    pub speech: Vec<Span>,
}

/// A sentence (pk_sentence): words [first, first + n) of those given;
/// flags PK_SENTENCE_LONG where it was broken at 30 s, not at its end.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Sentence {
    pub first: i32,
    pub n: i32,
    pub flags: i32,
}

/// A recording as the library reads it (pk_audio): n samples, 16 kHz mono,
/// and a function it calls for a stretch of them. The app's are a decoded
/// array's (pk_audio_floats): a desktop has the memory for one, and the
/// boards piquito-c runs on are where reading a file a stretch at a time
/// pays (PKT-24).
#[repr(C)]
struct Audio {
    n: i64,
    read: Option<unsafe extern "C" fn(*mut c_void, i64, *mut f32, usize) -> c_int>,
    arg: *mut c_void,
    // a recording still being read (n < 0): until [0, want) can be read,
    // how much can; at its end, its length (LIB-8). NULL where n is the
    // length; a field every mirror has, as pk_audio_floats returns the
    // struct whole
    wait: Option<unsafe extern "C" fn(*mut c_void, i64) -> i64>,
}

/// A cue of a subtitle track (pk_cue): words [first, first + n) from start
/// to end in milliseconds, the second line from word line2 on (0: one line).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Cue {
    pub first: i32,
    pub n: i32,
    pub line2: i32,
    pub chars: i32,
    pub flags: i32,
    pub start: i64,
    pub end: i64,
}

extern "C" {
    fn pk_model_load(path: *const c_char, err: *mut c_char, errlen: usize) -> *mut RawModel;
    fn pk_model_free(m: *mut RawModel);
    fn pk_model_name(m: *const RawModel) -> *const c_char;
    fn pk_model_rate(m: *const RawModel) -> c_int;
    fn pk_model_frame_seconds(m: *const RawModel) -> f64;
    fn pk_model_caps_get(m: *const RawModel, out: *mut RawCaps);
    fn pk_model_meta(m: *const RawModel, key: *const c_char) -> *const c_char;
    fn pk_asr_new(m: *const RawModel, threads: c_int) -> *mut RawAsr;
    fn pk_asr_free(a: *mut RawAsr);
    // x[0, n) as a recording, read by copying; x lasts the calls that read it
    fn pk_audio_floats(x: *const f32, n: usize) -> Audio;
    // o NULL: the engine's defaults (pk_transcribe_defaults): chunks of 30.72 s at
    // most, the far side of a cut in mid-sentence heard, and the retry. The
    // call copies *x and reads it only until it returns.
    fn pk_transcribe_defaults(m: *const RawModel, o: *mut Opts);
    fn pk_asr_transcribe(
        a: *mut RawAsr,
        x: *const Audio,
        o: *const Opts,
        f: unsafe extern "C" fn(*mut c_void, *const ChunkOut) -> c_int,
        arg: *mut c_void,
    ) -> c_int;
    fn pk_asr_threads(a: *const RawAsr) -> c_int;
    fn pk_twords(
        h: *const RawHeard,
        at: i64,
        rate: c_int,
        buf: *mut c_char,
        cap: usize,
        out: *mut RawTWord,
    ) -> usize;
    fn pk_backend() -> *const c_char;
    fn pk_compiler() -> *const c_char;
    fn pk_version() -> *const c_char;
    fn pk_piece(m: *const RawModel, id: i32, len: *mut usize) -> *const c_char;
    // speaker NULL: no speakers, the cues as before them
    fn pk_captions(
        w: *const RawTWord,
        n: usize,
        speaker: *const i32,
        lang: *const c_char,
        media_end: i64,
        out: *mut Cue,
    ) -> c_long;
    fn pk_language_guess(w: *const RawTWord, n: usize) -> *const c_char;
    fn pk_is_cjk(c: i32) -> c_int;
    fn pk_marks(
        w: *const RawTWord,
        n: usize,
        speech: *const Span,
        ns: usize,
        rate: c_int,
        lang: *const c_char,
        out: *mut Mark,
        cap: usize,
    ) -> c_long;
    // speaker NULL: no speakers, the sentences as before them
    fn pk_sentences(
        w: *const RawTWord,
        n: usize,
        speaker: *const i32,
        lang: *const c_char,
        done: c_int,
        out: *mut Sentence,
    ) -> c_long;
    fn pk_model_speakers(m: *const RawModel) -> c_int;
    fn pk_model_has_encoder(m: *const RawModel) -> c_int;
    fn pk_diar_new(m: *const RawModel, threads: c_int) -> *mut RawDiar;
    fn pk_diar_free(d: *mut RawDiar);
    fn pk_diar_threads(d: *const RawDiar) -> c_int;
    fn pk_diar_settled(d: *const RawDiar) -> c_int;
    fn pk_diar_feed(d: *mut RawDiar, x: *const f32, n: usize, f: RowsFn, arg: *mut c_void)
        -> c_int;
    fn pk_diar_finish(d: *mut RawDiar, f: RowsFn, arg: *mut c_void) -> c_int;
    fn pk_diar_reset(d: *mut RawDiar);
    fn pk_hold_new(d: *mut RawDiar, m: *const RawModel, x: *const Audio) -> *mut RawHold;
    fn pk_hold_to(h: *mut RawHold, want: i64, p: *mut *const f32, from: *mut i64) -> i64;
    fn pk_hold_end(h: *mut RawHold, out: *mut RawHeld) -> c_int;
    fn pk_hold_free(h: *mut RawHold);
    fn pk_hold_notify(
        h: *mut RawHold,
        f: Option<unsafe extern "C" fn(*mut c_void, f64, f64)>,
        arg: *mut c_void,
    );
    fn pk_held_free(h: *mut RawHeld);
    fn pk_held_others(h: *const RawHeld, w: *const Span, n: usize, out: *mut i32);
    fn pk_speakers(
        d: *const RawModel,
        p: *const f32,
        rows: usize,
        w: *const Span,
        n: usize,
        out: *mut i32,
    );
    fn pk_speaker_segments(
        d: *const RawModel,
        p: *const f32,
        rows: usize,
        out: *mut SpkSeg,
    ) -> usize;
}

#[repr(C)]
pub struct RawDiar {
    _private: [u8; 0],
}

#[repr(C)]
pub struct RawHold {
    _private: [u8; 0],
}

/// A held run's result (pk_held)
#[repr(C)]
pub struct RawHeld {
    p: *mut f32,
    rows: usize,
    held: *mut SpkSeg,
    n_held: usize,
    joined: *mut i32,
    again: f64,
}

/// A diarizer's rows as it hands them over (pk_diar_fn): rows [row, row + n)
/// of S floats each.
type RowsFn = unsafe extern "C" fn(*mut c_void, i64, usize, *const f32) -> c_int;

/// A stretch of one speaker's speech (pk_spk_seg), in samples, end
/// exclusive; speaker is the diarizer's column, 0 the first to speak.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct SpkSeg {
    pub start: i64,
    pub end: i64,
    pub speaker: i32,
}

// libpiquito's npu/ane.m, which the Apple builds compile (build.rs): the
// encoder on the Neural Engine, and the slim model file whose only encoder
// it is
#[cfg(any(target_os = "macos", target_os = "ios"))]
extern "C" {
    fn pk_asr_use_ane(
        a: *mut RawAsr,
        path: *const c_char,
        err: *mut c_char,
        errlen: usize,
    ) -> c_int;
    fn pk_asr_ane_warm(a: *mut RawAsr, err: *mut c_char, errlen: usize) -> c_int;
    fn pk_asr_ane_warm_seconds(a: *mut RawAsr) -> f64;
}

// Android's and Windows on Arm's, libpiquito's npu/qnn.c: the encoder on a
// Snapdragon's NPU, in a build with QNN_SDK set (build.rs), without which
// it says so; the chip it is, for the graph compiled for it; and the slim
// model file, whose only encoder that graph is
#[cfg(any(target_os = "android", all(windows, target_arch = "aarch64")))]
extern "C" {
    fn pk_asr_use_qnn(
        a: *mut RawAsr,
        on: c_int,
        cache: *const c_char,
        err: *mut c_char,
        errlen: usize,
    ) -> c_int;
    fn pk_qnn_chip(chip: *mut c_char, cap: usize, err: *mut c_char, errlen: usize) -> c_int;
}

/// The phone's NPU as QNN describes it, as the graph compiled for it names
/// it (editions::Runtime::Qnn's chip: "57,75,8,1,0"); why not where QNN finds none,
/// or the build has no QNN. QNN loads the NPU's own library to say, 137 to
/// 168 ms on the Googlebook (2026-11-03): asked once, off the screen's
/// thread. A Snapdragon X's QNN on Windows knows its Hexagon (73) and not
/// its SoC, which it gives as 2147483647 (snappy, an X1E, 2026-11-05):
/// editions::fit takes the Hexagon's graph for it.
#[cfg(any(target_os = "android", all(windows, target_arch = "aarch64")))]
pub fn qnn_chip() -> Result<String, String> {
    let mut chip = [0 as c_char; 64];
    let mut err = [0 as c_char; 1024];
    if unsafe { pk_qnn_chip(chip.as_mut_ptr(), chip.len(), err.as_mut_ptr(), err.len()) } != 0 {
        return Err(unsafe { CStr::from_ptr(err.as_ptr()) }
            .to_string_lossy()
            .into_owned());
    }
    Ok(unsafe { CStr::from_ptr(chip.as_ptr()) }
        .to_string_lossy()
        .into_owned())
}

/// Whether c is a Chinese character or a kana, which no space goes before
/// (pk_is_cjk).
pub fn is_cjk(c: char) -> bool {
    unsafe { pk_is_cjk(c as i32) != 0 }
}

/// The language of words, as pk_language_guess names it ("en", "de"):
/// the one their commonest words are commonest in, of the 25 Parakeet's
/// multilingual model writes, or one told by its writing alone (ar, ja,
/// ko, vi, zh: core/language.c); None for too few words, or none ahead by
/// enough. Only their text is read.
pub fn language(words: &[TWord]) -> Option<String> {
    let (raw, _texts) = raw_twords(words);
    let l = unsafe { pk_language_guess(raw.as_ptr(), raw.len()) };
    if l.is_null() {
        return None;
    }
    Some(unsafe { CStr::from_ptr(l) }.to_string_lossy().into_owned())
}

/// A passage where the model likely failed (pk_mark): its milliseconds
/// from the recording's start, which signs found it (MARK_GAP, MARK_SPARSE,
/// MARK_LOOP), and the milliseconds of speech in it no word was written for.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mark {
    pub start: i64,
    pub end: i64,
    pub kinds: c_int,
    pub unheard: i64,
}

/// 5 s of speech or more between two words
pub const MARK_GAP: c_int = 1;
/// 30 s with words under 0.3 of the language's rate
pub const MARK_SPARSE: c_int = 2;
/// a phrase over and over, 16 words or more
pub const MARK_LOOP: c_int = 4;

/// The passages of a recording's transcript where the model likely failed
/// (pk_marks, libpiquito's core/marks.c has the measurements): its words,
/// times from the recording's start; Silero's speech, each segment once,
/// in samples at rate; and the words' language, None for the rate of the
/// language that says fewest a second.
pub fn marks(words: &[TWord], speech: &[Span], rate: usize, lang: Option<&str>) -> Vec<Mark> {
    let (raw, _texts) = raw_twords(words);
    let lang = lang.and_then(|l| CString::new(l).ok());
    let lp = lang.as_ref().map_or(ptr::null(), |l| l.as_ptr());
    let call = |out: *mut Mark, cap: usize| unsafe {
        pk_marks(
            raw.as_ptr(),
            raw.len(),
            speech.as_ptr(),
            speech.len(),
            rate as c_int,
            lp,
            out,
            cap,
        )
    };
    let n = call(ptr::null_mut(), 0);
    if n <= 0 {
        return Vec::new();
    }
    let mut out = vec![Mark::default(); n as usize];
    let got = call(out.as_mut_ptr(), out.len());
    out.truncate(got.max(0) as usize);
    out
}

/// The language whose subtitle rules words take: "en" for english 1 (a
/// model of English alone), none for 0, and for -1 the words' own as
/// pk_language_guess finds it (a multilingual model's).
pub fn captions_lang(words: &[TWord], english: i32) -> Option<String> {
    match english {
        1 => Some("en".into()),
        0 => None,
        _ => language(words),
    }
}

/// The sentences of words in order, a recording's chunks one after another
/// (pk_sentences): speaker, each word's where there are speakers, a change
/// of which ends a sentence too; lang, pk_language_guess's code for them or
/// None; done, whether they run to the recording's end - if not, the words
/// after the last sentence's end are none yet, and come again with the next
/// chunk's.
pub fn sentences(
    words: &[TWord],
    speaker: Option<&[i32]>,
    lang: Option<&str>,
    done: bool,
) -> Result<Vec<Sentence>, String> {
    assert!(speaker.is_none_or(|s| s.len() == words.len()));
    let (raw, _texts) = raw_twords(words);
    let lang = lang.map(|l| CString::new(l).unwrap());
    let mut out = vec![Sentence::default(); words.len().max(1)];
    let n = unsafe {
        pk_sentences(
            raw.as_ptr(),
            raw.len(),
            speaker.map_or(ptr::null(), |s| s.as_ptr()),
            lang.as_ref().map_or(ptr::null(), |l| l.as_ptr()),
            done as c_int,
            out.as_mut_ptr(),
        )
    };
    if n < 0 {
        return Err("not enough memory to find the sentences".into());
    }
    out.truncate(n as usize);
    Ok(out)
}

/// The cues of a subtitle track for words and their times in milliseconds,
/// as the CLI's --srt has them (core/captions.c): English's rules where
/// lang is "en", punctuation and pauses alone for any other or None. With
/// speaker, each word's, a change of speaker ends a cue; a speaker's name,
/// to be counted in its line, is in the text of their turn's first word.
pub fn captions(
    words: &[TWord],
    speaker: Option<&[i32]>,
    lang: Option<&str>,
    media_end: i64,
) -> Result<Vec<Cue>, String> {
    assert!(speaker.is_none_or(|s| s.len() == words.len()));
    let (raw, _texts) = raw_twords(words);
    let lang = lang.map(|l| CString::new(l).unwrap());
    let mut out = vec![Cue::default(); words.len().max(1)];
    let n = unsafe {
        pk_captions(
            raw.as_ptr(),
            raw.len(),
            speaker.map_or(ptr::null(), |s| s.as_ptr()),
            lang.as_ref().map_or(ptr::null(), |l| l.as_ptr()),
            media_end,
            out.as_mut_ptr(),
        )
    };
    if n < 0 {
        return Err("Not enough memory".into());
    }
    out.truncate(n as usize);
    Ok(out)
}

/// The name of the backend the CPU picked, e.g. "neon-dp (ARMv8.2 NEON: SDOT int8, fp32)".
pub fn backend() -> String {
    unsafe { CStr::from_ptr(pk_backend()) }
        .to_string_lossy()
        .into_owned()
}

/// The compiler that built the engine, e.g. "gcc 11.4.0": a transcript is the
/// same from any, its speed not.
pub fn compiler() -> String {
    unsafe { CStr::from_ptr(pk_compiler()) }
        .to_string_lossy()
        .into_owned()
}

/// The engine's version as it was built (pk_version, PIQUITO_VERSION), e.g.
/// "1.0.0": what a transcript's JSON names as its engine, as piquito-c's
/// does.
pub fn version() -> String {
    unsafe { CStr::from_ptr(pk_version()) }
        .to_string_lossy()
        .into_owned()
}

// libpiquito's gpu/: the encoders on a GPU (CUDA and Vulkan on Linux and Windows, Metal on the
// Mac, where build.rs builds them), and what every build answers about one. pk_gpu_info,
// field for field. probe.rs keeps one and gives it back to pk_probe_apply_gpu.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct RawGpu {
    pub(crate) status: c_int,
    pub(crate) api: [c_char; 16],
    pub(crate) device: [c_char; 128],
    pub(crate) driver: [c_char; 64],
    pub(crate) tier: [c_char; 64],
    pub(crate) reason: [c_char; 160],
    pub(crate) gpu_gmac: f64,
    pub(crate) cpu_gmac: f64,
    pub(crate) exact: c_int,
    pub(crate) asr: c_int,
    pub(crate) diar: c_int,
}

/// A C string in a fixed array, as text: up to its first NUL
pub(crate) fn c_text(c: &[c_char]) -> String {
    let b: Vec<u8> = c
        .iter()
        .take_while(|&&c| c != 0)
        // c_char is u8 on Arm Linux and Android, i8 elsewhere
        .map(|&c| {
            #[allow(clippy::unnecessary_cast)]
            let b = c as u8;
            b
        })
        .collect();
    String::from_utf8_lossy(&b).into_owned()
}

/// s into a fixed array as a C string, cut to fit with its NUL
pub(crate) fn put_c_text(dst: &mut [c_char], s: &str) {
    dst.fill(0);
    let n = s.len().min(dst.len().saturating_sub(1));
    for (d, &b) in dst.iter_mut().zip(&s.as_bytes()[..n]) {
        *d = b as c_char;
    }
}

extern "C" {
    fn pk_gpu_describe(out: *mut RawGpu);
    fn pk_probe_gpu_info(out: *mut RawGpu, vram_out: *mut u64) -> c_int;
    fn pk_asr_set_gpu(a: *mut RawAsr, mode: c_int) -> c_int;
    fn pk_asr_gpu(a: *const RawAsr, out: *mut RawGpu) -> c_int;
    fn pk_asr_gpu_open(a: *mut RawAsr, out: *mut RawGpu) -> c_int;
    fn pk_diar_set_gpu(d: *mut RawDiar, mode: c_int) -> c_int;
    fn pk_diar_gpu(d: *const RawDiar, out: *mut RawGpu) -> c_int;
    fn pk_diar_gpu_open(d: *mut RawDiar, out: *mut RawGpu) -> c_int;
}

/// Where a transcriber's or a diarizer's encoder is to run (pk_asr_set_gpu's
/// mode): on the CPU, whose transcript is the reference's bits; wherever
/// the engine's probe of this machine finds faster, as one is made; or on the
/// GPU whatever the probe timed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GpuMode {
    Cpu = 0,
    Auto = 1,
    Gpu = 2,
}

/// What the engine found of this machine's GPU (pk_gpu_status).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum GpuStatus {
    /// a build without a GPU path (a phone's), or one told the CPU
    Off,
    /// no GPU, or no CUDA, Metal 4 or Vulkan driver, here
    None,
    /// a GPU the CPU is kept over: no faster, or without the memory
    Rejected,
    /// the GPU runs it
    Active,
}

/// A GPU as the engine describes it (pk_gpu_info): the machine's from gpu(), a
/// transcriber's or a diarizer's own from theirs.
#[derive(Clone, Debug, serde::Serialize)]
pub struct Gpu {
    pub status: GpuStatus,
    /// "cuda", "metal", "vulkan", or nothing
    pub api: String,
    /// e.g. "NVIDIA GeForce RTX 5090"
    pub device: String,
    /// e.g. "Vulkan 1.4.351 (discrete)"
    pub driver: String,
    /// the arithmetic its shaders run, e.g. "tier2-q8 (dot4x8)"
    pub tier: String,
    /// the engine's sentence for why, in English: for a log, not a window
    pub reason: String,
    /// of the machine's: a transcriber left to choose runs on it, and a
    /// diarizer does. A GPU that shares the CPU's memory may run the
    /// diarizer alone (libpiquito's gpu/CLIMB.md)
    pub asr: bool,
    pub diar: bool,
    /// asr, and faster than this machine's NPU runs the same model
    /// (pk_gpu_info.asr 2): a Mac's with a large GPU, an M5 Ultra's
    /// (libpiquito's gpu/CLIMB.md, 2026-12-23)
    pub outruns_npu: bool,
}

impl Gpu {
    fn of(g: &RawGpu) -> Gpu {
        let text = c_text;
        Gpu {
            status: match g.status {
                1 => GpuStatus::None,
                2 => GpuStatus::Rejected,
                3 => GpuStatus::Active,
                _ => GpuStatus::Off,
            },
            api: text(&g.api),
            device: text(&g.device),
            driver: text(&g.driver),
            tier: text(&g.tier),
            reason: text(&g.reason),
            asr: g.asr != 0,
            diar: g.diar != 0,
            outruns_npu: g.asr > 1,
        }
    }
}

/// This machine's GPU (pk_gpu_describe), with no model loaded. The first
/// call in a process runs the engine's probe, which the first model would have
/// run: it opens CUDA, Metal and Vulkan and, for a GPU it has no record of, times it against
/// the CPU (0.35 to 0.39 s on a GB10 for the whole of `piquito-c info`,
/// 2026-12-02; 0.39 s on an M6), so not on a thread that draws a window.
pub fn gpu() -> Gpu {
    let mut g: RawGpu = unsafe { std::mem::zeroed() };
    unsafe { pk_gpu_describe(&mut g) };
    Gpu::of(&g)
}

/// The GPU the speed probe measures a transcriber's speed on, whether it
/// measures one, and the bytes it has free now, 0 where it measures none
/// (libpiquito's pk_probe_gpu_info: pk_gpu_asr_probe's answer). gpu() is the
/// machine's, which names CUDA's device where CUDA takes the GPU but leaves
/// the recognizers to Vulkan's (gpu/gpu.c), so probe.rs holds its kept
/// answer to this one, and fits it against the free bytes, read at each
/// call as the runtime reads them when it opens a model. Opens CUDA and
/// Vulkan as gpu() does: not on a thread that draws a window.
pub(crate) fn probe_gpu_raw() -> (bool, RawGpu, u64) {
    let mut g: RawGpu = unsafe { std::mem::zeroed() };
    let mut free = 0u64;
    let on = unsafe { pk_probe_gpu_info(&mut g, &mut free) } != 0;
    (on, g, free)
}

/// pk_model_caps, field for field
#[repr(C)]
struct RawCaps {
    task: c_int,
    family: *const c_char,
    id: *const c_char,
    languages: *const c_char,
    takes_language: c_int,
    tells_language: c_int,
    takes_context: c_int,
    styles: c_int,
    word_times: c_int,
    streams: c_int,
    fast_mode: c_int,
    time_step_s: f64,
    chunk_s: f64,
    max_chunk_s: f64,
    retry: c_int,
    context: c_int,
}

/// What a model is and can do, from its file (pk_model_caps): a caller
/// asks, and does not tell a family by its name. task 1 a recognizer, 2 a
/// diarizer, 3 an embedder; family the file's architecture
/// ("parakeet-tdt", "cohere-asr"); id its digest, 64 hex digits; a
/// recognizer's languages as codes.
#[derive(Clone, Debug, Default)]
pub struct Caps {
    pub task: i32,
    pub family: String,
    pub id: String,
    pub languages: Vec<String>,
    pub takes_language: bool,
    pub tells_language: bool,
    pub word_times: bool,
    pub fast_mode: bool,
    /// The ways it writes, a bit 1 << s for each pk_style s: Cohere's
    /// verbatim and clean, Parakeet's verbatim alone.
    pub styles: i32,
    pub time_step_s: f64,
    pub chunk_s: f64,
    pub max_chunk_s: f64,
    pub retry: bool,
    pub context: bool,
}

/// A loaded .pkf: read-only, shareable across threads.
pub struct Model {
    raw: *mut RawModel,
}

unsafe impl Send for Model {}
unsafe impl Sync for Model {}

impl Model {
    pub fn load(path: &Path) -> Result<Model, String> {
        let c =
            CString::new(path.to_string_lossy().as_bytes()).map_err(|_| "bad path".to_string())?;
        let mut err = [0 as c_char; 512];
        let raw = unsafe { pk_model_load(c.as_ptr(), err.as_mut_ptr(), err.len()) };
        if raw.is_null() {
            return Err(unsafe { CStr::from_ptr(err.as_ptr()) }
                .to_string_lossy()
                .into_owned());
        }
        Ok(Model { raw })
    }

    pub fn name(&self) -> String {
        unsafe { CStr::from_ptr(pk_model_name(self.raw)) }
            .to_string_lossy()
            .into_owned()
    }

    pub fn rate(&self) -> usize {
        unsafe { pk_model_rate(self.raw) as usize }
    }

    pub fn frame_seconds(&self) -> f64 {
        unsafe { pk_model_frame_seconds(self.raw) }
    }

    /// What the model is and can do (pk_model_caps_get).
    pub fn caps(&self) -> Caps {
        let mut c: RawCaps = unsafe { std::mem::zeroed() };
        unsafe { pk_model_caps_get(self.raw, &mut c) };
        let text = |p: *const c_char| {
            (!p.is_null()).then(|| unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned())
        };
        Caps {
            task: c.task,
            family: text(c.family).unwrap_or_default(),
            id: text(c.id).unwrap_or_default(),
            languages: text(c.languages)
                .map(|l| {
                    l.split([',', ' '])
                        .filter(|s| !s.is_empty())
                        .map(String::from)
                        .collect()
                })
                .unwrap_or_default(),
            takes_language: c.takes_language != 0,
            tells_language: c.tells_language != 0,
            word_times: c.word_times != 0,
            fast_mode: c.fast_mode != 0,
            styles: c.styles,
            time_step_s: c.time_step_s,
            chunk_s: c.chunk_s,
            max_chunk_s: c.max_chunk_s,
            retry: c.retry != 0,
            context: c.context != 0,
        }
    }

    /// A value from the file's metadata table (license, source, ...).
    pub fn meta(&self, key: &str) -> Option<String> {
        let k = CString::new(key).ok()?;
        let v = unsafe { pk_model_meta(self.raw, k.as_ptr()) };
        (!v.is_null()).then(|| unsafe { CStr::from_ptr(v) }.to_string_lossy().into_owned())
    }

    pub fn raw(&self) -> *const RawModel {
        self.raw
    }

    /// Token id's piece of the vocabulary, its bytes, with SentencePiece's
    /// U+2581 still standing for a space (pk_piece): for writing a token on
    /// its own. A piece may be less than a character, one byte of one, and
    /// no UTF-8 alone; none for an id the model has no piece for.
    pub fn piece(&self, id: i32) -> Vec<u8> {
        let mut len = 0usize;
        let p = unsafe { pk_piece(self.raw, id, &mut len) };
        match len {
            0 => Vec::new(),
            n => unsafe { std::slice::from_raw_parts(p.cast::<u8>(), n) }.to_vec(),
        }
    }

    /// The speakers a diarizer's model tells apart (8 for Nemotron 3
    /// Diarization), 0 for a recognizer's.
    pub fn speakers(&self) -> usize {
        unsafe { pk_model_speakers(self.raw) as usize }
    }

    /// Whether the file holds the encoder: not a slim one (model.rs,
    /// Coreml), which transcribes only with a Core ML encoder (Asr::use_ane)
    /// or, on Android and Windows on Arm, an NPU's graph (Asr::use_qnn).
    /// Every build asks it: a slim file copied to a machine with no NPU is
    /// refused at load (main.rs, encoder_for), not run without an encoder.
    pub fn has_encoder(&self) -> bool {
        unsafe { pk_model_has_encoder(self.raw) != 0 }
    }
}

impl Drop for Model {
    fn drop(&mut self) {
        unsafe { pk_model_free(self.raw) };
    }
}

/// pk_ask, field for field: what a caller says of a recording.
#[repr(C)]
struct Ask {
    language: *const c_char,
    context: *const c_char,
    style: c_int,
}

/// pk_transcribe_opts, field for field.
#[repr(C)]
struct Opts {
    max_chunk_s: f64,
    retry: c_int,
    context: c_int,
    ask: Ask,
}

/// What a run is asked (pk_transcribe_opts, Asr::asking): the most a
/// chunk is in seconds, whether speech the model wrote nothing for is
/// heard again (retry) and a cut in mid-sentence heard with the speech past
/// it (context), the language told the model, None for its own hearing,
/// and the style (PK_STYLE_*, 0 the model's own).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Asking {
    pub max_chunk_s: f64,
    pub retry: bool,
    pub context: bool,
    pub language: Option<String>,
    pub style: i32,
}

/// pk_style: what a model writes, verbatim or with fillers and repeats left
/// out; 0, PK_STYLE_DEFAULT, the model's own.
pub const STYLE_VERBATIM: i32 = 1;
pub const STYLE_CLEAN: i32 = 2;

/// The style a model is asked for (pk_ask's): clean where the person chose
/// it and the model writes it, else the model's own, which is verbatim for
/// every model the catalog has. Its own is asked as piquito-c asks it
/// unless told --clean, so that the two write the same JSON ("style":
/// null, the_apps_json_is_piquito_cs) and a transcript's "clean" is the
/// one mark of the other way.
pub fn style_for(caps: &Caps, clean: bool) -> i32 {
    if clean && caps.styles >> STYLE_CLEAN & 1 != 0 {
        STYLE_CLEAN
    } else {
        0
    }
}

/// A transcriber: its own working memory and thread pool, one caller at a time.
pub struct Asr {
    raw: *mut RawAsr,
    /// The model's defaults with what a person chose (set_ask), and the
    /// language's code, which opts points into; None: the defaults.
    opts: Option<(Opts, Option<CString>)>,
}

unsafe impl Send for Asr {}

impl Asr {
    /// threads 0: one a physical core.
    pub fn new(model: &Model, threads: i32) -> Result<Asr, String> {
        let raw = unsafe { pk_asr_new(model.raw(), threads) };
        if raw.is_null() {
            return Err("not enough memory to start transcribing".into());
        }
        Ok(Asr { raw, opts: None })
    }

    /// What the next runs are told: the language spoken, a code of model's
    /// own ("de"), where its model takes one (Caps::takes_language) and has
    /// that language, anything else and None leaving the model to hear it,
    /// as it does unasked; and the style, clean where the person chose it
    /// (style_for). The transcriber is model's: this asks it the model's
    /// defaults (pk_transcribe_defaults), these put in them. Set before
    /// every run, so that what one was told is never the next one's.
    pub fn set_ask(&mut self, model: &Model, language: Option<&str>, clean: bool) {
        let caps = model.caps();
        let code = language
            .filter(|l| caps.takes_language && caps.languages.iter().any(|x| x == l))
            .and_then(|l| CString::new(l).ok());
        let style = style_for(&caps, clean);
        self.opts = (code.is_some() || style != 0).then(|| {
            let mut o: Opts = unsafe { std::mem::zeroed() };
            unsafe { pk_transcribe_defaults(model.raw(), &mut o) };
            // the code's bytes are on the heap, where they stay as it moves
            o.ask.language = code.as_ref().map_or(std::ptr::null(), |c| c.as_ptr());
            o.ask.style = style;
            (o, code)
        });
    }

    /// What the next runs of model are asked (pk_transcribe_opts): the
    /// model's defaults (pk_transcribe_defaults), with the language and
    /// style set_ask told it, the things the app asks.
    pub fn asking(&self, model: &Model) -> Asking {
        let mut o: Opts = unsafe { std::mem::zeroed() };
        match &self.opts {
            Some((set, _)) => {
                o.max_chunk_s = set.max_chunk_s;
                o.retry = set.retry;
                o.context = set.context;
                o.ask.style = set.ask.style;
            }
            None => unsafe { pk_transcribe_defaults(model.raw(), &mut o) },
        }
        Asking {
            max_chunk_s: o.max_chunk_s,
            retry: o.retry != 0,
            context: o.context != 0,
            language: self
                .opts
                .as_ref()
                .and_then(|(_, code)| code.as_ref())
                .map(|code| code.to_string_lossy().into_owned()),
            style: o.ask.style,
        }
    }

    /// 16 kHz mono samples of any length transcribed as the engine transcribes
    /// a recording (pk_asr_transcribe): Silero's chunks, each one's search
    /// beside the next one's encoder, and the stretches the model wrote no
    /// word for heard again. each(chunk) has the chunks in order as they
    /// are done, and returns true to stop there. Whether every chunk was
    /// done.
    pub fn transcribe<F: FnMut(&Done) -> bool>(
        &mut self,
        x: &[f32],
        each: F,
    ) -> Result<bool, String> {
        // x is borrowed for the whole call, which is as long as the library
        // reads it
        let audio = unsafe { pk_audio_floats(x.as_ptr(), x.len()) };
        self.run(&audio, each)
    }

    /// The same of a recording still being read (LIB-8): its chunks
    /// transcribed as the decoder gets to them, the first sentences there
    /// while the rest is decoded. A chunk with a stretch the retry may hear
    /// again comes first provisional, and again after the last chunk, so
    /// that each chunk's last coming is the whole recording's: the tokens of
    /// pk_asr_transcribe on the decoded array, to the bit (libpiquito's
    /// checks). A recording cancelled (Growing::cancel) is one stopped: false.
    pub fn transcribe_growing<F: FnMut(&Done) -> bool>(
        &mut self,
        x: &Growing,
        each: F,
    ) -> Result<bool, String> {
        unsafe extern "C" fn read(arg: *mut c_void, at: i64, out: *mut f32, n: usize) -> c_int {
            let g = unsafe { &*(arg as *const Growing) };
            let out = unsafe { std::slice::from_raw_parts_mut(out, n) };
            if g.read(at.max(0) as usize, out) {
                0
            } else {
                -1
            }
        }
        unsafe extern "C" fn wait(arg: *mut c_void, want: i64) -> i64 {
            let g = unsafe { &*(arg as *const Growing) };
            g.wait(want.max(0) as usize).map_or(-1, |n| n as i64)
        }
        let audio = Audio {
            n: -1,
            read: Some(read),
            arg: x as *const Growing as *mut c_void,
            wait: Some(wait),
        };
        match self.run(&audio, each) {
            Err(_) if x.cancelled() => Ok(false),
            Err(_) if x.failed() => Err("the recording could not be read to its end".into()),
            r => r,
        }
    }

    fn run<F: FnMut(&Done) -> bool>(&mut self, audio: &Audio, each: F) -> Result<bool, String> {
        struct Call<F> {
            each: F,
            panic: Option<Box<dyn std::any::Any + Send>>,
        }
        unsafe extern "C" fn chunk<F: FnMut(&Done) -> bool>(
            arg: *mut c_void,
            c: *const ChunkOut,
        ) -> c_int {
            let (call, c) = unsafe { (&mut *(arg as *mut Call<F>), &*c) };
            // copied: what the transcriber hands over is its own again at
            // its next call
            let heard = Heard::of(&c.heard);
            let done = Done {
                i: c.i,
                provisional: c.provisional != 0,
                start: c.at.start,
                end: c.at.end,
                heard: &heard,
                retried: c.retried,
                // n is 0 until a growing recording's end is known
                last: c.n > 0 && c.i + 1 == c.n,
                done: c.done,
                total: c.total,
                speech: match c.n_speech {
                    0 => Vec::new(),
                    n => unsafe { std::slice::from_raw_parts(c.speech, n) }.to_vec(),
                },
            };
            // a panic can't unwind through C: it stops the run, and goes on
            // from transcribe()
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (call.each)(&done))) {
                Ok(stop) => stop as c_int,
                Err(p) => {
                    call.panic = Some(p);
                    1
                }
            }
        }
        let mut call = Call { each, panic: None };
        let rc = unsafe {
            pk_asr_transcribe(
                self.raw,
                audio,
                self.opts
                    .as_ref()
                    .map_or(ptr::null(), |(o, _)| o as *const Opts),
                chunk::<F>,
                &mut call as *mut Call<F> as *mut c_void,
            )
        };
        if let Some(p) = call.panic {
            std::panic::resume_unwind(p);
        }
        match rc {
            0 => Ok(true),
            1 => Ok(false),
            _ => Err("out of memory while transcribing".into()),
        }
    }

    /// The encoder on the Neural Engine: the compiled Core ML model at path,
    /// made from the model's own checkpoint, loaded and run once on silence,
    /// so that a device that can't run it says so here, with Core ML's
    /// reason; None for the model's own encoder again.
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    pub fn use_ane(&mut self, path: Option<&Path>) -> Result<(), String> {
        let c = match path {
            Some(p) => Some(
                CString::new(p.to_string_lossy().as_bytes()).map_err(|_| "bad path".to_string())?,
            ),
            None => None,
        };
        let mut err = [0 as c_char; 1024];
        let rc = unsafe {
            let p = c.as_ref().map_or(std::ptr::null(), |c| c.as_ptr());
            if pk_asr_use_ane(self.raw, p, err.as_mut_ptr(), err.len()) != 0 {
                -1
            } else if c.is_some() {
                pk_asr_ane_warm(self.raw, err.as_mut_ptr(), err.len())
            } else {
                0
            }
        };
        if rc != 0 {
            return Err(unsafe { CStr::from_ptr(err.as_ptr()) }
                .to_string_lossy()
                .into_owned());
        }
        Ok(())
    }

    /// The seconds use_ane's run on silence took, its predictions alone
    /// (pk_asr_ane_warm_seconds): the work of any chunk, which on Core ML's
    /// CPU takes several times the Neural Engine's (transcribe::ane_slow);
    /// 0 before one.
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    pub fn ane_warm_seconds(&self) -> f64 {
        unsafe { pk_asr_ane_warm_seconds(self.raw) }
    }

    /// The encoder on the phone's NPU (a Snapdragon's Hexagon, through
    /// Qualcomm's QNN: npu/qnn.h): the graph at path, compiled on a PC for
    /// this chip from the model's checkpoint, read in 0.7 s on a Galaxy
    /// S24 Ultra. Where QNN refuses it, why, and the model's own encoder on
    /// the CPU, which a slim file has not. The app ships no compiler, so a
    /// whole file is never compiled here.
    #[cfg(any(target_os = "android", all(windows, target_arch = "aarch64")))]
    pub fn use_qnn(&mut self, cache: &Path) -> Result<(), String> {
        let c =
            CString::new(cache.to_string_lossy().as_bytes()).map_err(|_| "bad path".to_string())?;
        let mut err = [0 as c_char; 1024];
        if unsafe { pk_asr_use_qnn(self.raw, 1, c.as_ptr(), err.as_mut_ptr(), err.len()) } != 0 {
            return Err(unsafe { CStr::from_ptr(err.as_ptr()) }
                .to_string_lossy()
                .into_owned());
        }
        Ok(())
    }

    /// The encoder on the CPU again, after a graph use_qnn gave it failed
    /// its check (npucheck.rs). A slim model has no encoder of its own, and
    /// then nothing transcribes until the whole file is loaded.
    #[cfg(any(target_os = "android", all(windows, target_arch = "aarch64")))]
    pub fn stop_qnn(&mut self) {
        let mut err = [0 as c_char; 256];
        unsafe { pk_asr_use_qnn(self.raw, 0, std::ptr::null(), err.as_mut_ptr(), err.len()) };
    }

    /// The threads its passes run on: one a core, or on a chip of two kinds
    /// the fast kind alone once a recording has timed it faster.
    pub fn threads(&self) -> i32 {
        unsafe { pk_asr_threads(self.raw) }
    }

    /// Where its encoder is to run (pk_asr_set_gpu). As one is made it is
    /// GpuMode::Auto. PIQUITO_GPU=0 in the environment keeps it off the
    /// GPU whatever is set here (libpiquito's gpu/gpu.c).
    pub fn set_gpu(&mut self, mode: GpuMode) {
        unsafe { pk_asr_set_gpu(self.raw, mode as c_int) };
    }

    /// Whether its encoder runs on the GPU, and the GPU as it is for this
    /// transcriber (pk_asr_gpu). Before it has heard anything that is the
    /// machine's; gpu_open's is its own from the start.
    pub fn gpu(&self) -> (bool, Gpu) {
        let mut g: RawGpu = unsafe { std::mem::zeroed() };
        let on = unsafe { pk_asr_gpu(self.raw, &mut g) } != 0;
        (on, Gpu::of(&g))
    }

    /// The same, its GPU encoder opened now and not at the first audio
    /// (pk_asr_gpu_open): the model's weights go to the GPU, and a GPU
    /// without the memory for them is found out here.
    pub fn gpu_open(&mut self) -> (bool, Gpu) {
        let mut g: RawGpu = unsafe { std::mem::zeroed() };
        let on = unsafe { pk_asr_gpu_open(self.raw, &mut g) } != 0;
        (on, Gpu::of(&g))
    }
}

impl Drop for Asr {
    fn drop(&mut self) {
        unsafe { pk_asr_free(self.raw) };
    }
}

/// A diarizer (pk_diar, core/diar.c): who speaks when in a recording heard
/// in pieces, as each speaker's probability of speaking, a row every 10 ms
/// of S = Model::speakers floats. Its own working memory and threads, one
/// recording at a time.
pub struct Diar {
    raw: *mut RawDiar,
    width: usize,
}

unsafe impl Send for Diar {}

/// A diarizer's rows handed over, kept in the Vec<f32> at arg
unsafe extern "C" fn keep_rows(arg: *mut c_void, _row: i64, n: usize, p: *const f32) -> c_int {
    let (rows, width) = unsafe { &mut *(arg as *mut (&mut Vec<f32>, usize)) };
    rows.extend_from_slice(unsafe { std::slice::from_raw_parts(p, n * *width) });
    0
}

impl Diar {
    /// The threads it runs on (pk_diar_threads).
    pub fn threads(&self) -> i32 {
        unsafe { pk_diar_threads(self.raw) }
    }

    /// Whether that is its choice made (pk_diar_settled): given its
    /// threads, or with 0 on a chip of more kinds of core than one, the race
    /// between every core and all but the slowest kind run.
    pub fn settled(&self) -> bool {
        unsafe { pk_diar_settled(self.raw) != 0 }
    }

    /// Where it is to run (pk_diar_set_gpu), as Asr::set_gpu.
    pub fn set_gpu(&mut self, mode: GpuMode) {
        unsafe { pk_diar_set_gpu(self.raw, mode as c_int) };
    }

    /// Whether it runs on the GPU, and the GPU as it is for this diarizer
    /// (pk_diar_gpu), as Asr::gpu.
    pub fn gpu(&self) -> (bool, Gpu) {
        let mut g: RawGpu = unsafe { std::mem::zeroed() };
        let on = unsafe { pk_diar_gpu(self.raw, &mut g) } != 0;
        (on, Gpu::of(&g))
    }

    /// The same, opened now (pk_diar_gpu_open), as Asr::gpu_open.
    pub fn gpu_open(&mut self) -> (bool, Gpu) {
        let mut g: RawGpu = unsafe { std::mem::zeroed() };
        let on = unsafe { pk_diar_gpu_open(self.raw, &mut g) } != 0;
        (on, Gpu::of(&g))
    }

    /// threads 0: one a core.
    pub fn new(model: &Model, threads: i32) -> Result<Diar, String> {
        let width = model.speakers();
        if width == 0 {
            return Err(format!(
                "{} says what is said, not who speaks when",
                model.name()
            ));
        }
        let raw = unsafe { pk_diar_new(model.raw(), threads) };
        if raw.is_null() {
            return Err("not enough memory to tell the speakers apart".into());
        }
        Ok(Diar { raw, width })
    }

    /// The next samples of the recording (16 kHz mono), and the rows they
    /// complete appended to rows: those of each 27.2 s chunk once the 3.2 s
    /// after it are heard too, so the rows trail what is fed by up to about
    /// 30.4 s. The pieces' sizes change nothing (pk_diar_feed).
    pub fn feed(&mut self, x: &[f32], rows: &mut Vec<f32>) -> Result<(), String> {
        let mut arg = (rows, self.width);
        let rc = unsafe {
            pk_diar_feed(
                self.raw,
                x.as_ptr(),
                x.len(),
                keep_rows,
                &mut arg as *mut (&mut Vec<f32>, usize) as *mut c_void,
            )
        };
        if rc != 0 {
            return Err("out of memory while telling the speakers apart".into());
        }
        Ok(())
    }

    /// The recording has ended: the rest of its rows appended to rows, and
    /// the diarizer ready for the next (pk_diar_finish).
    pub fn finish(&mut self, rows: &mut Vec<f32>) -> Result<(), String> {
        let mut arg = (rows, self.width);
        let rc = unsafe {
            pk_diar_finish(
                self.raw,
                keep_rows,
                &mut arg as *mut (&mut Vec<f32>, usize) as *mut c_void,
            )
        };
        if rc != 0 {
            return Err("out of memory while telling the speakers apart".into());
        }
        Ok(())
    }

    /// Ready for the next recording, with what was fed of this one dropped.
    pub fn reset(&mut self) {
        unsafe { pk_diar_reset(self.raw) }
    }
}

impl Drop for Diar {
    fn drop(&mut self) {
        unsafe { pk_diar_free(self.raw) };
    }
}

/// The recording as the library reads it: an array's, or a Growing's as
/// the decoder gets to it (pk_audio's read and wait).
pub enum Source<'a> {
    Floats(&'a [f32]),
    Growing(&'a Growing),
}

impl Source<'_> {
    fn audio(&self) -> Audio {
        unsafe extern "C" fn read(arg: *mut c_void, at: i64, out: *mut f32, n: usize) -> c_int {
            let g = unsafe { &*(arg as *const Growing) };
            let out = unsafe { std::slice::from_raw_parts_mut(out, n) };
            if g.read(at.max(0) as usize, out) {
                0
            } else {
                -1
            }
        }
        unsafe extern "C" fn wait(arg: *mut c_void, want: i64) -> i64 {
            let g = unsafe { &*(arg as *const Growing) };
            g.wait(want.max(0) as usize).map_or(-1, |n| n as i64)
        }
        match self {
            Source::Floats(x) => unsafe { pk_audio_floats(x.as_ptr(), x.len()) },
            Source::Growing(g) => Audio {
                n: -1,
                read: Some(read),
                arg: *g as *const Growing as *mut c_void,
                wait: Some(wait),
            },
        }
    }
}

/// Short speakers held out of the diarizer's numbers as the recording is
/// heard (pk_hold_new, libpiquito docs/SHORT_SPEAKERS.md): rows asked for as
/// they are needed, a voice under a minute that went quiet taken out of
/// them later, and at the end the held voices placed and one voice's two
/// numbers joined. The diarizer and the recording are its until it is
/// dropped.
pub struct Hold<'a> {
    raw: *mut RawHold,
    width: usize,
    /// what pk_hold_notify calls, where it was given one (notify): boxed,
    /// so the address the C side keeps stays put when the Hold moves
    #[allow(clippy::redundant_allocation)]
    told: Option<Box<&'a (dyn Fn(f64, f64) + 'a)>>,
    _d: std::marker::PhantomData<(&'a mut Diar, Source<'a>)>,
}

/// A held run's end (pk_held): the recording's rows, a held voice's in the
/// column it took; the stretches held, each with that column or None for a
/// voice that took none ("other"); each column's speaker after the join
/// check; and the seconds heard besides the recording.
pub struct Held {
    pub rows: Vec<f32>,
    pub held: Vec<(i64, i64, Option<i32>)>,
    pub joined: Vec<i32>,
    pub again: f64,
}

impl Held {
    /// The words of a held voice that took no number, by their samples
    /// (pk_held_others): their columns, pk_speakers', made -1, no one's.
    pub fn others(&self, words: &[Span], column: &mut [i32]) {
        let held: Vec<SpkSeg> = self
            .held
            .iter()
            .map(|&(start, end, s)| SpkSeg {
                start,
                end,
                speaker: s.unwrap_or(-1),
            })
            .collect();
        let raw = RawHeld {
            p: ptr::null_mut(),
            rows: 0,
            held: held.as_ptr() as *mut SpkSeg,
            n_held: held.len(),
            joined: ptr::null_mut(),
            again: 0.0,
        };
        let n = words.len().min(column.len());
        unsafe { pk_held_others(&raw, words.as_ptr(), n, column.as_mut_ptr()) };
    }
}

impl<'a> Hold<'a> {
    pub fn new(diar: &'a mut Diar, model: &Model, x: Source<'a>) -> Result<Hold<'a>, String> {
        let audio = x.audio();
        let raw = unsafe { pk_hold_new(diar.raw, model.raw(), &audio) };
        if raw.is_null() {
            return Err("not enough memory to tell the speakers apart".into());
        }
        Ok(Hold {
            raw,
            width: diar.width,
            told: None,
            _d: std::marker::PhantomData,
        })
    }

    /// told(from, to) as a voice is held and the rows from `from` seconds to
    /// where the run had got, `to`, are heard again, before `to` returns
    /// (pk_hold_notify): for the screen to say why it waits.
    pub fn notify(&mut self, told: &'a (dyn Fn(f64, f64) + 'a)) {
        unsafe extern "C" fn call(arg: *mut c_void, from: f64, to: f64) {
            let f = unsafe { &*(arg as *const &dyn Fn(f64, f64)) };
            f(from, to)
        }
        let b = Box::new(told);
        let arg = &*b as *const &(dyn Fn(f64, f64) + 'a) as *mut c_void;
        unsafe { pk_hold_notify(self.raw, Some(call), arg) };
        self.told = Some(b);
    }

    /// The recording's rows heard to row `want` at least, or all of them:
    /// the rows given so far and the first that may differ from the last
    /// call's (pk_hold_to). A later voice held takes rows given back.
    pub fn to(&mut self, want: usize) -> Result<(&[f32], usize), String> {
        let mut p: *const f32 = ptr::null();
        let mut from = 0i64;
        let n = unsafe {
            pk_hold_to(
                self.raw,
                want.min(i64::MAX as usize) as i64,
                &mut p,
                &mut from,
            )
        };
        if n < 0 {
            return Err(
                "the speakers could not be told apart: the recording failed or memory ran out"
                    .into(),
            );
        }
        let rows = if n == 0 {
            &[][..]
        } else {
            unsafe { std::slice::from_raw_parts(p, n as usize * self.width) }
        };
        Ok((rows, from as usize))
    }

    /// The rest heard, the held voices placed and joins made (pk_hold_end).
    pub fn end(self) -> Result<Held, String> {
        let mut out = RawHeld {
            p: ptr::null_mut(),
            rows: 0,
            held: ptr::null_mut(),
            n_held: 0,
            joined: ptr::null_mut(),
            again: 0.0,
        };
        if unsafe { pk_hold_end(self.raw, &mut out) } != 0 {
            return Err(
                "the speakers could not be told apart: the recording failed or memory ran out"
                    .into(),
            );
        }
        let slice = |p: *const f32, n: usize| match n {
            0 => Vec::new(),
            n => unsafe { std::slice::from_raw_parts(p, n) }.to_vec(),
        };
        let held = (0..out.n_held)
            .map(|i| {
                let g = unsafe { *out.held.add(i) };
                (g.start, g.end, (g.speaker >= 0).then_some(g.speaker))
            })
            .collect();
        let r = Held {
            rows: slice(out.p, out.rows * self.width),
            held,
            joined: unsafe { std::slice::from_raw_parts(out.joined, self.width) }.to_vec(),
            again: out.again,
        };
        unsafe { pk_held_free(&mut out) };
        Ok(r)
    }
}

impl Drop for Hold<'_> {
    fn drop(&mut self) {
        unsafe { pk_hold_free(self.raw) };
    }
}

/// Which speaker said each word, the diarizer's column, 0 the first to speak
/// (pk_speakers, NeMo's rule over means of 80 ms): words, each one's
/// samples in the recording; rows, the diarizer's for it, which cover the
/// 80 ms each word ends in.
pub fn speakers(diarizer: &Model, rows: &[f32], words: &[Span]) -> Vec<i32> {
    let width = diarizer.speakers().max(1);
    let mut out = vec![0i32; words.len()];
    if !words.is_empty() {
        unsafe {
            pk_speakers(
                diarizer.raw(),
                rows.as_ptr(),
                rows.len() / width,
                words.as_ptr(),
                words.len(),
                out.as_mut_ptr(),
            )
        };
    }
    out
}

/// Each speaker's stretches of speech in a diarizer's rows: runs where its
/// probability is over one half, ordered by start, then speaker
/// (pk_speaker_segments). They overlap where two speak at once.
pub fn speaker_segments(diarizer: &Model, rows: &[f32]) -> Vec<SpkSeg> {
    let width = diarizer.speakers().max(1);
    let n = rows.len() / width;
    let mut out = vec![SpkSeg::default(); width * (n + 1) / 2];
    let k = unsafe { pk_speaker_segments(diarizer.raw(), rows.as_ptr(), n, out.as_mut_ptr()) };
    out.truncate(k);
    out
}

/// A recording's reading that failed, or was cancelled: what Growing's
/// wait and slice say in place of samples.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Failed;

/// A recording still being read (LIB-8): the 16 kHz mono samples a decoder
/// appends (push) as it gets to them, which a transcription reads from
/// several threads while it goes (pk_audio's read and wait), and its length
/// once the decoder says it has ended. Until then the container's duration,
/// estimate, stands for it, for the progress. The samples are kept in
/// blocks of BLOCK that never move, and a push wakes the waiters only once
/// one of them has what it waits for: an array grown by doubling under the
/// lock, and a wake at each of the decoder's 400-sample pushes, slowed an
/// 87-minute AAC's read on a Galaxy S25 from 32.4 s to 39.8 s with three
/// readers (android-9950x, 2026-11-19).
pub struct Growing {
    state: std::sync::Mutex<Grown>,
    more: std::sync::Condvar,
    estimate: std::sync::atomic::AtomicUsize,
}

/// Samples a block: 4 s, 256 KB.
const BLOCK: usize = 1 << 16;

struct Grown {
    blocks: Vec<Vec<f32>>,
    len: usize,
    // None while the decoder goes; Some(true) at the recording's end,
    // Some(false) where it failed or was cancelled
    end: Option<bool>,
    cancelled: bool,
    // the least a waiter waits for, usize::MAX with none waiting
    wanted: usize,
}

impl Default for Grown {
    fn default() -> Grown {
        Grown {
            blocks: Vec::new(),
            len: 0,
            end: None,
            cancelled: false,
            wanted: usize::MAX,
        }
    }
}

impl Grown {
    /// Samples [at, at + out.len()) into out, which are there.
    fn copy(&self, mut at: usize, out: &mut [f32]) {
        let mut o = 0;
        while o < out.len() {
            let b = &self.blocks[at / BLOCK];
            let k = at % BLOCK;
            let n = (b.len() - k).min(out.len() - o);
            out[o..o + n].copy_from_slice(&b[k..k + n]);
            o += n;
            at += n;
        }
    }
}

impl Default for Growing {
    fn default() -> Growing {
        Growing::new()
    }
}

impl Growing {
    pub fn new() -> Growing {
        Growing {
            state: Default::default(),
            more: Default::default(),
            estimate: Default::default(),
        }
    }

    /// The samples the container says it holds, once the decoder has
    /// opened it.
    pub fn set_estimate(&self, n: usize) {
        self.estimate.store(n, std::sync::atomic::Ordering::Relaxed);
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Grown> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The decoder's next samples.
    pub fn push(&self, mut x: &[f32]) {
        let mut g = self.lock();
        while !x.is_empty() {
            if g.blocks.last().is_none_or(|b| b.len() == BLOCK) {
                g.blocks.push(Vec::with_capacity(BLOCK));
            }
            let b = g.blocks.last_mut().unwrap();
            let n = (BLOCK - b.len()).min(x.len());
            b.extend_from_slice(&x[..n]);
            g.len += n;
            x = &x[n..];
        }
        if g.len >= g.wanted {
            g.wanted = usize::MAX;
            drop(g);
            self.more.notify_all();
        }
    }

    fn finish(&self, well: bool, cancel: bool) {
        let mut g = self.lock();
        g.end.get_or_insert(well);
        g.cancelled |= cancel;
        drop(g);
        self.more.notify_all();
    }

    /// The recording read through: its length is the samples pushed.
    pub fn end(&self) {
        self.finish(true, false);
    }

    /// The decoder failed: a wait for what it can't give fails the call.
    pub fn fail(&self) {
        self.finish(false, false);
    }

    /// Stop pressed while the audio is read: the transcription ends as a
    /// stopped one, the decoder told by cancelled() to go no further.
    pub fn cancel(&self) {
        self.finish(false, true);
    }

    pub fn cancelled(&self) -> bool {
        self.lock().cancelled
    }

    pub fn failed(&self) -> bool {
        self.lock().end == Some(false)
    }

    /// The samples pushed so far.
    pub fn len(&self) -> usize {
        self.lock().len
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The recording's length in samples: the container's word for it
    /// until the end, then the samples there are.
    pub fn estimate(&self) -> usize {
        let g = self.lock();
        match g.end {
            Some(true) => g.len,
            _ => self
                .estimate
                .load(std::sync::atomic::Ordering::Relaxed)
                .max(g.len),
        }
    }

    /// Whether the recording has ended, and well.
    pub fn ended(&self) -> bool {
        self.lock().end == Some(true)
    }

    /// pk_audio's wait: once [0, want) is there, how many samples are;
    /// at the end, the length, less than want; Err where it failed.
    pub fn wait(&self, want: usize) -> Result<usize, Failed> {
        let mut g = self.lock();
        loop {
            if g.len >= want || g.end == Some(true) {
                return Ok(g.len);
            }
            if g.end == Some(false) {
                return Err(Failed);
            }
            g.wanted = g.wanted.min(want);
            g = self.more.wait(g).unwrap_or_else(|e| e.into_inner());
        }
    }

    /// pk_audio's read: out filled from sample at, which a wait has said
    /// is there; false where it isn't.
    pub fn read(&self, at: usize, out: &mut [f32]) -> bool {
        let g = self.lock();
        if at + out.len() > g.len {
            return false;
        }
        g.copy(at, out);
        true
    }

    /// Samples [from, to) once they are there (waiting for them), or as
    /// many as the recording has; Err where it failed.
    pub fn slice(&self, from: usize, to: usize) -> Result<Vec<f32>, Failed> {
        let n = self.wait(to)?;
        let (from, to) = (from.min(n), to.min(n));
        let mut out = vec![0.0; to - from];
        self.lock().copy(from, &mut out);
        Ok(out)
    }

    /// The whole recording, once it has ended (the transcript's copy, the
    /// diarizer's last rows).
    pub fn into_vec(self) -> Vec<f32> {
        let g = self.state.into_inner().unwrap_or_else(|e| e.into_inner());
        let mut x = Vec::with_capacity(g.len);
        for b in g.blocks {
            x.extend_from_slice(&b);
        }
        x
    }
}

/// pk_embed (core/embed.c): the speaker embedder.
#[repr(C)]
pub struct RawEmbed {
    _p: [u8; 0],
}

extern "C" {
    fn pk_embed_dim(m: *const RawModel) -> c_int;
    fn pk_embed_new(m: *const RawModel, threads: c_int) -> *mut RawEmbed;
    fn pk_embed_free(e: *mut RawEmbed);
    fn pk_embed_run(e: *mut RawEmbed, x: *const f32, n: usize, out: *mut f32) -> c_int;
    fn pk_voice_pieces(
        s: *const SpkSeg,
        n: usize,
        speaker: i32,
        max: usize,
        out: *mut VoicePiece,
        pieces: *mut usize,
    ) -> usize;
    fn pk_voice_first(clips: *const f32, n: usize, dim: c_int) -> usize;
    fn pk_voice_name(
        clips: *const f32,
        n: usize,
        profiles: *const f32,
        person: *const i32,
        n_profiles: usize,
        dim: c_int,
    ) -> i32;
}

/// A speaker embedder (pk_embed_new) for an embedder's model: a clip of one
/// voice to dim numbers of length 1, whose dot product with another clip's
/// says how alike the two voices are.
pub struct Embed {
    e: *mut RawEmbed,
    dim: usize,
    model: String,
}

// One thread at a time uses it, behind the voices' lock.
unsafe impl Send for Embed {}

impl Embed {
    pub fn new(model: &Model, threads: i32) -> Result<Embed, String> {
        let dim = unsafe { pk_embed_dim(model.raw()) };
        if dim <= 0 {
            return Err("not a speaker embedder's model".into());
        }
        let e = unsafe { pk_embed_new(model.raw(), threads) };
        if e.is_null() {
            return Err("could not make a speaker embedder (out of memory?)".into());
        }
        Ok(Embed {
            e,
            dim: dim as usize,
            model: model.name(),
        })
    }

    /// The model's name (pk_model_name), which says whose its embeddings
    /// are: one model's are not comparable with another's.
    pub fn model(&self) -> &str {
        &self.model
    }

    pub fn dim(&self) -> usize {
        self.dim
    }

    /// The embedding of 16 kHz mono samples x.
    pub fn run(&mut self, x: &[f32]) -> Result<Vec<f32>, String> {
        let mut out = vec![0f32; self.dim];
        let r = unsafe { pk_embed_run(self.e, x.as_ptr(), x.len(), out.as_mut_ptr()) };
        if r != 0 {
            return Err("could not embed a clip".into());
        }
        Ok(out)
    }
}

impl Drop for Embed {
    fn drop(&mut self) {
        unsafe { pk_embed_free(self.e) };
    }
}

/// A piece of a clip (pk_voice_piece): n samples from start, at 16 kHz,
/// of clip `clip`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct VoicePiece {
    start: i64,
    n: i32,
    clip: i32,
}

/// The most pieces a clip has (PK_VOICE_PIECES).
const VOICE_PIECES: usize = 5;

/// Speaker's clips in the stretches s, at most max, each as the pieces of
/// the recording it is made of, (start, samples) at 16 kHz, which end to
/// end are 4 s (pk_voice_pieces): the speaker's clean 4 s clips, one piece
/// each, or for a speaker with fewer than three of those, windows through
/// their longer clean pieces and their short ones pooled.
pub fn voice_pieces(s: &[SpkSeg], speaker: i32, max: usize) -> Vec<Vec<(usize, usize)>> {
    let mut out = vec![VoicePiece::default(); VOICE_PIECES * max];
    let mut n = 0usize;
    let clips =
        unsafe { pk_voice_pieces(s.as_ptr(), s.len(), speaker, max, out.as_mut_ptr(), &mut n) };
    let mut by = vec![Vec::new(); clips];
    for p in &out[..n.min(out.len())] {
        if let Some(c) = by.get_mut(p.clip as usize) {
            c.push((p.start as usize, p.n as usize));
        }
    }
    by
}

/// Which of a speaker's clips to save them by (pk_voice_first): the first
/// that is their voice; each dim long.
pub fn voice_first(clips: &[Vec<f32>], dim: usize) -> usize {
    if clips.is_empty() || clips.iter().any(|c| c.len() != dim) {
        return 0;
    }
    let flat: Vec<f32> = clips.iter().flatten().copied().collect();
    unsafe { pk_voice_first(flat.as_ptr(), clips.len(), dim as c_int) }
}

/// Which person, if any, the speaker with these clips is (pk_voice_name):
/// profiles are the saved people's, and person says whose each is, a
/// number of the caller's, 0 or more. Every embedding dim long, or None.
pub fn voice_name(
    clips: &[Vec<f32>],
    profiles: &[&[f32]],
    person: &[i32],
    dim: usize,
) -> Option<i32> {
    if clips.iter().any(|c| c.len() != dim)
        || profiles.iter().any(|p| p.len() != dim)
        || person.len() != profiles.len()
    {
        return None;
    }
    let flat: Vec<f32> = clips.iter().flatten().copied().collect();
    let all: Vec<f32> = profiles.iter().flat_map(|p| p.iter()).copied().collect();
    let r = unsafe {
        pk_voice_name(
            flat.as_ptr(),
            clips.len(),
            all.as_ptr(),
            person.as_ptr(),
            profiles.len(),
            dim as c_int,
        )
    };
    (r >= 0).then_some(r)
}

#[cfg(test)]
mod growing {
    /// pk_marks through the FFI: three words a second with 8 s of speech
    /// and none at a minute is one gap, of 8 s unheard and the last word's
    /// 143 ms more
    #[test]
    fn marks_find_a_gap() {
        let say = [
            "the", "cat", "sat", "on", "a", "mat", "and", "then", "it", "slept",
        ];
        let word = |t: i64| super::TWord {
            text: say[(t / 333 % 10) as usize].into(),
            start: t,
            end: t + 250,
            said: t + 250,
            glued: false,
        };
        let mut w: Vec<_> = (0..180).map(|i| word(i * 333)).collect();
        w.extend((0..156).map(|i| word(68_000 + i * 333)));
        let speech = [super::Span {
            start: 0,
            end: 120 * 16_000,
        }];
        let m = super::marks(&w, &speech, 16_000, Some("en"));
        assert_eq!(m.len(), 1, "{m:?}");
        assert_eq!(m[0].kinds, super::MARK_GAP);
        assert!((8_000..=8_300).contains(&m[0].unheard), "{m:?}");
        assert!(super::marks(&w[..180], &[], 16_000, None).is_empty());
    }

    use super::Growing;
    use std::sync::Arc;
    use std::thread;
    use std::time::Duration;

    /// A wait blocks until the decoder has pushed what it asks for, and
    /// reads give exactly what was pushed.
    #[test]
    fn waits_for_the_decoder() {
        let g = Arc::new(Growing::new());
        g.set_estimate(48_000);
        let d = {
            let g = g.clone();
            thread::spawn(move || {
                for k in 0..3 {
                    thread::sleep(Duration::from_millis(20));
                    let x: Vec<f32> = (0..16_000).map(|i| (k * 16_000 + i) as f32).collect();
                    g.push(&x);
                }
                g.end();
            })
        };
        assert!(g.wait(20_000).unwrap() >= 20_000);
        let mut out = [0f32; 4];
        assert!(g.read(19_998, &mut out));
        assert_eq!(out, [19_998.0, 19_999.0, 20_000.0, 20_001.0]);
        // past the end: the length, less than asked
        assert_eq!(g.wait(1_000_000).unwrap(), 48_000);
        assert_eq!(g.estimate(), 48_000);
        assert!(!g.read(47_999, &mut out));
        assert_eq!(g.slice(47_000, 1_000_000).unwrap().len(), 1_000);
        d.join().unwrap();
        assert!(g.ended());
    }

    /// Cancel and fail wake a waiter with an error; the length estimate
    /// grows with what is pushed past it.
    #[test]
    fn cancel_and_fail_wake_waiters() {
        let g = Arc::new(Growing::new());
        let w = {
            let g = g.clone();
            thread::spawn(move || g.wait(10))
        };
        thread::sleep(Duration::from_millis(20));
        g.cancel();
        assert!(w.join().unwrap().is_err());
        assert!(g.cancelled() && g.failed() && !g.ended());

        let g = Growing::new();
        g.set_estimate(5);
        g.push(&[0.0; 8]);
        assert_eq!(g.estimate(), 8);
        g.fail();
        assert!(g.wait(9).is_err());
        assert!(g.wait(8).is_ok());
    }
}
