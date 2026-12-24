//! A recording's samples to timed segments: the engine's transcription of a
//! whole recording (pk_asr_transcribe: chunks of at most 30 s cut at the
//! silences, the silence left out, and speech the model wrote no word for
//! heard again), split into sentences timed by the engine's word timestamps,
//! which each segment keeps, word by word, for the window to follow
//! playback with. The retry was measured here first (2026-10-26) and went
//! into libpiquito with its numbers (its core/transcribe.c and AGENT_NOTES.md,
//! "Transcribing a recording"); on AliceBench both models' tokens came out
//! of libpiquito's the same as of this file's own, every one (2026-10-29).

use crate::editions;
use crate::engine::{self, Asr, Diar, Done, Model, Span, TWord};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

// A line is a sentence (pk_sentences, core/sentences.c; libpiquito's
// AGENT_NOTES.md, "Sentences", has its ends measured): at . ? ! or an ellipsis, not
// before a small letter or after an abbreviation the times say ends
// nothing; and one past 30 s is broken into parts of 10 to 20 s, after the
// last , ; : or dash there, else at the longest pause. That break was this
// file's before the library took it. Cutting at whichever word crossed
// 20 s, as before it, left 16 tails under 5 s on AliceBench's whole book
// with v2 ("of the mock turtle's heavy sobs."). Over 343 h of other English
// (lectures, two parliaments, meetings, doctor visits, courts, NASA; v2,
// simulated on piquito-c's words, 2026-11-04) the break came 2.8 times an
// hour, every one at a , ; : or dash (52%) or a pause of 0.3 s or more
// (47%), with 0.17 lines under 5 s beside a break an hour; the 20 s cut
// broke 11.4 an hour, 79% at neither. Cutting at 20 s / 6-14, at 40 s /
// 15-25, at 250 characters, at pauses alone, or into even parts each
// measured worse on one of those or on line length. With v3 on 10.3 h of
// LibriVox in German, French, Italian, Dutch, Polish, Portuguese and
// Spanish (2026-11-04): 16.4 breaks an hour, most in Cervantes's Spanish
// and in Dutch, where 13% and 9% of sentences run past 30 s; 1% at neither
// mark nor pause, against the 20 s cut's 78% (33.1 an hour).

/// PIQUITO_THREADS, for finding out what a machine does on fewer threads (the
/// engine CLI's -t); unset, 0: one a core, and the engine's choice among them.
pub fn threads_wanted() -> i32 {
    std::env::var("PIQUITO_THREADS")
        .ok()
        .and_then(|t| t.trim().parse().ok())
        .unwrap_or(0)
}

/// The threads a phone's diarizer is made on, from what its races kept
/// before (diar-threads.json in dir, the models folder): the count two races
/// in a row kept on this system and app build (here, Device::here), else 0,
/// one a core and the race again. A phone makes a diarizer for each
/// recording, and a diarizer given 0 on a chip of more kinds of core than
/// one races every core against all but the slowest kind on its first
/// chunks; on a Galaxy S24 the race kept 6 of 8 and cost about 0.3 s a
/// recording over 6 given (libpiquito's backend/neon-dp/CLIMB.md, 2026-11-24).
/// Two that agree, since a race another app's load turned may keep the
/// wrong count; a new system or build races again. PIQUITO_THREADS first.
pub fn diar_threads(dir: &Path, here: &str) -> i32 {
    let wanted = threads_wanted();
    if wanted != 0 {
        return wanted;
    }
    let k = Raced::read(dir);
    match k.races.as_slice() {
        [.., a, b] if k.here == here && a == b && *b > 0 => *b,
        _ => 0,
    }
}

/// A phone's diarizer let go: where it was made with 0 (diar_threads) and
/// its race was run, the count it kept is remembered for the next.
pub fn diar_ran(dir: &Path, here: &str, given: i32, diar: &Diar) {
    if given != 0 || !diar.settled() {
        return;
    }
    let mut k = Raced::read(dir);
    if k.here != here {
        k = Raced {
            here: here.to_string(),
            races: vec![],
        };
    }
    k.races.push(diar.threads());
    let n = k.races.len();
    k.races.drain(..n.saturating_sub(2));
    if let Ok(text) = serde_json::to_string(&k) {
        let _ = std::fs::write(dir.join("diar-threads.json"), text);
    }
}

/// What diar-threads.json keeps: the system and app build its races ran
/// on, and the last two counts they kept.
#[derive(Default, Serialize, Deserialize)]
struct Raced {
    here: String,
    races: Vec<i32>,
}

impl Raced {
    fn read(dir: &Path) -> Raced {
        std::fs::read_to_string(dir.join("diar-threads.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }
}

/// Whether the Neural Engine's run of encoder on silence (seconds,
/// Asr::ane_warm_seconds) took over twice the least it has taken on this
/// system and app build (here, Device::here): then Core ML has put it on
/// the CPU. An M1 iPad's did that to the 2B on 2026-12-15 without a word,
/// until it restarted (6.9x where the Neural Engine gives 21.5x); on the M4
/// Pro, Core ML's CPU took 2.9 times the Neural Engine's run for nano and
/// the 2B, whose own runs spread by about 15% (libpiquito's
/// tools/ane/CLIMB.md, 2026-12-15). The least is kept in ane-pace.json in
/// dir, the models folder, for each encoder by its name; nothing is kept
/// of a slow run, so a restart that ends it leaves nothing to undo.
pub fn ane_slow(dir: &Path, here: &str, encoder: &Path, seconds: f64) -> bool {
    let name = encoder
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut k = Paced::read(dir);
    let slow = k.took(here, &name, seconds);
    if let Ok(text) = serde_json::to_string(&k) {
        let _ = std::fs::write(dir.join("ane-pace.json"), text);
    }
    slow
}

/// What ane-pace.json keeps: the system and app build the runs were on,
/// and each encoder's least run, in seconds.
#[derive(Default, Serialize, Deserialize)]
struct Paced {
    here: String,
    least: BTreeMap<String, f64>,
}

impl Paced {
    fn read(dir: &Path) -> Paced {
        std::fs::read_to_string(dir.join("ane-pace.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    /// A run of name's, in seconds, here: whether it took over twice the
    /// least, which it then becomes where it took less.
    fn took(&mut self, here: &str, name: &str, seconds: f64) -> bool {
        if seconds <= 0.0 {
            return false;
        }
        if self.here != here {
            *self = Paced {
                here: here.to_string(),
                least: BTreeMap::new(),
            };
        }
        let least = self.least.entry(name.to_string()).or_insert(seconds);
        let slow = seconds > 2.0 * *least;
        *least = least.min(seconds);
        slow
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Word {
    pub start: f64,
    pub end: f64,
    pub text: String,
    /// No space between it and the word before (pk_tword's glued): in
    /// Japanese and Chinese, which are written so. Left out of the JSON where
    /// false, so that a transcript of words with spaces is the bytes it was.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub glued: bool,
}

/// Words' texts as one, a space before each that is not glued: a
/// segment's text, and a part's of one that two speakers share.
pub fn text_of(words: &[Word]) -> String {
    let mut text = String::new();
    for w in words {
        if !text.is_empty() && !w.text.is_empty() && !w.glued {
            text.push(' ');
        }
        text.push_str(&w.text);
    }
    text
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Segment {
    pub start: f64,
    pub end: f64,
    pub text: String,
    pub words: Vec<Word>,
    /// Who said it, numbered from 1 in the order the speakers' first words
    /// come, where the transcript has speakers; a change of speaker ends a
    /// sentence, so a segment is one speaker's. Left out of the JSON without
    /// them, so that a transcript without speakers is the bytes it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speaker: Option<u32>,
}

/// A passage where the model likely failed (engine::marks, libpiquito's
/// pk_marks): in seconds of the recording, the speech in it the model wrote
/// no word for, and what showed it ("gap", "sparse", "loop"), for the
/// transcript's "No words for 1:12 of speech" and its "Try another model".
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Mark {
    pub start: f64,
    pub end: f64,
    pub unheard: f64,
    pub kinds: Vec<String>,
}

/// The marks of a whole run's words, times in ms, each ending where its
/// segment's word does (word_ends), and Silero's speech, each segment once,
/// in samples at rate: in the language the model was told (asked), else
/// the words' own, English for a model of English alone, as piquito-c's
/// json_marks has them.
fn marks_of(model: &Model, asked: Option<&str>, words: &[TWord], speech: &[Span]) -> Vec<Mark> {
    let lang = asked
        .map(str::to_string)
        .or_else(|| match crate::model::entry(&model.name()) {
            Some(e) if e.languages == ["en"] => Some("en".to_string()),
            _ => engine::language(words),
        });
    engine::marks(words, speech, model.rate(), lang.as_deref())
        .into_iter()
        .map(|m| Mark {
            start: m.start as f64 / 1000.0,
            end: m.end as f64 / 1000.0,
            unheard: m.unheard as f64 / 1000.0,
            kinds: [
                (engine::MARK_GAP, "gap"),
                (engine::MARK_SPARSE, "sparse"),
                (engine::MARK_LOOP, "loop"),
            ]
            .iter()
            .filter(|(k, _)| m.kinds & k != 0)
            .map(|(_, n)| n.to_string())
            .collect(),
        })
        .collect()
}

/// The language of a transcript's words, as marks_of has it: its own for
/// a model of one language (model's name), else pk_language_guess's.
pub fn language_of(model: &str, segments: &[Segment]) -> Option<String> {
    if let Some(l) = crate::model::any_entry(model).and_then(editions::only_language) {
        return Some(l.into());
    }
    let words: Vec<TWord> = segments
        .iter()
        .flat_map(|s| {
            s.words.iter().map(|w| TWord {
                text: w.text.clone(),
                glued: w.glued,
                ..Default::default()
            })
        })
        .collect();
    engine::language(&words)
}

/// The stretch of the recording Transcribe again hears again for the
/// passage start to end (a mark's): from the end of the last word before it
/// to the start of the first word after, so that no word left in place is
/// heard twice and none of the speech between them is left out; the
/// recording's start or end (duration) where there is none.
pub fn passage_cut(segments: &[Segment], start: f64, end: f64, duration: f64) -> (f64, f64) {
    let words = segments.iter().flat_map(|s| s.words.iter());
    let mid = |w: &Word| (w.start + w.end) / 2.0;
    let a = words
        .clone()
        .filter(|w| mid(w) < start)
        .map(|w| w.end)
        .fold(0.0, f64::max);
    let b = words
        .filter(|w| mid(w) > end)
        .map(|w| w.start)
        .fold(duration, f64::min);
    (a.min(start).max(0.0), b.max(end).min(duration))
}

/// segments with the words heard between a and b (passage_cut's) in place
/// of theirs: a segment the cut goes through is cut with it, its words on
/// either side kept as a segment each, and new's, already in the
/// recording's time, go between. With stretches, each of new's says whose
/// it is: the speaker who speaks most over it, or the one before it where
/// no one is heard.
pub fn splice(
    segments: Vec<Segment>,
    a: f64,
    b: f64,
    new: Vec<Segment>,
    stretches: &[Stretch],
) -> Vec<Segment> {
    let part = |words: Vec<Word>, speaker| Segment {
        start: words[0].start,
        end: words[words.len() - 1].end,
        text: text_of(&words),
        words,
        speaker,
    };
    let (mut before, mut after) = (Vec::new(), Vec::new());
    for s in segments {
        if s.words.is_empty() {
            match (s.start + s.end) / 2.0 {
                m if m < a => before.push(s),
                m if m > b => after.push(s),
                _ => {}
            }
            continue;
        }
        let mid = |w: &Word| (w.start + w.end) / 2.0;
        let (mut l, mut r) = (Vec::new(), Vec::new());
        for w in s.words {
            if mid(&w) < a {
                l.push(w)
            } else if mid(&w) > b {
                r.push(w)
            }
        }
        if !l.is_empty() {
            before.push(part(l, s.speaker));
        }
        if !r.is_empty() {
            after.push(part(r, s.speaker));
        }
    }
    let mut last = before.last().and_then(|s| s.speaker);
    let new = new.into_iter().map(|mut s| {
        if !stretches.is_empty() {
            let over = |g: &Stretch| (g.end.min(s.end) - g.start.max(s.start)).max(0.0);
            let mut by: Vec<(u32, f64)> = Vec::new();
            for g in stretches {
                match by.iter_mut().find(|(n, _)| *n == g.speaker) {
                    Some((_, t)) => *t += over(g),
                    None => by.push((g.speaker, over(g))),
                }
            }
            let most = by
                .into_iter()
                .filter(|(_, t)| *t > 0.0)
                .max_by(|x, y| x.1.total_cmp(&y.1))
                .map(|(n, _)| n);
            s.speaker = most.or(last);
            last = s.speaker;
        }
        s
    });
    before.into_iter().chain(new).chain(after).collect()
}

/// The recording on either side of a passage that Transcribe again hears
/// with it, in seconds; only the words in the passage are kept (inside).
/// Two, by measure (spliced minutes of an internal set of everyday
/// recordings, 2026-12-11): v2 on the three English minutes 30 dB
/// down missed 12.7% of their words in the whole recording, and 3.9%, 3.6%,
/// 2.9%, 8.8% and 11.3% heard again with 0, 1, 2, 3 and 5 s about them;
/// the other models and languages were the same from 0 to 2 and worse past
/// it. On conv2.wav's 11 s that v2 writes nothing for, it wrote half with
/// none about it, all of it with 2 s, less with 5 and none with 10.
pub const PASSAGE_CONTEXT: f64 = 2.0;

/// The words of segments, heard with PASSAGE_CONTEXT about a to b, that
/// are the passage's: their middle in it, and none in the time of one of
/// old's words left in place (outside a to b) by more than a frame of the
/// model's (80 ms), which is that word heard again: one voice says one word
/// at a time. A word's middle alone kept conv2's "him." twice, its end
/// stretched by v2 into the pause after it (24.11-24.51 s, again
/// 24.35-25.23); each segment cut to its words, one with none gone.
pub fn inside(segments: Vec<Segment>, a: f64, b: f64, old: &[Segment]) -> Vec<Segment> {
    let mid = |x: f64, y: f64| (x + y) / 2.0;
    let near = |x: f64, y: f64| x < a + PASSAGE_CONTEXT || y > b - PASSAGE_CONTEXT;
    let kept: Vec<(f64, f64)> = old
        .iter()
        .flat_map(|s| &s.words)
        .filter(|w| !(a..=b).contains(&mid(w.start, w.end)) && near(w.start, w.end))
        .map(|w| (w.start, w.end))
        .collect();
    let again = |w: &Word| {
        kept.iter()
            .any(|&(x, y)| w.end.min(y) - w.start.max(x) > 0.08)
    };
    segments
        .into_iter()
        .filter_map(|mut s| {
            if s.words.is_empty() {
                let m = mid(s.start, s.end);
                return (a..=b).contains(&m).then_some(s);
            }
            s.words
                .retain(|w| (a..=b).contains(&mid(w.start, w.end)) && !again(w));
            let (first, last) = (s.words.first()?, s.words.last()?);
            s.start = first.start;
            s.end = last.end;
            s.text = text_of(&s.words);
            Some(s)
        })
        .collect()
}

/// A run's segments and marks of a stretch that starts at, in the
/// recording's time.
pub fn shifted(segments: &mut [Segment], marks: &mut [Mark], at: f64) {
    for s in segments {
        s.start += at;
        s.end += at;
        for w in &mut s.words {
            w.start += at;
            w.end += at;
        }
    }
    for m in marks {
        m.start += at;
        m.end += at;
    }
}

/// A chunk's speech onto the run's, each segment once: one that meets two
/// chunks comes with both.
fn add_speech(all: &mut Vec<Span>, more: &[Span]) {
    for s in more {
        if all.last().is_none_or(|l| s.start >= l.end) {
            all.push(*s);
        }
    }
}

/// A stretch of one speaker's speech, in seconds, its speaker numbered as
/// the segments are: the window's speaker bar. Stretches overlap where two
/// speak at once.
#[derive(Clone, Serialize, Deserialize)]
pub struct Stretch {
    pub start: f64,
    pub end: f64,
    pub speaker: u32,
}

/// Who said what, for a transcription with speakers: the diarizer's model
/// and a diarizer for it, fed the recording ahead of the transcription in the
/// same pass (Heard), and, once a run has heard the whole recording, each
/// speaker's stretches of speech.
pub struct Speakers<'a> {
    pub model: &'a Model,
    pub diar: &'a mut Diar,
    pub stretches: Vec<Stretch>,
    /// Whether a run heard the whole recording: not one stopped, nor one
    /// whose speakers were turned off partway. The transcript names its
    /// diarizer where it did, though no one spoke in it (the JSON's
    /// "speakers": [], as piquito-c's)
    pub heard: bool,
    /// Whether the window's switch has turned speakers off partway (off_when)
    off: Option<Box<dyn Fn() -> bool + 'a>>,
    /// What to say as a voice is held and the speakers are heard again
    /// (on_recheck)
    recheck: Option<Box<dyn Fn(f64, f64) + 'a>>,
}

impl<'a> Speakers<'a> {
    pub fn new(model: &'a Model, diar: &'a mut Diar) -> Speakers<'a> {
        Speakers {
            model,
            diar,
            stretches: Vec::new(),
            heard: false,
            off: None,
            recheck: None,
        }
    }

    /// Told (from, to), in seconds, as a voice is held and the diarizer hears
    /// the recording again from `from` to where it had got, the
    /// transcription waiting meanwhile (engine::Hold::notify): for the
    /// screen to say so ("Rechecking speakers").
    pub fn on_recheck(mut self, f: impl Fn(f64, f64) + 'a) -> Speakers<'a> {
        self.recheck = Some(Box::new(f));
        self
    }

    /// Speakers the window's switch can turn off while the run goes on
    /// (main.rs, quiet): from the next chunk the diarizer is fed no more,
    /// and the transcript has no speakers, as one transcribed without them.
    pub fn off_when(mut self, off: impl Fn() -> bool + 'a) -> Speakers<'a> {
        self.off = Some(Box::new(off));
        self
    }
}

/// The 80 ms pk_speakers averages the diarizer's rows over, in samples at
/// 16 kHz (Parakeet's encoder frame, which NeMo's rule was measured with): a
/// word's speaker needs the rows through the 80 ms its last sample is in.
const FRAME: i64 = 1280;

/// The speaker bar while find goes (its progress): the stretches of speech
/// in the diarizer's rows so far, each numbered as find numbers its speaker,
/// by first word, and only once that speaker has said a word whose rows are
/// all in, so that no stretch changes colour when the find ends. closed
/// holds those that have ended, in the order they could be numbered; open
/// those going where the rows stop, cut there. The stretches are
/// pk_speaker_segments' runs over one half, found as the rows come
/// (find_as_it_goes_is_found checks them against the end's). drawn counts
/// the times the bar started over: a voice held late takes rows already
/// given (find_in), every stretch is found again, and closed may then be
/// shorter than it was.
#[derive(Default)]
pub struct SoFar {
    pub closed: Vec<Stretch>,
    pub open: Vec<Stretch>,
    pub drawn: u32,
}

/// What of a find's bar its caller has passed on to the screen, which
/// keeps the stretches ended and is sent only the new ones (main.rs,
/// Finding; ios.rs and android.rs, the bar's JSON).
#[derive(Default)]
pub struct Sent {
    closed: usize,
    drawn: u32,
}

impl Sent {
    /// bar's stretches ended since the last call; and true where the bar
    /// started over since then: all of them then, in place of what the
    /// screen has. Taken as closed[sent..] alone, a 65-minute recording
    /// whose bar started over with 325 stretches after 341 were sent
    /// stopped the find (an iPhone 16e and the Simulator, 2026-12-05).
    pub fn more<'a>(&mut self, bar: &'a SoFar) -> (bool, &'a [Stretch]) {
        let again = bar.drawn != self.drawn;
        if again {
            self.drawn = bar.drawn;
            self.closed = 0;
        }
        let from = self.closed.min(bar.closed.len());
        self.closed = bar.closed.len();
        (again, &bar.closed[from..])
    }
}

/// find's bar as the diarizer's rows come (SoFar)
struct Growing {
    width: usize,
    /// samples a row: 160, 10 ms (pk_model_frame_seconds)
    row: i64,
    /// rows looked through for stretches
    scanned: usize,
    /// each column's stretch going where the rows stop: its first row
    going: Vec<Option<usize>>,
    /// stretches ended of columns not numbered yet: the column, its rows
    waiting: Vec<(usize, usize, usize)>,
    /// words given their speakers
    said: usize,
    number: Vec<u32>,
    count: u32,
    so_far: SoFar,
}

impl Growing {
    fn new(model: &Model) -> Growing {
        let width = model.speakers();
        Growing {
            width,
            row: (model.frame_seconds() * model.rate() as f64).round() as i64,
            scanned: 0,
            going: vec![None; width],
            waiting: Vec::new(),
            said: 0,
            number: vec![0; width],
            count: 0,
            so_far: SoFar::default(),
        }
    }

    /// The bar again for rows, all the diarizer has handed over, of the
    /// recording whose words are words.
    fn grow(&mut self, model: &Model, rows: &[f32], words: &[Span]) {
        let n = rows.len() / self.width.max(1);
        // the words whose rows are all in, numbered as find numbers them:
        // pk_speakers takes a word's frames and the one before, and frame
        // j's rows are those that start in it
        let (f, have) = (FRAME, n as i64 * self.row);
        let heard = words[self.said..]
            .iter()
            .take_while(|w| {
                let f0 = w.start / f;
                ((w.end + f - 1) / f).max(f0 + 1) * f <= have
            })
            .count();
        let k = self.said + heard;
        if k > self.said {
            for c in engine::speakers(model, rows, &words[self.said..k]) {
                let m = &mut self.number[c as usize];
                if *m == 0 {
                    self.count += 1;
                    *m = self.count;
                }
            }
            self.said = k;
        }
        for r in self.scanned..n {
            for (s, going) in self.going.iter_mut().enumerate() {
                match (*going, rows[r * self.width + s] > 0.5) {
                    (None, true) => *going = Some(r),
                    (Some(a), false) => {
                        self.waiting.push((s, a, r));
                        *going = None;
                    }
                    _ => {}
                }
            }
        }
        self.scanned = n;
        let (rate, row, number) = (model.rate() as f64, self.row, &self.number);
        let stretch = |s: usize, a: usize, b: usize| Stretch {
            start: (a as i64 * row) as f64 / rate,
            end: (b as i64 * row) as f64 / rate,
            speaker: number[s],
        };
        let closed = &mut self.so_far.closed;
        self.waiting.retain(|&(s, a, b)| {
            if number[s] == 0 {
                return true;
            }
            closed.push(stretch(s, a, b));
            false
        });
        self.so_far.open = self
            .going
            .iter()
            .enumerate()
            .filter_map(|(s, g)| g.filter(|_| number[s] > 0).map(|a| stretch(s, a, n)))
            .collect();
    }
}

/// Who said what in a finished transcript, from its recording x, without
/// transcribing it again: the diarizer (model and diar) over the whole of
/// x, each word given its speaker by NeMo's rule (pk_speakers), numbered
/// from 1 by first word as a transcription with speakers numbers them, and
/// a segment that two speakers share cut where the speaker changes, as
/// pk_sentences cuts one, each part's text its words' (text_of).
/// The segments, and each speaker's stretches for the bar. The window,
/// Android and iOS all find them here.
///
/// progress(fraction of x heard, the bar so far) comes after each hundredth
/// of it, for a meter and for the bar to fill in as the speakers are heard
/// (SoFar): x goes to the diarizer in pieces, whose sizes change none of its
/// rows (pk_diar_feed; find_in_pieces_is_whole checks it).
pub fn find(
    model: &Model,
    diar: &mut Diar,
    x: &[f32],
    segments: Vec<Segment>,
    progress: impl FnMut(f64, &SoFar),
) -> Result<(Vec<Segment>, Vec<Stretch>), String> {
    find_in(model, diar, &x, segments, progress)
}

/// The same of a recording still being read (LIB-8's Growing): the
/// diarizer hears each piece as the decoder gets to it, so that finding the
/// speakers of a transcript whose recording is not in the cache takes about
/// as long as the decoder or the diarizer alone, not the two one after the
/// other. Its rows are those of find on the decoded array: the pieces' sizes
/// change none of them (pk_diar_feed), and the samples are the same bits
/// (decode_fd_into). The progress is over the container's length until the
/// decoder ends. A recording that fails or is cancelled fails the call.
pub fn find_growing(
    model: &Model,
    diar: &mut Diar,
    x: &engine::Growing,
    segments: Vec<Segment>,
    progress: impl FnMut(f64, &SoFar),
) -> Result<(Vec<Segment>, Vec<Stretch>), String> {
    find_in(model, diar, &x, segments, progress)
}

fn find_in(
    model: &Model,
    diar: &mut Diar,
    x: &impl Recording,
    segments: Vec<Segment>,
    mut progress: impl FnMut(f64, &SoFar),
) -> Result<(Vec<Segment>, Vec<Stretch>), String> {
    let rate = model.rate() as f64;
    let at = |s: f64| (s * rate).round() as i64;
    let spans: Vec<Span> = segments
        .iter()
        .flat_map(|s| s.words.iter())
        .map(|w| Span {
            start: at(w.start),
            end: at(w.end),
        })
        .collect();
    // the held run (libpiquito docs/SHORT_SPEAKERS.md), asked for its rows a
    // hundredth of the recording at a time, a second at least, for the bar;
    // a voice held later takes rows given back, and the bar is drawn again
    let mut hold = engine::Hold::new(diar, model, x.source())?;
    let width = model.speakers();
    let row = (model.frame_seconds() * model.rate() as f64)
        .round()
        .max(1.0) as usize;
    let mut bar = Growing::new(model);
    let mut given = 0;
    let mut drawn = 0;
    loop {
        let piece = (x.length().max(given * row) / 100).max(model.rate()) / row;
        let (rows, from) = hold.to(given + piece.max(1))?;
        let n = rows.len() / width;
        if from < given {
            drawn += 1;
            bar = Growing::new(model);
            bar.so_far.drawn = drawn;
        }
        bar.grow(model, rows, &spans);
        progress(
            (n * row) as f64 / x.length().max(n * row).max(1) as f64,
            &bar.so_far,
        );
        if n < given + piece.max(1) {
            break;
        }
        given = n;
    }
    let held = hold.end()?;
    // all of it heard, the bar's last before the end's (a held run's rows
    // stop short of the samples' end by a part of a row)
    progress(1.0, &bar.so_far);
    let rows = held.rows.clone();
    let mut column = engine::speakers(model, &rows, &spans);
    held.others(&spans, &mut column);
    let mut number = vec![0u32; model.speakers()];
    let mut count = 0;
    let mut said = column.iter().map(|&c| {
        // "other": a held voice that took no number
        if c < 0 {
            return 0;
        }
        let n = &mut number[c as usize];
        if *n == 0 {
            count += 1;
            *n = count;
        }
        *n
    });
    let mut out = Vec::new();
    for s in segments {
        let who: Vec<u32> = s.words.iter().map(|_| said.next().unwrap_or(1)).collect();
        if who.windows(2).all(|p| p[0] == p[1]) {
            let speaker = who.first().copied().unwrap_or(1);
            out.push(Segment {
                speaker: Some(speaker),
                ..s
            });
            continue;
        }
        // a run of one speaker's words, a segment of its own
        let mut k = 0;
        while k < s.words.len() {
            let mut e = k + 1;
            while e < s.words.len() && who[e] == who[k] {
                e += 1;
            }
            let words = s.words[k..e].to_vec();
            out.push(Segment {
                start: words[0].start,
                end: words[words.len() - 1].end,
                text: text_of(&words),
                words,
                speaker: Some(who[k]),
            });
            k = e;
        }
    }
    let stretches = engine::speaker_segments(model, &rows)
        .into_iter()
        .filter_map(|g| {
            let n = *number.get(g.speaker as usize)?;
            (n > 0).then(|| Stretch {
                start: g.start as f64 / rate,
                end: g.end as f64 / rate,
                speaker: n,
            })
        })
        .chain(others(&held, rate))
        .collect();
    Ok((out, stretches))
}

/// Transcribe x, calling progress(fraction of the audio done, the segments
/// just finished) after each chunk; stop(), before the first and after each
/// but the last, says whether to stop there. With speakers, each segment is
/// one speaker's and says whose. The segments, and whether they are all of
/// it.
///
/// A sentence a chunk ends in the middle of is carried into the next: a
/// chunk's last word ends a segment only where a sentence ends or the
/// recording does, as any other word does. The engine cuts its chunks at the
/// silences, of at most 30 s, so about half of them fall inside a sentence
/// (long40: 150 of 310 cuts with v2, 133 with v3, libpiquito's count), and
/// each became a sentence's end on the screen; with the far side of a cut
/// heard as context (libpiquito's stitch) the model rarely punctuates one
/// (the 26 English test clips: false sentence ends at the cuts, v2 37% to
/// 1%, v3 19% to 4%), so a chunk that ends with no . ? or ! is almost
/// always one still in mid-sentence.
pub fn run(
    model: &Model,
    asr: &mut Asr,
    x: &[f32],
    speakers: Option<&mut Speakers>,
    progress: impl FnMut(f64, &[Segment]),
    stop: impl Fn() -> bool,
) -> Result<(Vec<Segment>, bool), String> {
    run_windows(model, asr, x, None, speakers, progress, stop)
        .map(|(segs, _, _, whole)| (segs, whole))
}

/// A chunk the engine transcribed, for measuring its cuts (piquito-cli's
/// --json): the stretch of the recording whose words are its own (pk_chunk_out.at),
/// in seconds, how many of the transcript's words are its, in order, how
/// many stretches of it were heard again (pk_asr_transcribe's retry), and
/// its tokens.
#[derive(Clone)]
pub struct Window {
    pub start: f64,
    pub end: f64,
    pub words: usize,
    pub retried: i32,
    pub tokens: Vec<Token>,
}

/// A token of a chunk, as piquito-c's JSON has one: its id, its piece of the
/// vocabulary (Model::piece), and when the model wrote it, [start, end) in
/// milliseconds of the recording, a half rounded up, as pk_twords rounds a
/// word's.
#[derive(Clone)]
pub struct Token {
    pub id: i32,
    pub piece: Vec<u8>,
    pub start: i64,
    pub end: i64,
}

/// A chunk's window, its tokens' pieces from model.
fn window(model: &Model, c: &Done, words: usize) -> Window {
    let rate = model.rate() as i64;
    let ms = |sample: i64| (sample * 1000 + rate / 2) / rate;
    Window {
        start: c.start as f64 / rate as f64,
        end: c.end as f64 / rate as f64,
        words,
        retried: c.retried,
        tokens: c
            .heard
            .toks
            .iter()
            .map(|k| Token {
                id: k.id,
                piece: model.piece(k.id),
                start: ms(c.start + k.start as i64),
                end: ms(c.start + k.end as i64),
            })
            .collect(),
    }
}

/// A run's sentences, each chunk's window, the passages where the model
/// likely failed, and whether it went to the end.
pub type Ran = (Vec<Segment>, Vec<Window>, Vec<Mark>, bool);

/// run(), and each chunk's window; with opening, one in a language another
/// model here transcribes ends as soon as that is known (run_growing).
pub fn run_windows(
    model: &Model,
    asr: &mut Asr,
    x: &[f32],
    opening: Option<&mut Opening>,
    speakers: Option<&mut Speakers>,
    progress: impl FnMut(f64, &[Segment]),
    stop: impl Fn() -> bool,
) -> Result<Ran, String> {
    let asked = asr.asking(model).language;
    let call = |each: &mut dyn FnMut(&Done) -> bool| asr.transcribe(x, each);
    run_with(
        model,
        &x,
        asked,
        call,
        opening,
        speakers,
        progress,
        stop,
        || 0,
    )
}

/// How a recording begins, where another model here transcribes a language
/// better than the one in use (editions::beside): the model in use starts
/// on it, the words it writes tell the language (pk_language_guess), and one
/// in such a language ends the run there, its own model to transcribe it
/// from the start. Any other goes on with nothing lost. What is transcribed
/// while it is not known yet is held back, so that nothing shows of a run
/// that ends so.
///
/// Nano's guess from the first 30 s was right for 664 of 666 Japanese
/// recordings, and said nothing of 2; for 184 in English it never said
/// Japanese, and said nothing of 34 (2026-12-22). One it says nothing of
/// stays with the model in use, after HEARS chunks with words in them.
pub struct Opening {
    languages: Vec<String>,
    words: Vec<TWord>,
    chunks: usize,
    held: Vec<Segment>,
    known: bool,
    /// the language it is in, where that is one of languages: the run
    /// ended, for that language's model
    pub other: Option<String>,
}

/// The chunks with words, about 30 s each, an opening is told by
const HEARS: usize = 3;

impl Opening {
    /// For the languages another model here transcribes, None for none.
    pub fn of<S: Into<String>>(languages: impl IntoIterator<Item = S>) -> Option<Opening> {
        let languages: Vec<String> = languages.into_iter().map(Into::into).collect();
        (!languages.is_empty()).then(|| Opening {
            languages,
            words: Vec::new(),
            chunks: 0,
            held: Vec::new(),
            known: false,
            other: None,
        })
    }

    /// A chunk's words heard: true where the run ends for another model.
    fn hear(&mut self, words: Vec<TWord>, last: bool) -> bool {
        if self.known {
            return false;
        }
        self.chunks += usize::from(!words.is_empty());
        self.words.extend(words);
        let l = engine::language(&self.words);
        self.known = l.is_some() || self.chunks >= HEARS || last;
        self.other = l.filter(|l| self.languages.contains(l));
        self.other.is_some()
    }

    /// The segments to show now: none while the language is not known,
    /// then those held and new.
    fn show(&mut self, new: &[Segment]) -> Vec<Segment> {
        let mut out = std::mem::take(&mut self.held);
        out.extend_from_slice(new);
        if !self.known {
            self.held = std::mem::take(&mut out);
        }
        out
    }
}

/// run() of a recording still being read (LIB-8): its sentences as the
/// chunks come, while the decoder fills x, the progress against the
/// container's length until the end. Where the run goes to the end, the
/// transcript is made again from every chunk's last coming, in order, as
/// run() makes it from the decoded array: the same sentences, words and
/// speakers, a provisional chunk's retried words in their places, which
/// the apps put in place of what they showed (the transcript at the end).
/// With opening, one in a language another model here transcribes ends as
/// soon as that is known, not whole, opening.other the language.
pub fn run_growing(
    model: &Model,
    asr: &mut Asr,
    x: &engine::Growing,
    opening: Option<&mut Opening>,
    speakers: Option<&mut Speakers>,
    progress: impl FnMut(f64, &[Segment]),
    stop: impl Fn() -> bool,
) -> Result<(Vec<Segment>, Vec<Mark>, bool), String> {
    let asked = asr.asking(model).language;
    let call = |each: &mut dyn FnMut(&Done) -> bool| asr.transcribe_growing(x, each);
    run_with(
        model,
        &x,
        asked,
        call,
        opening,
        speakers,
        progress,
        stop,
        || x.estimate(),
    )
    .map(|(segs, _, marks, whole)| (segs, marks, whole))
}

/// A chunk as it came last (Done's own copy), for the transcript made again
/// at a growing recording's end.
struct Kept {
    start: i64,
    end: i64,
    heard: engine::Heard,
    retried: i32,
    speech: Vec<engine::Span>,
}

/// The run of a recording, a decoded array's or a growing one's: call runs
/// the transcription with the chunk callback it is given; estimate, the
/// recording's samples while pk_chunk_out's total is 0. asked, the language
/// the model was told, is its sentences' and marks' language from the
/// first chunk, as piquito-c's --language is.
#[allow(clippy::too_many_arguments)]
fn run_with<X: Recording>(
    model: &Model,
    x: &X,
    asked: Option<String>,
    call: impl FnOnce(&mut dyn FnMut(&Done) -> bool) -> Result<bool, String>,
    mut opening: Option<&mut Opening>,
    speakers: Option<&mut Speakers>,
    mut progress: impl FnMut(f64, &[Segment]),
    stop: impl Fn() -> bool,
    estimate: impl Fn() -> usize,
) -> Result<Ran, String> {
    let mut all = Vec::new();
    let mut windows = Vec::new();
    if stop() {
        return Ok((all, windows, Vec::new(), false));
    }
    let mut heard = speakers.map(|s| Heard::new(s, x.source())).transpose()?;
    // speakers turned off partway (Speakers::off_when)
    let mut dropped = false;
    let mut open = Open::asked(asked.as_deref());
    let mut done = 0.0;
    // the diarizer's trouble, which ends the run as the chunk callback can't
    let mut failed = None;
    // each chunk as it came last, by its place; whether any came twice
    let mut kept: Vec<Option<Kept>> = Vec::new();
    let mut again = false;
    let whole = call(&mut |c: &Done| {
        if kept.len() <= c.i {
            kept.resize_with(c.i + 1, || None);
        }
        let first = kept[c.i].is_none();
        kept[c.i] = Some(Kept {
            start: c.start,
            end: c.end,
            heard: c.heard.clone(),
            retried: c.retried,
            speech: c.speech.clone(),
        });
        // a provisional chunk's second coming: its words go into the
        // transcript made again at the end
        if !first {
            again = true;
            return !c.last && stop();
        }
        // in a language another model here transcribes: this run ends
        if let Some(o) = opening.as_deref_mut() {
            if o.hear(c.heard.twords(c.start, model.rate()), c.last) {
                return true;
            }
        }
        let stopping = !c.last && stop();
        let held = open.words.len();
        // the recording's end, or where it stops: the sentence still open ends
        let end = c.last || stopping;
        if heard.as_ref().is_some_and(|h| h.turned_off()) {
            heard = None;
            dropped = true;
        }
        let spk = match heard.as_mut().map(|h| h.words(c)).transpose() {
            Ok(s) => s,
            Err(why) => {
                failed = Some(why);
                return true;
            }
        };
        let segs = sentences(model, c, spk.as_deref(), end, &mut open);
        // its words: those it ended in sentences and those it left open,
        // less the ones open from before it
        let words = (segs.iter().map(|s| s.words.len()).sum::<usize>() + open.words.len())
            .saturating_sub(held);
        windows.push(window(model, c, words));
        done = match c.total {
            0 => (c.end as f64 / estimate().max(1) as f64).min(0.99),
            total => c.done as f64 / total as f64,
        };
        match opening.as_deref_mut() {
            Some(o) => progress(done, &o.show(&segs)),
            None => progress(done, &segs),
        }
        all.extend(segs);
        stopping
    })?;
    if let Some(why) = failed {
        return Err(why);
    }
    if opening.is_some_and(|o| o.other.is_some()) {
        return Ok((Vec::new(), Vec::new(), Vec::new(), false));
    }
    // the passages where the model likely failed, of a run heard to its
    // end: from every chunk as it came last
    let marks = if whole {
        let (mut tw, mut sp) = (Vec::new(), Vec::new());
        for k in kept.iter().flatten() {
            let w = k.heard.twords(k.start, model.rate());
            let ends = word_ends(k.start, k.end, &k.heard, &w, model.rate() as i64);
            tw.extend(w.into_iter().zip(ends).map(|(w, e)| TWord {
                end: e,
                said: e,
                ..w
            }));
            add_speech(&mut sp, &k.speech);
        }
        marks_of(model, asked.as_deref(), &tw, &sp)
    } else {
        Vec::new()
    };
    // a growing recording heard to its end, or one with speakers: the
    // transcript as the decoded array's run makes it, from each chunk's
    // last coming, and its speakers from the held run's rows as they ended
    if whole && (again || x.growing() || heard.is_some()) {
        if let Some(h) = heard.as_mut() {
            h.end()?;
            h.renumber();
        }
        let n = kept.len();
        let mut open = Open::asked(asked.as_deref());
        let (mut segs, mut wins) = (Vec::new(), Vec::new());
        for (i, k) in kept.iter().enumerate() {
            let Some(k) = k else {
                return Err("a chunk did not come".into());
            };
            let c = Done {
                i,
                provisional: false,
                start: k.start,
                end: k.end,
                heard: &k.heard,
                retried: k.retried,
                last: i + 1 == n,
                done: 0,
                total: 0,
                speech: k.speech.clone(),
            };
            let held = open.words.len();
            let spk = heard.as_mut().map(|h| h.words(&c)).transpose()?;
            let s = sentences(model, &c, spk.as_deref(), c.last, &mut open);
            let words = (s.iter().map(|s| s.words.len()).sum::<usize>() + open.words.len())
                .saturating_sub(held);
            wins.push(window(model, &c, words));
            segs.extend(s);
        }
        segs.extend(open.close());
        all = segs;
        windows = wins;
        if dropped {
            for s in all.iter_mut() {
                s.speaker = None;
            }
        }
        if let Some(h) = heard {
            h.stretches()?;
        }
        return Ok((all, windows, marks, whole));
    }
    // a sentence still open where the engine ended with no last chunk to close it
    let mut rest: Vec<Segment> = open.close().into_iter().collect();
    // none of the speakers found before they were turned off: the
    // transcript is one without them, whose speakers the switch finds
    // again from the recording
    if dropped {
        for s in all.iter_mut().chain(rest.iter_mut()) {
            s.speaker = None;
        }
    }
    if !rest.is_empty() {
        progress(done, &rest);
        all.extend(rest);
    }
    if let (Some(h), true) = (heard, whole) {
        h.stretches()?;
    }
    Ok((all, windows, marks, whole))
}

/// A recording as run_with and find read it beside the transcription, for
/// the held run, which reads it as the library does (pk_audio): a growing
/// one's samples once the decoder has them.
trait Recording {
    /// Whether it is still being read as it is transcribed.
    fn growing(&self) -> bool;
    /// Its length in samples: a growing one's the container's word for it
    /// until the decoder ends (Growing::estimate).
    fn length(&self) -> usize;
    /// As the library reads it, for the held run (engine::Hold).
    fn source(&self) -> engine::Source<'_>;
}

impl Recording for &[f32] {
    fn growing(&self) -> bool {
        false
    }
    fn length(&self) -> usize {
        self.len()
    }
    fn source(&self) -> engine::Source<'_> {
        engine::Source::Floats(self)
    }
}

impl Recording for &engine::Growing {
    fn growing(&self) -> bool {
        true
    }
    fn length(&self) -> usize {
        self.estimate()
    }
    fn source(&self) -> engine::Source<'_> {
        engine::Source::Growing(self)
    }
}

/// What a run with speakers keeps (Speakers): the held run (engine::Hold,
/// libpiquito docs/SHORT_SPEAKERS.md), its rows so far, whether it has given
/// them all, and each diarizer column's speaker, numbered from 1 in the
/// order its first word comes (0 until it says one), as piquito-c numbers
/// them (cli.c's chunk_words); the library's columns are numbered by who
/// speaks first. A voice under a minute that has gone quiet is taken out of
/// the diarizer's numbers later in the run, and the rows from before its
/// first word are heard again: the speakers named while it goes are the
/// rows' as they stand, and the transcript is made again at the end from
/// the rows as they ended (run_with), a held voice that took no number
/// speaker 0, "other" (pk_held_others).
struct Heard<'h> {
    model: &'h Model,
    hold: Option<engine::Hold<'h>>,
    held: Option<engine::Held>,
    stretches: &'h mut Vec<Stretch>,
    heard: &'h mut bool,
    off: Option<&'h (dyn Fn() -> bool + 'h)>,
    rows: Vec<f32>,
    ended: bool,
    number: Vec<u32>,
    count: u32,
}

impl<'h> Heard<'h> {
    fn new<'a: 'h>(s: &'h mut Speakers<'a>, x: engine::Source<'h>) -> Result<Heard<'h>, String> {
        let Speakers {
            model,
            diar,
            stretches,
            heard,
            off,
            recheck,
        } = s;
        let model: &'h Model = model;
        stretches.clear();
        let mut hold = engine::Hold::new(diar, model, x)?;
        if let Some(f) = recheck.as_deref() {
            hold.notify(f);
        }
        Ok(Heard {
            model,
            hold: Some(hold),
            held: None,
            stretches,
            heard,
            off: off.as_deref(),
            rows: Vec::new(),
            ended: false,
            number: vec![0; model.speakers()],
            count: 0,
        })
    }

    fn turned_off(&self) -> bool {
        self.off.is_some_and(|off| off())
    }

    /// The speaker of each of a chunk's words: the held run's rows asked
    /// for until they cover the 80 ms the chunk's last word ends in, or are
    /// all there are (pk_hold_to), then each word's by NeMo's rule
    /// (pk_speakers), its samples from the recording's start, as piquito-c's
    /// are; once the run has ended, a held voice that took no number
    /// "other", 0. A word the model has no time for takes the samples where
    /// the word before it ended.
    fn words(&mut self, c: &Done) -> Result<Vec<i32>, String> {
        let row = (self.model.frame_seconds() * self.model.rate() as f64).round() as i64;
        let width = self.model.speakers();
        let mut last = 0i64;
        let spans: Vec<Span> = c
            .heard
            .words
            .iter()
            .map(|w| {
                let (start, end) = if w.start < 0 {
                    (last, last)
                } else {
                    (w.start as i64, w.end as i64)
                };
                last = end;
                Span {
                    start: c.start + start,
                    end: c.start + end,
                }
            })
            .collect();
        // through the end of the 80 ms holding the last word's last sample
        let need = spans
            .last()
            .map_or(0, |w| ((w.end - 1).max(0) / FRAME + 1) * FRAME);
        let want = ((need + row - 1) / row).max(0) as usize;
        if !self.ended && self.rows.len() / width < want {
            if let Some(hold) = self.hold.as_mut() {
                let (rows, from) = hold.to(want)?;
                // the rows from `from` on as the run has them now: a voice
                // held took some back and they were heard again
                self.rows.truncate((from * width).min(self.rows.len()));
                self.rows.extend_from_slice(&rows[self.rows.len()..]);
                self.ended = rows.len() / width < want;
            }
        }
        let mut column = engine::speakers(self.model, &self.rows, &spans);
        if let Some(held) = &self.held {
            held.others(&spans, &mut column);
        }
        Ok(column
            .iter()
            .map(|&col| match col {
                // "other": a held voice that took no number
                c if c < 0 => 0,
                c => {
                    let n = &mut self.number[c as usize];
                    if *n == 0 {
                        self.count += 1;
                        *n = self.count;
                    }
                    *n as i32
                }
            })
            .collect())
    }

    /// The run heard to its end (pk_hold_end): the rows as they ended, the
    /// held voices placed and one voice's two numbers joined, for the
    /// transcript made again from them.
    fn end(&mut self) -> Result<(), String> {
        if let Some(hold) = self.hold.take() {
            let held = hold.end()?;
            self.rows = held.rows.clone();
            self.held = Some(held);
            self.ended = true;
        }
        Ok(())
    }

    /// Speakers numbered anew by their first words, for the transcript made
    /// again from the start (run_with): the rows stay, as the recording's.
    fn renumber(&mut self) {
        self.number.iter_mut().for_each(|n| *n = 0);
        self.count = 0;
    }

    /// The recording heard through: each speaker's stretches of speech, from
    /// every row, for those who said a word, numbered as their segments are,
    /// and a held voice's that took no number, "other", 0.
    fn stretches(mut self) -> Result<(), String> {
        self.end()?;
        let rate = self.model.rate() as f64;
        let mut out: Vec<Stretch> = engine::speaker_segments(self.model, &self.rows)
            .into_iter()
            .filter_map(|g| {
                let n = *self.number.get(g.speaker as usize)?;
                (n > 0).then(|| Stretch {
                    start: g.start as f64 / rate,
                    end: g.end as f64 / rate,
                    speaker: n,
                })
            })
            .collect();
        if let Some(held) = &self.held {
            out.extend(others(held, rate));
        }
        *self.stretches = out;
        *self.heard = true;
        Ok(())
    }
}

/// A held run's voices that took no number, as stretches of "other", 0,
/// in the order of the rest (start, then speaker).
fn others(held: &engine::Held, rate: f64) -> Vec<Stretch> {
    held.held
        .iter()
        .filter(|(_, _, s)| s.is_none())
        .map(|&(start, end, _)| Stretch {
            start: start as f64 / rate,
            end: end as f64 / rate,
            speaker: 0,
        })
        .collect()
}

/// The words a chunk ended with after its last sentence: the sentence it
/// ended in the middle of, its words in the recording's time as
/// pk_sentences reads them (pk_twords); where each ends on the screen
/// (word_ends); each one's speaker, with speakers; and the words' language,
/// once pk_language_guess says.
#[derive(Default)]
struct Open {
    words: Vec<TWord>,
    ends: Vec<i64>,
    // each word's speaker, with speakers (Heard::words)
    spk: Vec<i32>,
    lang: Option<String>,
    // the words so far, until pk_language_guess names their language
    heard: Vec<TWord>,
}

impl Open {
    /// None open yet, in the language the model was told, if it was.
    fn asked(language: Option<&str>) -> Open {
        Open {
            lang: language.map(str::to_string),
            ..Default::default()
        }
    }

    /// The open sentence as a segment, if there is one, and none open after.
    fn close(&mut self) -> Option<Segment> {
        if self.words.is_empty() {
            return None;
        }
        let words = std::mem::take(&mut self.words);
        let ends = std::mem::take(&mut self.ends);
        let spk = std::mem::take(&mut self.spk);
        Some(segment(&words, &ends, spk.first().map(|&s| s as u32)))
    }
}

/// Where each of a chunk's words ends, in ms of the recording: at its last
/// token's end, but no later than the chunk's (the end of the audio it was
/// heard in), nor than the next word's start, and no earlier than its own,
/// as piquito-c's word_ends has it. A token's length is the model's guess,
/// and a chunk's last word often runs past the chunk (in 67 of a 37-minute
/// podcast's 89 chunks, libpiquito 3712e60), into the next chunk's first
/// word. A chunk's words all start inside it. A word the model has no time
/// for ends where pk_twords put it.
fn word_ends(start: i64, end: i64, heard: &engine::Heard, tw: &[TWord], rate: i64) -> Vec<i64> {
    let ms = |sample: i64| (sample * 1000 + rate / 2) / rate;
    let w = &heard.words;
    let stop = end - start;
    (0..w.len())
        .map(|k| {
            if w[k].start < 0 {
                return tw[k].end;
            }
            let mut e = (w[k].end as i64).min(stop);
            if let Some(n) = w.get(k + 1).filter(|n| n.start >= 0) {
                e = e.min(n.start as i64);
            }
            ms(start + e.max(w[k].start as i64))
        })
        .collect()
}

/// Words as a segment: their texts joined, a space before each that is not
/// glued, each word timed in seconds (its end, ends'), and whose they are,
/// where there are speakers.
fn segment(tw: &[TWord], ends: &[i64], speaker: Option<u32>) -> Segment {
    let words: Vec<Word> = tw
        .iter()
        .zip(ends)
        .map(|(w, &e)| Word {
            start: w.start as f64 / 1000.0,
            end: e as f64 / 1000.0,
            text: w.text.clone(),
            glued: w.glued,
        })
        .collect();
    Segment {
        start: words.first().map_or(0.0, |w| w.start),
        end: words.last().map_or(0.0, |w| w.end),
        text: text_of(&words),
        words,
        speaker,
    }
}

/// A chunk's words as sentences, after the words open before it
/// (pk_sentences): spk, each word's speaker, with speakers, a change of which
/// ends a sentence too; done, whether the chunk is the recording's last. The
/// words after the last sentence are left open, for the next chunk.
fn sentences(
    model: &Model,
    c: &Done,
    spk: Option<&[i32]>,
    done: bool,
    open: &mut Open,
) -> Vec<Segment> {
    let rate = model.rate();
    let tw = c.heard.twords(c.start, rate);
    open.ends
        .extend(word_ends(c.start, c.end, c.heard, &tw, rate as i64));
    if let Some(s) = spk {
        open.spk.extend_from_slice(s);
    }
    let with = spk.is_some();
    // the words' language, for pk_sentences's rules of one language's:
    // English for a model of English alone, else pk_language_guess's once
    // it names one
    if open.lang.is_none() {
        match crate::model::entry(&model.name()) {
            Some(e) if e.languages == ["en"] => open.lang = Some("en".into()),
            _ => {
                open.heard.extend(tw.iter().cloned());
                open.lang = crate::engine::language(&open.heard);
                if open.lang.is_some() {
                    open.heard = Vec::new();
                }
            }
        }
    }
    open.words.extend(tw);
    let found = engine::sentences(
        &open.words,
        with.then_some(open.spk.as_slice()),
        open.lang.as_deref(),
        done,
    )
    .unwrap_or_default();
    let out: Vec<Segment> = found
        .iter()
        .map(|s| {
            let r = s.first as usize..(s.first + s.n) as usize;
            let speaker = with.then(|| open.spk[s.first as usize] as u32);
            segment(&open.words[r.clone()], &open.ends[r], speaker)
        })
        .collect();
    let used = found.last().map_or(0, |s| (s.first + s.n) as usize);
    open.words.drain(..used);
    open.ends.drain(..used);
    if with {
        open.spk.drain(..used);
    }
    out
}

#[cfg(test)]
mod opening {
    use super::{Opening, Segment, TWord, HEARS};

    /// What an opening's words tell, and what it holds back: one in Japanese
    /// ends the run for the model of Japanese, one in English goes on and
    /// shows what it held, and one that says nothing of its language goes on
    /// after HEARS chunks with words.
    #[test]
    fn an_opening_tells_the_language() {
        let words = |text: &str, glued: bool| -> Vec<TWord> {
            text.split(' ')
                .map(|w| TWord {
                    text: w.into(),
                    glued,
                    ..Default::default()
                })
                .collect()
        };
        let ja = "この 地域 の 医療 人材 を 計画的 に 育成 して いく こと が 重要 で ございます";
        let en =
            "this is what we have been told and it is not the first time that they have said so";
        let line = |t: &str| Segment {
            start: 0.0,
            end: 1.0,
            text: t.into(),
            words: Vec::new(),
            speaker: None,
        };
        assert!(Opening::of([""; 0]).is_none());

        let mut o = Opening::of(["ja"]).unwrap();
        assert!(o.hear(words(ja, true), false));
        assert_eq!(o.other.as_deref(), Some("ja"));

        let mut o = Opening::of(["ja"]).unwrap();
        assert!(!o.hear(Vec::new(), false));
        assert!(o.show(&[]).is_empty());
        assert!(!o.hear(words("okay", false), false));
        assert!(o.show(&[line("okay")]).is_empty());
        assert!(!o.hear(words(en, false), false));
        assert_eq!(o.show(&[line("this")]).len(), 2);
        assert_eq!(o.show(&[line("is")]).len(), 1);
        assert_eq!(o.other, None);
        // told once: words in Japanese later change nothing
        assert!(!o.hear(words(ja, true), false));

        let mut o = Opening::of(["ja"]).unwrap();
        for n in 1..=HEARS {
            assert!(!o.hear(words("okay", false), false));
            assert_eq!(o.show(&[line("okay")]).len(), if n < HEARS { 0 } else { n });
        }
    }
}

#[cfg(test)]
mod passage {
    use super::{passage_cut, splice, Segment, Stretch, Word};

    fn seg(words: &[(f64, f64, &str)], speaker: Option<u32>) -> Segment {
        let words: Vec<Word> = words
            .iter()
            .map(|&(start, end, text)| Word {
                start,
                end,
                text: text.into(),
                glued: false,
            })
            .collect();
        Segment {
            start: words[0].start,
            end: words[words.len() - 1].end,
            text: super::text_of(&words),
            words,
            speaker,
        }
    }

    /// A gap of no words (conv2's 24.5 to 35.6 s): heard again from the
    /// word before's end to the word after's start, the new words between
    /// the two sentences and nothing of theirs heard twice.
    #[test]
    fn a_gap_is_filled() {
        let old = vec![
            seg(&[(21.8, 22.5, "Stuff"), (22.6, 24.5, "him.")], None),
            seg(&[(35.6, 36.0, "Hullo,"), (36.1, 36.5, "Bertie.")], None),
        ];
        let (a, b) = passage_cut(&old, 24.513, 35.552, 60.0);
        assert_eq!((a, b), (24.5, 35.6));
        let new = vec![seg(&[(25.0, 25.5, "Hoorah"), (25.6, 26.0, "boys.")], None)];
        let out = splice(old, a, b, new, &[]);
        let texts: Vec<&str> = out.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(texts, ["Stuff him.", "Hoorah boys.", "Hullo, Bertie."]);
    }

    /// A loop's words inside the passage go, those of its sentence outside
    /// it stay, as segments of their own; the new words take the speaker
    /// heard most over them.
    #[test]
    fn a_loop_is_replaced() {
        let old = vec![seg(
            &[
                (10.0, 10.4, "We"),
                (10.5, 11.0, "said"),
                (12.0, 12.4, "go"),
                (12.5, 12.9, "go"),
                (13.0, 13.4, "go"),
                (20.0, 20.5, "then."),
            ],
            Some(1),
        )];
        let (a, b) = passage_cut(&old, 11.5, 19.0, 60.0);
        assert_eq!((a, b), (11.0, 20.0));
        let new = vec![seg(&[(12.0, 12.5, "going"), (12.6, 13.0, "home")], None)];
        let heard = [
            Stretch {
                start: 9.0,
                end: 12.2,
                speaker: 1,
            },
            Stretch {
                start: 12.2,
                end: 19.0,
                speaker: 2,
            },
        ];
        let out = splice(old, a, b, new, &heard);
        let got: Vec<(&str, Option<u32>)> =
            out.iter().map(|s| (s.text.as_str(), s.speaker)).collect();
        assert_eq!(
            got,
            [
                ("We said", Some(1)),
                ("going home", Some(2)),
                ("then.", Some(1))
            ]
        );
    }

    /// conv2's edges as v2 heard them with 2 s about the cut: the words
    /// before and after it heard again, one stretched into the pause, go;
    /// the passage's own stay.
    #[test]
    fn words_heard_twice_go() {
        let old = vec![
            seg(
                &[(23.63, 24.11, "counselled"), (24.11, 24.51, "him.")],
                None,
            ),
            seg(&[(35.55, 35.95, "Hullo,"), (35.95, 36.35, "Bertie")], None),
        ];
        let heard = vec![
            seg(&[(23.63, 24.35, "counseled"), (24.35, 25.23, "him.")], None),
            seg(&[(25.23, 25.63, "After"), (34.19, 35.15, "Angor.")], None),
            seg(&[(35.47, 35.87, "Hello,"), (35.87, 36.51, "Bertie.")], None),
        ];
        let out = super::inside(heard, 24.51, 35.55, &old);
        let texts: Vec<&str> = out.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(texts, ["After Angor."]);
    }

    /// At the recording's edges the cut runs to them.
    #[test]
    fn edges() {
        let old = vec![seg(&[(30.0, 31.0, "end.")], None)];
        assert_eq!(passage_cut(&old, 2.0, 20.0, 40.0), (0.0, 30.0));
        assert_eq!(passage_cut(&old, 32.0, 39.0, 40.0), (31.0, 40.0));
    }
}

#[cfg(test)]
mod sent {
    use super::{Sent, SoFar, Stretch};

    fn bar(n: usize, drawn: u32) -> SoFar {
        let closed = (0..n)
            .map(|i| Stretch {
                start: i as f64,
                end: i as f64 + 0.5,
                speaker: 1,
            })
            .collect();
        SoFar {
            closed,
            open: Vec::new(),
            drawn,
        }
    }

    /// The stretches a find's caller passes on: the new ones as the bar
    /// grows, and all of them, said to be so, once it has started over,
    /// shorter than it was (341 then 325, the recording that stopped a
    /// find) or longer.
    #[test]
    fn a_bar_started_over_is_sent_whole() {
        let mut sent = Sent::default();
        // (the bar's length, the times it started over) and what goes on:
        // whether as a whole, how many, the first one's start
        for (n, drawn, again, count, first) in [
            (300, 0, false, 300, 0.0),
            (341, 0, false, 41, 300.0),
            (325, 1, true, 325, 0.0),
            (330, 1, false, 5, 325.0),
            (400, 2, true, 400, 0.0),
            (400, 2, false, 0, 0.0),
        ] {
            let b = bar(n, drawn);
            let (whole, new) = sent.more(&b);
            assert_eq!((whole, new.len()), (again, count), "{n} {drawn}");
            assert!(new.first().is_none_or(|g| g.start == first), "{n} {drawn}");
        }
    }
}

#[cfg(test)]
mod files {
    /// `PKAPP_MODEL=parakeet-tdt-0.6b-v2.pkf PKAPP_SPEECH=conv2.wav
    /// PKAPP_JSON=conv2.json [PKAPP_DIARIZER=nemotron-3-diarization.pkf]
    /// [PKAPP_LANGUAGE=de] [PKAPP_CLEAN=1] cargo test the_apps_json -- --ignored`,
    /// PKAPP_JSON piquito-c's `--cpu --json` of the recording (with
    /// --diarizer, --language and --clean where PKAPP_DIARIZER,
    /// PKAPP_LANGUAGE and PKAPP_CLEAN are): the apps' JSON, made as the
    /// window makes it (a growing recording's run, the language and style a
    /// person chose, what made it, its
    /// marks, the speakers' default names), is piquito-c's document but for
    /// its "chunks", which the apps keep none of. Not a lone voice's recording with speakers:
    /// the apps leave its name out of the captions' lines (format.rs,
    /// Transcript).
    #[test]
    #[ignore]
    fn the_apps_json_is_piquito_cs() {
        use crate::engine::{Diar, GpuMode, Growing, Model};
        let var = |k| std::path::PathBuf::from(std::env::var(k).expect(k));
        let model = Model::load(&var("PKAPP_MODEL")).unwrap();
        let mut asr = crate::engine::Asr::new(&model, super::threads_wanted()).unwrap();
        asr.set_gpu(GpuMode::Cpu);
        let language = std::env::var("PKAPP_LANGUAGE").ok();
        asr.set_ask(
            &model,
            language.as_deref(),
            std::env::var_os("PKAPP_CLEAN").is_some(),
        );
        let heard = std::env::var_os("PKAPP_DIARIZER")
            .map(|p| Model::load(std::path::Path::new(&p)).unwrap());
        let mut diar = heard.as_ref().map(|h| {
            let mut d = Diar::new(h, 0).unwrap();
            d.set_gpu(GpuMode::Cpu);
            d
        });
        let speech = var("PKAPP_SPEECH");
        let x = crate::decode::decode(&speech).unwrap();
        let g = Growing::new();
        g.set_estimate(x.len());
        g.push(&x);
        g.end();
        let made = crate::format::Made::of(&model, &asr).heard_by(heard.as_ref());
        let mut speakers = heard
            .as_ref()
            .zip(diar.as_mut())
            .map(|(h, d)| super::Speakers::new(h, d));
        let (segs, marks, whole) = super::run_growing(
            &model,
            &mut asr,
            &g,
            None,
            speakers.as_mut(),
            |_, _| {},
            || false,
        )
        .unwrap();
        assert!(whole && speakers.as_ref().is_none_or(|s| s.heard));
        let (name, by) = (model.name(), heard.as_ref().map(|h| h.name()));
        let file = speech.file_name().unwrap().to_string_lossy();
        let t = crate::format::Transcript {
            name: &file,
            duration: x.len() as f64 / crate::decode::RATE as f64,
            model: Some(&name),
            segments: &segs,
            names: heard.as_ref().map(|_| &[][..]),
            called: &[],
            diarizer: by.as_deref(),
            name_lone: false,
            made: Some(&made),
            marks: &marks,
        };
        let ours = crate::format::text(&t, "json", false).unwrap();
        let theirs = std::fs::read_to_string(var("PKAPP_JSON")).unwrap();
        let theirs = match theirs.find(",\n  \"chunks\": [") {
            Some(i) => format!("{}\n}}\n", &theirs[..i]),
            None => theirs,
        };
        assert!(ours == theirs, "the apps':\n{ours}");
    }

    /// `PKAPP_MODEL=cohere-transcribe-2.0-nano.pkf
    /// PKAPP_OTHER=parakeet-tdt-0.6b-v2.pkf PKAPP_SPEECH=conv2.wav cargo
    /// test passage_heard_again -- --ignored --nocapture`: a transcript's
    /// passage (conv2's 24.5 to 35.6 s, where v2 writes nothing) heard
    /// again by another model, with PASSAGE_CONTEXT about it, and spliced
    /// in: words in it, and the words on either side of it each once
    #[test]
    #[ignore]
    fn passage_heard_again() {
        let var = |k| std::path::PathBuf::from(std::env::var(k).expect(k));
        let run = |m: &'static str, x: &[f32]| {
            let model = crate::engine::Model::load(&var(m)).unwrap();
            let mut asr = crate::engine::Asr::new(&model, super::threads_wanted()).unwrap();
            super::run_windows(&model, &mut asr, x, None, None, |_, _| {}, || false).unwrap()
        };
        let x = crate::decode::decode(&var("PKAPP_SPEECH")).unwrap();
        let rate = crate::decode::RATE as f64;
        let (old, ..) = run("PKAPP_MODEL", &x);
        let (a, b) = super::passage_cut(&old, 24.513, 35.552, x.len() as f64 / rate);
        let (pa, pb) = (a - super::PASSAGE_CONTEXT, b + super::PASSAGE_CONTEXT);
        let (mut new, _, mut marks, _) = run(
            "PKAPP_OTHER",
            &x[(pa * rate) as usize..(pb * rate) as usize],
        );
        super::shifted(&mut new, &mut marks, pa);
        let new = super::inside(new, a, b, &old);
        let text = |s: &[super::Segment]| {
            s.iter()
                .map(|s| s.text.clone())
                .collect::<Vec<_>>()
                .join(" | ")
        };
        println!(
            "cut {a:.2}-{b:.2}\nold: {}\nnew: {}",
            text(&old),
            text(&new)
        );
        let out = super::splice(old.clone(), a, b, new.clone(), &[]);
        println!("out: {}", text(&out));
        let words = |s: &[super::Segment]| s.iter().map(|s| s.words.len()).sum::<usize>();
        let kept = |s: &[super::Segment]| {
            s.iter()
                .flat_map(|s| &s.words)
                .filter(|w| (w.start + w.end) / 2.0 < a || (w.start + w.end) / 2.0 > b)
                .count()
        };
        assert!(words(&new) > 0);
        assert_eq!(words(&out), kept(&old) + words(&new));
        assert!(out.windows(2).all(|p| p[0].end <= p[1].start + 0.01));
    }

    /// `PKAPP_MODEL=parakeet-tdt-0.6b-v2.pkf
    /// PKAPP_DIARIZER=nemotron-3-diarization.pkf PKAPP_SPEECH=conv2.wav
    /// cargo test speakers_turned_off_partway -- --ignored`: speakers the
    /// switch turns off once the first chunk is in leave a transcript with
    /// none and no bar, its words those of a run without speakers
    #[test]
    #[ignore]
    fn speakers_turned_off_partway() {
        use std::cell::Cell;
        let var = |k| std::path::PathBuf::from(std::env::var(k).expect(k));
        let model = crate::engine::Model::load(&var("PKAPP_MODEL")).unwrap();
        let mut asr = crate::engine::Asr::new(&model, super::threads_wanted()).unwrap();
        let heard = crate::engine::Model::load(&var("PKAPP_DIARIZER")).unwrap();
        let mut diar = crate::engine::Diar::new(&heard, 0).unwrap();
        let x = crate::decode::decode(&var("PKAPP_SPEECH")).unwrap();
        let words = |segs: &[super::Segment]| {
            segs.iter()
                .flat_map(|s| s.words.iter().map(|w| w.text.clone()))
                .collect::<Vec<_>>()
        };
        {
            let mut on = super::Speakers::new(&heard, &mut diar);
            let (with, _) =
                super::run(&model, &mut asr, &x, Some(&mut on), |_, _| {}, || false).unwrap();
            assert!(with.iter().any(|s| s.speaker.is_some()), "speakers when on");
            assert!(on.heard, "heard to its end");
        }
        let chunks = Cell::new(0);
        let mut off = super::Speakers::new(&heard, &mut diar).off_when(|| chunks.get() > 0);
        let (without, whole) = super::run(
            &model,
            &mut asr,
            &x,
            Some(&mut off),
            |_, _| chunks.set(chunks.get() + 1),
            || false,
        )
        .unwrap();
        assert!(whole && chunks.get() > 1, "{} chunks", chunks.get());
        assert!(without.iter().all(|s| s.speaker.is_none()));
        assert!(off.stretches.is_empty() && !off.heard);
        let (plain, _) = super::run(&model, &mut asr, &x, None, |_, _| {}, || false).unwrap();
        assert_eq!(words(&without), words(&plain));
    }

    /// `PKAPP_MODEL=parakeet-tdt-0.6b-v2.pkf
    /// PKAPP_DIARIZER=nemotron-3-diarization.pkf PKAPP_SPEECH=four.m4a
    /// cargo test growing_is_whole -- --ignored`: a recording transcribed as
    /// a decoder fills it (LIB-8), in pieces of uneven sizes at an uneven
    /// pace, ends with the transcript of the decoded array, sentences,
    /// words, times and speakers, and the same speakers' bar
    /// A language a person chose, told to a model that takes one
    /// (Asr::set_ask): the same words as unasked where it is the
    /// recording's, other words where it is not, and a code the model has
    /// not, or None again, the model left to hear it. PKAPP_MODEL a Cohere
    /// .pkf, PKAPP_SPEECH an English recording.
    #[test]
    #[ignore]
    fn language_asked() {
        let var = |k| std::path::PathBuf::from(std::env::var(k).expect(k));
        let model = crate::engine::Model::load(&var("PKAPP_MODEL")).unwrap();
        assert!(model.caps().takes_language);
        let mut asr = crate::engine::Asr::new(&model, super::threads_wanted()).unwrap();
        let x = crate::decode::decode(&var("PKAPP_SPEECH")).unwrap();
        let mut text = |lang: Option<&str>| {
            asr.set_ask(&model, lang, false);
            let (segs, all) = super::run(&model, &mut asr, &x, None, |_, _| {}, || false).unwrap();
            assert!(all);
            segs.iter()
                .map(|s| s.text.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        };
        let own = text(None);
        let en = text(Some("en"));
        let de = text(Some("de"));
        let xx = text(Some("xx"));
        let again = text(None);
        eprintln!("own: {own}\nen:  {en}\nde:  {de}");
        assert_eq!(xx, own);
        assert_eq!(again, own);
        assert_ne!(de, own);
        let same = |a: &str, b: &str| {
            let (a, b): (Vec<_>, Vec<_>) = (a.split(' ').collect(), b.split(' ').collect());
            a.iter().zip(&b).filter(|(x, y)| x == y).count() as f64 / a.len().max(b.len()) as f64
        };
        assert!(same(&en, &own) > 0.9, "en {:.2}", same(&en, &own));
    }

    #[test]
    #[ignore]
    fn growing_is_whole() {
        let var = |k| std::path::PathBuf::from(std::env::var(k).expect(k));
        let model = crate::engine::Model::load(&var("PKAPP_MODEL")).unwrap();
        let mut asr = crate::engine::Asr::new(&model, super::threads_wanted()).unwrap();
        let heard = crate::engine::Model::load(&var("PKAPP_DIARIZER")).unwrap();
        let mut diar = crate::engine::Diar::new(&heard, 0).unwrap();
        let x = crate::decode::decode(&var("PKAPP_SPEECH")).unwrap();
        let json = |segs: &[super::Segment]| serde_json::to_string(segs).unwrap();
        for speakers in [false, true] {
            let (whole, bar) = {
                let mut s = super::Speakers::new(&heard, &mut diar);
                let (segs, all) = super::run(
                    &model,
                    &mut asr,
                    &x,
                    speakers.then_some(&mut s),
                    |_, _| {},
                    || false,
                )
                .unwrap();
                assert!(all);
                (segs, s.stretches)
            };
            let g = crate::engine::Growing::new();
            g.set_estimate(x.len());
            let mut s = super::Speakers::new(&heard, &mut diar);
            let (segs, _, all) = std::thread::scope(|sc| {
                sc.spawn(|| {
                    // pieces of 0.1 to 9.7 s, a pause now and then
                    let (mut at, mut k) = (0usize, 7u64);
                    while at < x.len() {
                        k = k
                            .wrapping_mul(6364136223846793005)
                            .wrapping_add(1442695040888963407);
                        let n = 1_600 + (k >> 33) as usize % 155_000;
                        let to = (at + n).min(x.len());
                        g.push(&x[at..to]);
                        at = to;
                        if k >> 60 == 0 {
                            std::thread::sleep(std::time::Duration::from_millis(30));
                        }
                    }
                    g.end();
                });
                super::run_growing(
                    &model,
                    &mut asr,
                    &g,
                    None,
                    speakers.then_some(&mut s),
                    |_, _| {},
                    || false,
                )
                .unwrap()
            });
            assert!(all);
            assert_eq!(json(&segs), json(&whole), "speakers {speakers}");
            if speakers {
                assert_eq!(
                    serde_json::to_string(&s.stretches).unwrap(),
                    serde_json::to_string(&bar).unwrap()
                );
            }
        }
    }

    /// `PKAPP_DIARIZER=nemotron-3-diarization.pkf PKAPP_SPEECH=conv2.wav
    /// cargo test find_in_pieces_is_whole -- --ignored`: the diarizer's rows
    /// for a recording fed in find's pieces are those for it fed whole, to
    /// the bit, so find's meter changes no speaker
    #[test]
    #[ignore]
    fn find_in_pieces_is_whole() {
        let var = |k| std::path::PathBuf::from(std::env::var(k).expect(k));
        let model = crate::engine::Model::load(&var("PKAPP_DIARIZER")).unwrap();
        let mut diar = crate::engine::Diar::new(&model, 0).unwrap();
        let x = crate::decode::decode(&var("PKAPP_SPEECH")).unwrap();
        let rows = |pieces: usize, diar: &mut crate::engine::Diar| {
            diar.reset();
            let mut r = Vec::new();
            for p in x.chunks(pieces) {
                diar.feed(p, &mut r).unwrap();
            }
            diar.finish(&mut r).unwrap();
            r.iter().map(|v| v.to_bits()).collect::<Vec<u32>>()
        };
        let whole = rows(x.len(), &mut diar);
        assert!(!whole.is_empty());
        // find's own, then a tenth of a chunk, an odd size, and a sample
        // over one of the diarizer's 27.2 s chunks
        for pieces in [(x.len() / 100).max(model.rate()), 43_520, 4321, 435_201] {
            assert_eq!(rows(pieces, &mut diar), whole, "pieces of {pieces}");
        }
    }

    /// `PKAPP_DIARIZER=nemotron-3-diarization.pkf PKAPP_SPEECH=talk.mp3
    /// cargo test find_growing_is_find -- --ignored`: the speakers found
    /// while another thread pushes the recording, 400 samples at a time as
    /// Android's decoder does and slower than the diarizer hears it, so that
    /// find waits, are those found in the decoded array, to the bit. A word
    /// every 0.4 s stands in for a transcript's.
    #[test]
    #[ignore]
    fn find_growing_is_find() {
        use super::{Segment, Word};
        let var = |k| std::path::PathBuf::from(std::env::var(k).expect(k));
        let model = crate::engine::Model::load(&var("PKAPP_DIARIZER")).unwrap();
        let mut diar = crate::engine::Diar::new(&model, 0).unwrap();
        let x = crate::decode::decode(&var("PKAPP_SPEECH")).unwrap();
        let secs = x.len() as f64 / model.rate() as f64;
        let words = (0..(secs / 0.4) as usize)
            .map(|i| Word {
                start: i as f64 * 0.4,
                end: i as f64 * 0.4 + 0.3,
                text: "w".into(),
                glued: false,
            })
            .collect();
        let segments = vec![Segment {
            start: 0.0,
            end: secs,
            text: String::new(),
            words,
            speaker: None,
        }];
        let json = |r: (Vec<Segment>, Vec<super::Stretch>)| serde_json::to_string(&r).unwrap();
        let whole = json(super::find(&model, &mut diar, &x, segments.clone(), |_, _| {}).unwrap());
        let g = crate::engine::Growing::new();
        let (mut calls, mut last) = (0, 0.0);
        let streamed = std::thread::scope(|sc| {
            sc.spawn(|| {
                g.set_estimate(x.len());
                for (i, p) in x.chunks(400).enumerate() {
                    g.push(p);
                    // 4 s of it every 20 ms: 200 times real time
                    if i % 160 == 159 {
                        std::thread::sleep(std::time::Duration::from_millis(20));
                    }
                }
                g.end();
            });
            super::find_growing(&model, &mut diar, &g, segments, |done, _| {
                calls += 1;
                last = done;
            })
            .unwrap()
        });
        assert_eq!(json(streamed), whole);
        // the held run gives its rows a 27.2 s step at a time
        let steps = (secs / 27.2) as usize;
        assert!(
            calls >= (steps / 2).min(50) && last == 1.0,
            "{calls} calls, last {last}"
        );
    }

    /// `PKAPP_DIARIZER=nemotron-3-diarization.pkf PKAPP_SPEECH=talk.mp3
    /// cargo test find_as_it_goes_is_found -- --ignored`: the bar find shows
    /// as it goes is the end's: each stretch it gave as ended is one of the
    /// end's, its speaker numbered the same, and each going is the start of
    /// one. A word every 0.4 s stands in for a transcript's. Of a recording
    /// where no one is held or joined (talk.mp3): where the held run takes a
    /// voice out later, the rows from before its first word are heard again
    /// and the bar drawn again from them, and a join at the end renumbers.
    #[test]
    #[ignore]
    fn find_as_it_goes_is_found() {
        use super::{Segment, Stretch, Word};
        let var = |k| std::path::PathBuf::from(std::env::var(k).expect(k));
        let model = crate::engine::Model::load(&var("PKAPP_DIARIZER")).unwrap();
        let mut diar = crate::engine::Diar::new(&model, 0).unwrap();
        let x = crate::decode::decode(&var("PKAPP_SPEECH")).unwrap();
        let secs = x.len() as f64 / model.rate() as f64;
        let words = (0..(secs / 0.4) as usize)
            .map(|i| Word {
                start: i as f64 * 0.4,
                end: i as f64 * 0.4 + 0.3,
                text: "w".into(),
                glued: false,
            })
            .collect();
        let segments = vec![Segment {
            start: 0.0,
            end: secs,
            text: String::new(),
            words,
            speaker: None,
        }];
        let mut seen: Vec<(Vec<Stretch>, Vec<Stretch>)> = Vec::new();
        let (_, end) = super::find(&model, &mut diar, &x, segments, |_, bar| {
            seen.push((bar.closed.clone(), bar.open.clone()))
        })
        .unwrap();
        let key = |g: &Stretch| (g.start.to_bits(), g.end.to_bits(), g.speaker);
        let all: std::collections::HashSet<_> = end.iter().map(key).collect();
        let closed = &seen.last().unwrap().0;
        assert!(closed.len() > 10, "{} ended", closed.len());
        for g in closed {
            assert!(
                all.contains(&key(g)),
                "{} to {}, {}",
                g.start,
                g.end,
                g.speaker
            );
        }
        for g in seen.iter().flat_map(|(_, open)| open) {
            assert!(
                end.iter()
                    .any(|e| e.start == g.start && e.speaker == g.speaker && e.end >= g.end),
                "going {} to {}, {}",
                g.start,
                g.end,
                g.speaker
            );
        }
        let speakers = |v: &[Stretch]| {
            let mut s: Vec<u32> = v.iter().map(|g| g.speaker).collect();
            s.sort();
            s.dedup();
            s
        };
        println!(
            "{} calls; {} ended by the last, of {}; speakers {:?} of {:?}",
            seen.len(),
            closed.len(),
            end.len(),
            speakers(closed),
            speakers(&end)
        );
    }
}

#[cfg(test)]
mod ane_pace_tests {
    use super::Paced;

    #[test]
    fn a_run_over_twice_the_least_is_slow_and_kept_out_of_it() {
        let mut k = Paced::default();
        // the M4 Pro's 2B: the Neural Engine's first runs, then Core ML's CPU
        assert!(!k.took("a", "2b.mlmodelc", 0.189));
        assert!(!k.took("a", "2b.mlmodelc", 0.166));
        assert!(k.took("a", "2b.mlmodelc", 0.514));
        assert_eq!(k.least["2b.mlmodelc"], 0.166);
        // a slow first run is the least until a faster one comes
        assert!(!k.took("a", "nano.mlmodelc", 0.148));
        assert!(!k.took("a", "nano.mlmodelc", 0.045));
        assert!(k.took("a", "nano.mlmodelc", 0.136));
        // within the Neural Engine's own spread
        assert!(!k.took("a", "2b.mlmodelc", 0.2));
        // nothing timed says nothing
        assert!(!k.took("a", "2b.mlmodelc", 0.0));
    }

    #[test]
    fn a_new_system_or_build_starts_again() {
        let mut k = Paced::default();
        k.took("a", "2b.mlmodelc", 0.166);
        assert!(!k.took("b", "2b.mlmodelc", 0.514));
        assert_eq!(k.here, "b");
        assert_eq!(k.least.len(), 1);
    }
}
