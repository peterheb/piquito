//! The recent list: each finished transcript, kept in the app's data folder
//! so that the window can open it again, newest first. One file a
//! transcript under recent/, and recent/index.json listing them.

use crate::format::Made;
use crate::strings::Problem;
use crate::transcribe::{Mark, Segment, Stretch};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// The most the list keeps; the oldest goes first.
const KEEP: usize = 50;

#[derive(Clone, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    /// The file transcribed.
    pub path: PathBuf,
    pub name: String,
    pub duration: f64,
    /// When it finished, in seconds since 1970.
    pub finished: u64,
    /// Seconds it took, reading the audio included.
    pub took: f64,
    /// Of that, transcribing it (0 for transcripts from before it was kept).
    #[serde(default)]
    pub transcribed: f64,
    pub model: String,
    /// A video's frame rate, 0 for audio (and for transcripts from before).
    #[serde(default)]
    pub fps: f64,
    /// The file as it was transcribed: its size in bytes and when it was
    /// last modified, in seconds since 1970, so that a file changed since
    /// is not played against this transcript's times (changed). 0 where it
    /// is not known: a transcript from before these were kept, or a file
    /// whose place does not say.
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub modified: u64,
}

impl Item {
    /// Whether the file now size bytes long, modified when it says, is not
    /// the one transcribed: its size is another, or its time is, where
    /// both sides know them.
    pub fn changed(&self, size: u64, modified: u64) -> bool {
        let differ = |a: u64, b: u64| a != 0 && b != 0 && a != b;
        differ(self.size, size) || differ(self.modified, modified)
    }
}

/// A file's size and its last change, in seconds since 1970, as Item keeps
/// them; 0 for either its file system does not give.
pub fn stamp(path: &Path) -> (u64, u64) {
    let Ok(m) = fs::metadata(path) else {
        return (0, 0);
    };
    let modified = m
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs());
    (m.len(), modified)
}

#[derive(Serialize, Deserialize)]
pub struct Transcript {
    #[serde(flatten)]
    pub item: Item,
    pub peaks: Vec<u8>,
    pub segments: Vec<Segment>,
    /// With speakers: the names given, speaker n's at n - 1, "" for one
    /// still "Speaker n" (format::Transcript's names); and each speaker's
    /// stretches of speech, the window's speaker bar. Left out without
    /// speakers, so a transcript without them is the bytes it was.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub names: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stretches: Vec<Stretch>,
    /// The diarizer that found the speakers, its model's name, which the
    /// JSON names; left out without speakers.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub diarizer: String,
    /// Its speakers hidden by the window's switch: found and kept, and not
    /// shown or saved until it shows them again. This transcript's alone.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    /// The passages where the model likely failed (transcribe::Mark): the
    /// window's "No words for 1:12 of speech". Left out where there are
    /// none, and in a transcript of before they came.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<Mark>,
    /// The language of its words, as pk_language_guess names it ("en"),
    /// which Transcribe again starts on; "" where it could not tell, and in
    /// a transcript of before it was kept.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub language: String,
    /// What made it, for its JSON (format::Made): the engine, the models
    /// with their files' digests, what the model was asked. Left out of a
    /// transcript kept before it was kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub made: Option<Made>,
    /// The file's transcripts before this one that Transcribe again kept,
    /// the newest first, to switch back to (use_version); left out where
    /// there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub versions: Vec<Version>,
    /// The passages Transcribe again heard again with another model, in
    /// the order it did (transcribe_passage): the rest is item.model's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub passages: Vec<Passage>,
}

/// A passage of a transcript heard again by another model: its stretch of
/// the recording, in seconds, and the model.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Passage {
    pub start: f64,
    pub end: f64,
    pub model: String,
}

/// The most earlier versions a transcript keeps: the oldest goes first.
pub const VERSIONS: usize = 4;

/// A transcript of the same recording kept beside the one shown: what
/// differs between them, its model, when, and what it heard. The file, its
/// audio and its waveform are the transcript's.
#[derive(Clone, Serialize, Deserialize)]
pub struct Version {
    pub model: String,
    pub finished: u64,
    pub took: f64,
    #[serde(default)]
    pub transcribed: f64,
    pub segments: Vec<Segment>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub names: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stretches: Vec<Stretch>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub diarizer: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<Mark>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub language: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub made: Option<Made>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub passages: Vec<Passage>,
}

/// An earlier version as the window lists it, to switch to: its place in
/// Transcript::versions is its place in the list.
#[derive(Clone, Serialize)]
pub struct Shown {
    pub model: String,
    /// "clean" or "verbatim" where its model was asked (format::Asked's
    /// style), None for a model's own
    pub style: Option<String>,
    pub finished: u64,
    pub passages: Vec<Passage>,
}

impl Transcript {
    /// Whether it was written clean (format::Asked's style): a passage heard
    /// again is, so that one transcript is one style.
    pub fn clean(&self) -> bool {
        self.made.as_ref().and_then(|m| m.asked.style.as_deref()) == Some("clean")
    }

    /// Its earlier versions, as the window lists them.
    pub fn shown(&self) -> Vec<Shown> {
        self.versions
            .iter()
            .map(|v| Shown {
                model: v.model.clone(),
                style: v.made.as_ref().and_then(|m| m.asked.style.clone()),
                finished: v.finished,
                passages: v.passages.clone(),
            })
            .collect()
    }

    /// What it shows now, as a version to keep.
    pub fn version(&self) -> Version {
        Version {
            model: self.item.model.clone(),
            finished: self.item.finished,
            took: self.item.took,
            transcribed: self.item.transcribed,
            segments: self.segments.clone(),
            names: self.names.clone(),
            stretches: self.stretches.clone(),
            diarizer: self.diarizer.clone(),
            hidden: self.hidden,
            marks: self.marks.clone(),
            language: self.language.clone(),
            made: self.made.clone(),
            passages: self.passages.clone(),
        }
    }

    /// v shown in place of what it shows now.
    fn show(&mut self, v: Version) {
        self.item.model = v.model;
        self.item.finished = v.finished;
        self.item.took = v.took;
        self.item.transcribed = v.transcribed;
        self.segments = v.segments;
        self.names = v.names;
        self.stretches = v.stretches;
        self.diarizer = v.diarizer;
        self.hidden = v.hidden;
        self.marks = v.marks;
        self.language = v.language;
        self.made = v.made;
        self.passages = v.passages;
    }

    /// old, the transcript of the same file this one takes the place of,
    /// kept as its newest earlier version, with old's own; the oldest let go
    /// past VERSIONS.
    pub fn keep(&mut self, old: &Transcript) {
        let mut v = vec![old.version()];
        v.extend(old.versions.iter().cloned());
        v.truncate(VERSIONS);
        self.versions = v;
    }
}

/// t as the phones' screens open it: its earlier versions not in it, only
/// their models and times, as "earlier" (shown), as the window's Opened.
pub fn opened(mut t: Transcript) -> serde_json::Value {
    let earlier = t.shown();
    t.versions = Vec::new();
    let mut v = serde_json::to_value(&t).unwrap_or_default();
    v["earlier"] = serde_json::to_value(earlier).unwrap_or_default();
    v
}

/// Transcribe again for a passage, the window's and the phones' alike: t's
/// words from start to end (a mark's) heard again by model, its language as
/// asr was told, in x, the whole recording; the rest of t as it was, and
/// what it was kept as its newest earlier version. Heard from the end of the
/// word before to the start of the word after (transcribe::passage_cut),
/// with PASSAGE_CONTEXT of the recording about it and only its own words
/// kept (transcribe::inside); the marks outside it as they were, and what
/// the model missed in it.
pub fn hear_again(
    model: &crate::engine::Model,
    asr: &mut crate::engine::Asr,
    x: &[f32],
    t: &mut Transcript,
    start: f64,
    end: f64,
) -> Result<(), String> {
    use crate::transcribe;
    let rate = crate::decode::RATE as f64;
    let duration = x.len() as f64 / rate;
    let (a, b) = transcribe::passage_cut(&t.segments, start, end, duration);
    let pa = (a - transcribe::PASSAGE_CONTEXT).max(0.0);
    let pb = (b + transcribe::PASSAGE_CONTEXT).min(duration);
    let (i, j) = ((pa * rate) as usize, ((pb * rate) as usize).min(x.len()));
    let t1 = std::time::Instant::now();
    let (mut segs, _, mut marks, _) =
        transcribe::run_windows(model, asr, &x[i.min(j)..j], None, None, |_, _| {}, || false)?;
    transcribe::shifted(&mut segs, &mut marks, pa);
    let segs = transcribe::inside(segs, a, b, &t.segments);
    marks.retain(|m| m.end > a && m.start < b);
    for m in &mut marks {
        m.start = m.start.max(a);
        m.end = m.end.min(b);
    }
    let mut kept = vec![t.version()];
    kept.append(&mut t.versions);
    kept.truncate(VERSIONS);
    t.versions = kept;
    let segments = std::mem::take(&mut t.segments);
    t.segments = transcribe::splice(segments, a, b, segs, &t.stretches);
    t.marks.retain(|m| m.end <= a || m.start >= b);
    t.marks.extend(marks);
    t.marks.sort_by(|m, n| m.start.total_cmp(&n.start));
    t.passages.push(Passage {
        start: a,
        end: b,
        model: model.name(),
    });
    t.item.finished = now();
    t.item.transcribed = t1.elapsed().as_secs_f64();
    Ok(())
}

fn dir(data: &Path) -> PathBuf {
    data.join("recent")
}

/// A name for a new transcript and its audio: the time it started, in
/// milliseconds, so the names sort as the work was done.
pub fn new_id() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
        .to_string()
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// An id as new_id makes them, and nothing that could name another file.
fn valid(id: &str) -> bool {
    !id.is_empty() && id.len() <= 24 && id.bytes().all(|b| b.is_ascii_digit())
}

/// The list, newest first, as recent/index.json has it. Where that file is
/// missing, or can't be read or parsed, and transcripts are on disk (a
/// crash while it was written, a data folder copied back without it), the
/// list is made again from them (rebuilt) and written back, so that Recent
/// shows them again. Err only where neither can be read.
pub fn read(data: &Path) -> Result<Vec<Item>, String> {
    let why = match fs::read(dir(data).join("index.json")) {
        Ok(b) => match serde_json::from_slice(&b) {
            Ok(items) => return Ok(items),
            Err(e) => e.to_string(),
        },
        Err(e) if e.kind() == ErrorKind::NotFound => "missing".to_string(),
        Err(e) => e.to_string(),
    };
    let items = rebuilt(data)?;
    if !items.is_empty() {
        eprintln!(
            "recent: index.json {why}: the list made again from {} transcripts",
            items.len()
        );
        if let Err(e) = write_list(data, &items) {
            eprintln!("recent: the list made again not written: {e}");
        }
    }
    Ok(items)
}

/// The list to show: read's, and none where it can't be read.
pub fn list(data: &Path) -> Vec<Item> {
    read(data).unwrap_or_default()
}

/// The ids on the list, for a sweep that lets go of what no transcript on
/// it needs (cached audio, speakers heard, the phones' copies): None where
/// the list can't be read, so that the sweep lets go of nothing rather than
/// of everything.
pub fn ids(data: &Path) -> Option<Vec<String>> {
    match read(data) {
        Ok(items) => Some(items.into_iter().map(|i| i.id).collect()),
        Err(why) => {
            eprintln!("recent: {why}: nothing let go for not being on it");
            None
        }
    }
}

/// The list made again from the transcripts in recent/, which each carry
/// their line of it (Transcript::item): newest first by id (new_id, when
/// the work started), KEEP at most. One that can't be read is left out and
/// left alone. Empty where there is no recent/ yet; Err where it can't be
/// listed.
fn rebuilt(data: &Path) -> Result<Vec<Item>, String> {
    let rd = match fs::read_dir(dir(data)) {
        Ok(rd) => rd,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("the recent list can't be read: {e}")),
    };
    let mut items: Vec<Item> = rd
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let id = name.strip_suffix(".json").filter(|id| valid(id))?;
            let item: Item = serde_json::from_slice(&fs::read(e.path()).ok()?).ok()?;
            (item.id == id).then_some(item)
        })
        .collect();
    // ids are digits: the longer the later, then as text
    items.sort_by(|a, b| (b.id.len(), &b.id).cmp(&(a.id.len(), &a.id)));
    items.truncate(KEEP);
    Ok(items)
}

fn write_list(data: &Path, items: &[Item]) -> Result<(), String> {
    write_whole(
        &dir(data).join("index.json"),
        &serde_json::to_vec(items).unwrap(),
    )
    .map_err(|e| e.to_string())
}

/// bytes written to path whole or not at all: to a file of its own beside
/// it, flushed to the disk, then renamed over it, so that a crash or a full
/// disk part way leaves the file it was, as voices.rs and audiocache.rs
/// write theirs. The name is this write's alone (the process and a count),
/// so two threads' writes never share one, and no transcript's name
/// (rebuilt reads only <id>.json).
fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    static N: AtomicU64 = AtomicU64::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_extension(format!("{}-{n}.part", std::process::id()));
    let done = (|| {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path)
    })();
    if done.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    done
}

/// Keep t at the top of the list, in place of any earlier transcript of the
/// same file; the ids of the transcripts let go.
pub fn add(data: &Path, t: &Transcript) -> Result<Vec<String>, String> {
    let d = dir(data);
    fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    // the list as it was, read before t is on disk: a first transcript would
    // else be a list to make again (read), and its log say one was missing.
    // t is written whatever that gives
    let was = read(data);
    write_whole(
        &d.join(format!("{}.json", t.item.id)),
        &serde_json::to_vec(t).unwrap(),
    )
    .map_err(|e| e.to_string())?;
    let mut items = was?;
    let mut gone: Vec<String> = Vec::new();
    items.retain(|i| {
        let keep = i.path != t.item.path && i.id != t.item.id;
        if !keep && i.id != t.item.id {
            gone.push(i.id.clone());
        }
        keep
    });
    items.insert(0, t.item.clone());
    gone.extend(items.drain(KEEP.min(items.len())..).map(|i| i.id));
    for id in &gone {
        let _ = fs::remove_file(d.join(format!("{id}.json")));
        // what a sandboxed Mac keeps beside it (scoped.rs)
        let _ = fs::remove_file(d.join(format!("{id}.bookmark")));
    }
    write_list(data, &items)?;
    Ok(gone)
}

pub fn load(data: &Path, id: &str) -> Result<Transcript, Problem> {
    if !valid(id) {
        return Err("no such transcript".into());
    }
    let b =
        fs::read(dir(data).join(format!("{id}.json"))).map_err(|_| Problem::new("recent.gone"))?;
    let mut t: Transcript =
        serde_json::from_slice(&b).map_err(|e| Problem::new("recent.unreadable").detail(e))?;
    reglue(&mut t.segments);
    for v in &mut t.versions {
        reglue(&mut v.segments);
    }
    Ok(t)
}

/// The words with no space before them marked so again (Word's glued), in a
/// transcript with none marked: the phones' apps up to 1.1 left the marks
/// out of the ones they kept, whose captions then had a space between every
/// two words of Japanese. A sentence's text says where its spaces are; its
/// first word is glued where it starts with a Chinese character or a kana,
/// as pk_twords has a stretch's first.
fn reglue(segments: &mut [Segment]) {
    if segments.iter().any(|s| s.words.iter().any(|w| w.glued)) {
        return;
    }
    for s in segments {
        let mut rest = s.text.trim_start();
        for (k, w) in s.words.iter_mut().enumerate() {
            let after = rest.trim_start();
            // the words don't spell the text: nothing to go by
            let Some(left) = after.strip_prefix(w.text.as_str()) else {
                break;
            };
            w.glued = match k {
                0 => w.text.chars().next().is_some_and(crate::engine::is_cjk),
                _ => after.len() == rest.len() && !w.text.is_empty(),
            };
            rest = left;
        }
    }
}

/// One transcript off the list, and its file.
pub fn remove(data: &Path, id: &str) -> Result<(), String> {
    if !valid(id) {
        return Err("no such transcript".into());
    }
    let mut items = read(data)?;
    items.retain(|i| i.id != id);
    let _ = fs::remove_file(dir(data).join(format!("{id}.json")));
    let _ = fs::remove_file(dir(data).join(format!("{id}.bookmark")));
    write_list(data, &items)
}

/// A transcript's file found again where it is now (the app's Locate):
/// path, its size and its time in place of the ones it had.
pub fn relink(data: &Path, id: &str, path: &Path, size: u64, modified: u64) -> Result<(), String> {
    if !valid(id) {
        return Err("no such transcript".into());
    }
    let file = dir(data).join(format!("{id}.json"));
    let mut t: Transcript = fs::read(&file)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .ok_or("no such transcript")?;
    let mut items = read(data)?;
    let Some(i) = items.iter_mut().find(|i| i.id == id) else {
        return Err("no such transcript".into());
    };
    for item in [i, &mut t.item] {
        item.path = path.to_path_buf();
        item.size = size;
        item.modified = modified;
    }
    write_whole(&file, &serde_json::to_vec(&t).unwrap()).map_err(|e| e.to_string())?;
    write_list(data, &items)
}

/// A transcript's speakers as the window changed them (Who's speaking, a
/// rename): its sentences, each with its speaker, the names and the bar's
/// stretches in place of the ones it had. The sentences may be grouped
/// anew (a sentence a change of speaker cut, joined again, or cut again by
/// Undo), but their words must be the transcript's, every one as it was:
/// anything else is refused, so that the window can change who said what
/// and never what was said.
pub fn set_speakers(
    data: &Path,
    id: &str,
    segments: Vec<Segment>,
    names: Vec<String>,
    stretches: Vec<Stretch>,
    hidden: bool,
) -> Result<(), Problem> {
    let mut t = load(data, id)?;
    // what was said, however it is grouped: every word, and the text (a
    // sentence joined again is its parts' texts with a space between, or
    // none where a word is glued, as Japanese's and Chinese's are: the
    // text's letters, its spaces aside)
    let said = |s: &[Segment]| {
        let words: Vec<_> = s.iter().flat_map(|s| s.words.iter()).cloned().collect();
        let text: String = s
            .iter()
            .flat_map(|s| s.text.chars())
            .filter(|c| !c.is_whitespace())
            .collect();
        (words, text)
    };
    if said(&segments) != said(&t.segments) {
        return Err("the speakers don't match the transcript".into());
    }
    t.segments = segments;
    t.names = names;
    t.stretches = stretches;
    t.hidden = hidden;
    write_whole(
        &dir(data).join(format!("{id}.json")),
        &serde_json::to_vec(&t).unwrap(),
    )
    .map_err(|e| Problem::from(e.to_string()))
}

/// A transcript written again in place, as it is now.
pub fn replace(data: &Path, t: &Transcript) -> Result<(), Problem> {
    if !valid(&t.item.id) {
        return Err("no such transcript".into());
    }
    write_whole(
        &dir(data).join(format!("{}.json", t.item.id)),
        &serde_json::to_vec(t).unwrap(),
    )
    .map_err(|e| Problem::from(e.to_string()))
}

/// A transcript's earlier version n (Transcript::versions) shown in its
/// place, and what it showed kept where n was, so that switching back is
/// the same again: the transcript as it is now.
pub fn use_version(data: &Path, id: &str, n: usize) -> Result<Transcript, Problem> {
    let mut t = load(data, id)?;
    if n >= t.versions.len() {
        return Err("no such version".into());
    }
    let now = t.version();
    let v = std::mem::replace(&mut t.versions[n], now);
    t.show(v);
    put(data, &t)?;
    Ok(t)
}

/// t written in place of the transcript of its id, and its line in the
/// list with it, which says its model and time too.
pub fn put(data: &Path, t: &Transcript) -> Result<(), Problem> {
    replace(data, t)?;
    let mut items = read(data).map_err(Problem::from)?;
    if let Some(i) = items.iter_mut().find(|i| i.id == t.item.id) {
        *i = t.item.clone();
        write_list(data, &items).map_err(Problem::from)?;
    }
    Ok(())
}

pub fn clear(data: &Path) {
    let _ = fs::remove_dir_all(dir(data));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, path: &str) -> Item {
        serde_json::from_value(serde_json::json!({
            "id": id, "path": path, "name": "a.mp3", "duration": 60.0,
            "finished": 1, "took": 2.0, "model": "parakeet-tdt-0.6b-v2",
        }))
        .unwrap()
    }

    fn bare(id: &str) -> Transcript {
        Transcript {
            item: item(id, &format!("/{id}.mp3")),
            peaks: vec![1],
            segments: Vec::new(),
            names: Vec::new(),
            stretches: Vec::new(),
            diarizer: String::new(),
            hidden: false,
            marks: Vec::new(),
            language: String::new(),
            made: None,
            versions: Vec::new(),
            passages: Vec::new(),
        }
    }

    fn ids_of(data: &Path) -> Vec<String> {
        list(data).into_iter().map(|i| i.id).collect()
    }

    /// An index.json cut short by a crash, or missing beside its
    /// transcripts, is made again from them, newest first, and written
    /// back; a transcript that can't be read is left out and left alone,
    /// and a file that isn't a transcript is passed over.
    #[test]
    fn rebuilt_when_unreadable() {
        let data = std::env::temp_dir().join(format!("pkapp-recent-re-{}", std::process::id()));
        let _ = fs::remove_dir_all(&data);
        for id in ["7", "80", "900", "1000"] {
            add(&data, &bare(id)).unwrap();
        }
        assert_eq!(ids_of(&data), ["1000", "900", "80", "7"]);
        let index = dir(&data).join("index.json");
        fs::write(&index, b"[{\"id\":\"10").unwrap();
        fs::write(dir(&data).join("80.json"), b"{\"id\":").unwrap();
        fs::write(dir(&data).join("notes.json"), b"{}").unwrap();
        assert_eq!(ids_of(&data), ["1000", "900", "7"]);
        // written back: the next read is the file's, not made again
        let back: Vec<Item> = serde_json::from_slice(&fs::read(&index).unwrap()).unwrap();
        assert_eq!(back.len(), 3);
        assert!(dir(&data).join("80.json").is_file());
        // missing beside its transcripts: the same
        fs::remove_file(&index).unwrap();
        assert_eq!(ids_of(&data), ["1000", "900", "7"]);
        // a change to the list on a damaged index keeps the rest
        fs::write(&index, b"").unwrap();
        remove(&data, "900").unwrap();
        assert_eq!(ids_of(&data), ["1000", "7"]);
        let _ = fs::remove_dir_all(&data);
    }

    /// A data folder with no list yet has an empty one, and nothing is
    /// written for it.
    #[test]
    fn fresh_list_is_empty() {
        let data = std::env::temp_dir().join(format!("pkapp-recent-new-{}", std::process::id()));
        let _ = fs::remove_dir_all(&data);
        assert!(read(&data).unwrap().is_empty());
        assert_eq!(ids(&data), Some(Vec::new()));
        assert!(!dir(&data).exists());
        fs::create_dir_all(dir(&data)).unwrap();
        assert!(read(&data).unwrap().is_empty());
        assert!(!dir(&data).join("index.json").exists());
        let _ = fs::remove_dir_all(&data);
    }

    /// Where the list can't be read at all (recent/ isn't a folder), a
    /// sweep that lets go of what is not on it lets go of nothing, and a
    /// change to the list writes nothing; once the list reads, empty, the
    /// sweep goes ahead.
    #[test]
    fn unreadable_list_lets_go_of_nothing() {
        let data = std::env::temp_dir().join(format!("pkapp-recent-bad-{}", std::process::id()));
        let _ = fs::remove_dir_all(&data);
        let heard = data.join("voices").join("heard");
        fs::create_dir_all(&heard).unwrap();
        fs::write(heard.join("5.json"), b"{}").unwrap();
        fs::write(dir(&data), b"not a folder").unwrap();
        assert!(read(&data).is_err());
        assert_eq!(ids(&data), None);
        assert!(list(&data).is_empty());
        assert!(remove(&data, "5").is_err());
        crate::voices::prune(&data);
        assert!(heard.join("5.json").is_file());
        fs::remove_file(dir(&data)).unwrap();
        assert_eq!(ids(&data), Some(Vec::new()));
        crate::voices::prune(&data);
        assert!(!heard.join("5.json").exists());
        let _ = fs::remove_dir_all(&data);
    }

    /// A write is whole or not made: it leaves the new bytes and nothing
    /// beside them, and one that fails leaves what was there and no part.
    #[test]
    fn writes_whole() {
        let d = std::env::temp_dir().join(format!("pkapp-recent-whole-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        let p = d.join("index.json");
        write_whole(&p, b"[1]").unwrap();
        write_whole(&p, b"[1,2]").unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"[1,2]");
        let names = |d: &Path| -> Vec<String> {
            let mut v: Vec<String> = fs::read_dir(d)
                .unwrap()
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect();
            v.sort();
            v
        };
        assert_eq!(names(&d), ["index.json"]);
        // a rename that can't be made: over a folder
        let q = d.join("17.json");
        fs::create_dir(&q).unwrap();
        assert!(write_whole(&q, b"{}").is_err());
        assert!(q.is_dir());
        assert_eq!(names(&d), ["17.json", "index.json"]);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn changed_where_both_know() {
        // a transcript from before these were kept knows neither
        let mut i = item("1", "/a.mp3");
        assert_eq!((i.size, i.modified), (0, 0));
        assert!(!i.changed(1000, 1700000000));
        i.size = 1000;
        i.modified = 1700000000;
        assert!(!i.changed(1000, 1700000000));
        assert!(i.changed(1001, 1700000000));
        assert!(i.changed(1000, 1700000001));
        // a place that does not say its time
        assert!(!i.changed(1000, 0));
    }

    #[test]
    fn relinked() {
        let data = std::env::temp_dir().join(format!("pkapp-recent-{}", std::process::id()));
        let _ = fs::remove_dir_all(&data);
        let t = Transcript {
            item: item("17", "content://a/1"),
            peaks: vec![1, 2],
            segments: Vec::new(),
            names: Vec::new(),
            stretches: Vec::new(),
            diarizer: String::new(),
            hidden: false,
            marks: Vec::new(),
            language: String::new(),
            made: None,
            versions: Vec::new(),
            passages: Vec::new(),
        };
        add(&data, &t).unwrap();
        relink(&data, "17", Path::new("content://b/2"), 1234, 99).unwrap();
        let i = &list(&data)[0];
        assert_eq!(
            (i.path.to_str().unwrap(), i.size, i.modified),
            ("content://b/2", 1234, 99)
        );
        let t = load(&data, "17").ok().unwrap();
        assert_eq!(
            (t.item.path.to_str().unwrap(), t.item.size, t.peaks),
            ("content://b/2", 1234, vec![1, 2])
        );
        assert!(relink(&data, "18", Path::new("x"), 0, 0).is_err());
        let _ = fs::remove_dir_all(&data);
    }

    /// A transcript a phone kept without the marks of the words that no
    /// space goes before has them again as its text has them, and its
    /// earlier versions; one of words with spaces has none.
    #[test]
    fn glue_found_again() {
        let seg = |text: &str, words: &[&str]| Segment {
            start: 0.0,
            end: 1.0,
            text: text.into(),
            words: words
                .iter()
                .map(|w| crate::transcribe::Word {
                    start: 0.0,
                    end: 1.0,
                    text: w.to_string(),
                    glued: false,
                })
                .collect(),
            speaker: None,
        };
        let marks = |segments: &[Segment]| -> Vec<Vec<bool>> {
            segments
                .iter()
                .map(|s| s.words.iter().map(|w| w.glued).collect())
                .collect()
        };
        let mut t = vec![
            seg("今日は晴れです。", &["今日", "は", "晴れ", "です。"]),
            seg("iPhone 17 を買う", &["iPhone", "17", "を", "買う"]),
            seg("not its words", &["other", "words"]),
        ];
        reglue(&mut t);
        assert_eq!(
            marks(&t),
            [
                vec![true; 4],
                vec![false, false, false, true],
                vec![false; 2]
            ]
        );
        for s in &t[..2] {
            assert_eq!(crate::transcribe::text_of(&s.words), s.text);
        }
        let mut t = vec![seg("So we went home.", &["So", "we", "went", "home."])];
        reglue(&mut t);
        assert_eq!(marks(&t), [vec![false; 4]]);
    }

    /// A sentence a change of speaker cut, joined again by the window and
    /// cut again by Undo, is kept either way; a change to what was said is
    /// not.
    #[test]
    fn speakers_regrouped() {
        let data = std::env::temp_dir().join(format!("pkapp-recent-spk-{}", std::process::id()));
        let _ = fs::remove_dir_all(&data);
        let w = |a: f64, b: f64, t: &str| crate::transcribe::Word {
            start: a,
            end: b,
            text: t.into(),
            glued: false,
        };
        let seg = |words: Vec<crate::transcribe::Word>, n: u32| Segment {
            start: words[0].start,
            end: words[words.len() - 1].end,
            text: words
                .iter()
                .map(|w| w.text.as_str())
                .collect::<Vec<_>>()
                .join(" "),
            words,
            speaker: Some(n),
        };
        let cut = vec![
            seg(
                vec![w(0.0, 0.4, "When"), w(0.4, 0.9, "it's"), w(0.9, 1.2, "up,")],
                2,
            ),
            seg(vec![w(1.2, 1.4, "you")], 4),
            seg(vec![w(1.4, 1.8, "know,"), w(1.8, 2.3, "okay.")], 2),
        ];
        let t = Transcript {
            item: item("21", "/a.mp3"),
            peaks: vec![],
            segments: cut.clone(),
            names: Vec::new(),
            stretches: Vec::new(),
            diarizer: String::new(),
            hidden: false,
            marks: Vec::new(),
            language: String::new(),
            made: None,
            versions: Vec::new(),
            passages: Vec::new(),
        };
        add(&data, &t).unwrap();
        let mut one = cut[0].clone();
        for s in &cut[1..] {
            one.end = s.end;
            one.text = format!("{} {}", one.text, s.text);
            one.words.extend(s.words.iter().cloned());
        }
        assert_eq!(one.text, "When it's up, you know, okay.");
        set_speakers(&data, "21", vec![one.clone()], vec![], vec![], false)
            .ok()
            .unwrap();
        assert_eq!(load(&data, "21").ok().unwrap().segments.len(), 1);
        // hidden is kept with it, and left out of the file while shown
        assert!(!load(&data, "21").ok().unwrap().hidden);
        set_speakers(&data, "21", vec![one.clone()], vec![], vec![], true)
            .ok()
            .unwrap();
        assert!(load(&data, "21").ok().unwrap().hidden);
        set_speakers(&data, "21", cut.clone(), vec![], vec![], false)
            .ok()
            .unwrap();
        assert_eq!(load(&data, "21").ok().unwrap().segments.len(), 3);
        // a word changed, one lost, the text changed: each refused
        let mut changed = one.clone();
        changed.words[3].text = "yew".into();
        assert!(set_speakers(&data, "21", vec![changed], vec![], vec![], false).is_err());
        let mut lost = cut.clone();
        lost.pop();
        assert!(set_speakers(&data, "21", lost, vec![], vec![], false).is_err());
        let mut retold = one;
        retold.text = "When it's up, you know, fine.".into();
        assert!(set_speakers(&data, "21", vec![retold], vec![], vec![], false).is_err());
        assert_eq!(load(&data, "21").ok().unwrap().segments.len(), 3);
        let _ = fs::remove_dir_all(&data);
    }

    /// Transcribe again's: the transcript before kept as the new one's
    /// earlier version, the oldest let go past VERSIONS, and a switch back
    /// and forth the transcript it was.
    #[test]
    fn versions_kept_and_switched() {
        let data = std::env::temp_dir().join(format!("pkapp-recent-ver-{}", std::process::id()));
        let _ = fs::remove_dir_all(&data);
        let made = |id: &str, model: &str, finished: u64| {
            let mut i = item(id, "/a.mp3");
            i.model = model.into();
            i.finished = finished;
            Transcript {
                item: i,
                peaks: vec![1],
                segments: Vec::new(),
                names: Vec::new(),
                stretches: Vec::new(),
                diarizer: String::new(),
                hidden: false,
                marks: vec![Mark {
                    start: 1.0,
                    end: 9.0,
                    unheard: 8.0,
                    kinds: vec!["gap".into()],
                }],
                language: "en".into(),
                made: None,
                versions: Vec::new(),
                passages: Vec::new(),
            }
        };
        let mut old = made("1", "cohere-transcribe-2.0-nano", 100);
        add(&data, &old).unwrap();
        for (k, id) in ["2", "3", "4", "5", "6"].iter().enumerate() {
            let mut t = made(id, &format!("m{k}"), 200 + k as u64);
            t.marks.clear();
            t.keep(&old);
            add(&data, &t).unwrap();
            old = t;
        }
        // one on the list, its four earlier versions newest first: nano,
        // the first, let go
        assert_eq!(list(&data).len(), 1);
        let t = load(&data, "6").ok().unwrap();
        let models: Vec<_> = t.versions.iter().map(|v| v.model.as_str()).collect();
        assert_eq!(models, ["m3", "m2", "m1", "m0"]);
        // a version of before has no versions of its own, and the bytes of
        // one without versions are as they were
        assert!(!serde_json::to_string(&t.versions[0])
            .unwrap()
            .contains("versions"));
        // switched: m1 shown, the list's line its model and time, m4 where m1 was
        let s = use_version(&data, "6", 2).ok().unwrap();
        assert_eq!((s.item.model.as_str(), s.item.finished), ("m1", 201));
        assert_eq!(list(&data)[0].model, "m1");
        assert_eq!(s.versions[2].model, "m4");
        assert_eq!(s.shown()[2].finished, 204);
        // and back: the transcript it was
        let back = use_version(&data, "6", 2).ok().unwrap();
        assert_eq!(back.item.model, "m4");
        assert_eq!(
            serde_json::to_string(&back).unwrap(),
            serde_json::to_string(&t).unwrap()
        );
        assert!(use_version(&data, "6", 4).is_err());
        let _ = fs::remove_dir_all(&data);
    }
}
