//! Speakers recognized across recordings (PKT-48): a person named in one
//! transcript is given their name in the next where they speak.
//!
//! Once speakers are found, each speaker is heard in a few clean clips
//! (libpiquito's pk_voice_pieces: 4 s of their speech no one else talks
//! over, at most eight; for a speaker with little speech, a soundbite or
//! short answers, windows through what they said and their short pieces
//! end to end), each clip made a speaker embedding (pk_embed_run),
//! and the embeddings kept beside the transcript, with one short clip of
//! the speaker's audio to play: naming needs neither the recording again.
//!
//! It is on unless turned off in Saved speakers, and nothing is asked
//! (of the question it had at the first rename: "the
//! Legal Department wants me to agree to something", in the middle of
//! naming a speaker). A speaker named by hand is saved as a person, by
//! that name, with their voice: the embedding of their first clip, and the
//! clip to play. A new speaker is matched against the people
//! (pk_voice_name, whose rule and cutoff are libpiquito's docs/VOICES.md),
//! and the person found is given as the speaker's name outright, marked as
//! recognized. Renaming a recognized speaker is the correction: they are
//! not proposed as that person again. A speaker no one has named is no one:
//! their clips stay with their transcript, and are matched again whenever
//! the people change (spread).
//!
//! A person has up to MAX_VOICES voices, each a profile of theirs to the
//! rule: the same person over an ad's music, or in another room, is often
//! not heard as the voice saved first.
//! A voice is added only by what the user does, naming a speaker the rule
//! did not recognize with a saved person's name, or giving one person
//! another's name (the two are one), and never by a recognized name: a
//! wrong guess cannot spoil a person.
//!
//! An embedding is its model's: ReDimNet2 B4's cosine with B2's of the same
//! voice says nothing. So each saved voice and each transcript's speaker
//! keeps the name of the model that made its embeddings (pk_model_name),
//! only those of one model are compared (recognize), and the first time a
//! transcript is heard with another model than the store's, every
//! embedding is made again with it from the clip kept to play (renew).
//!
//! All of it is in the app's data folder, which backs up as the
//! transcripts do: voices/index.json (the people and their voices),
//! voices/people/<voice>.wav (each voice's clip), voices/heard/
//! <transcript>.json and voices/heard/<transcript>.<n>.wav (each
//! transcript's speakers).

use crate::engine::{self, Embed, SpkSeg};
use crate::recent;
use crate::transcribe::Stretch;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The clips a speaker is heard in: three name as the eight the rule was
/// measured with did (186 of 187 returning speakers, none wrongly, with B4;
/// libpiquito's docs/VOICES.md, "Three clips a speaker"), and a recording
/// of eight speakers is 24 clips, not 64: 2.6 s on a Galaxy S24, not 6.8.
pub const MAX_CLIPS: usize = 3;
/// The voices a person keeps: what pk_voice_name was measured with
/// (libpiquito's docs/VOICES.md, 2026-12-04). Past it the oldest of those
/// added goes (add_voice).
pub const MAX_VOICES: usize = 5;
/// 16 kHz, the diarizer's and the embedder's rate.
const RATE: usize = 16000;
/// A clip the embedder hears, as pk_voice_pieces picks them.
const CLIP: usize = 4 * RATE;
/// The clip kept to play: up to 6 s of the speaker, from their first clean
/// clip on, within its stretch.
const PLAY: usize = 6 * RATE;

/// Every read-change-write of the voices' files, and of a transcript's
/// names from here, is under this lock.
static LOCK: Mutex<()> = Mutex::new(());

/// The people saved, and whether recognizing speakers is on.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Store {
    /// Some(false) once turned off in Saved speakers; on otherwise (None,
    /// and the Some(true) of the builds that asked).
    #[serde(default)]
    pub on: Option<bool>,
    #[serde(default)]
    pub people: Vec<Person>,
    /// The model the store's embeddings were last made again for (renew);
    /// None in a store no transcript has been heard into since 2026-12-06.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}

/// The model of an embedding that does not say: the one the builds before
/// 2026-12-06 had, none of them released.
const FIRST_MODEL: &str = "redimnet2-b2-vox2-lm";

fn first_model() -> String {
    FIRST_MODEL.into()
}

impl Store {
    pub fn is_on(&self) -> bool {
        self.on != Some(false)
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(from = "PersonFile")]
pub struct Person {
    pub id: String,
    pub name: String,
    /// Their voices, the one saved first first: never empty.
    pub voices: Vec<Sample>,
    /// When, in seconds since 1970.
    pub made: u64,
}

/// One voice of a person: a speaker of a transcript, as they were heard.
#[derive(Clone, Serialize, Deserialize)]
pub struct Sample {
    /// Its clip to play is people/<id>.wav.
    pub id: String,
    /// The embedding a new speaker is matched against: one clip's, the
    /// speaker's first that is their voice (sample_of), as the tests that
    /// set the rule saved people.
    pub profile: Vec<f32>,
    /// The model whose embedding profile is.
    #[serde(default = "first_model")]
    pub model: String,
    /// The transcript and speaker it was saved from.
    pub from: String,
    pub speaker: u32,
    pub made: u64,
}

/// A person as index.json has them, and as it had them while a person was
/// one voice (profile, from and speaker their own; the clip people/<the
/// person's id>.wav).
#[derive(Deserialize)]
struct PersonFile {
    id: String,
    name: String,
    #[serde(default)]
    voices: Vec<Sample>,
    #[serde(default)]
    profile: Vec<f32>,
    #[serde(default)]
    from: String,
    #[serde(default)]
    speaker: u32,
    #[serde(default)]
    made: u64,
}

impl From<PersonFile> for Person {
    fn from(f: PersonFile) -> Person {
        let mut voices = f.voices;
        if voices.is_empty() && !f.profile.is_empty() {
            voices.push(Sample {
                id: f.id.clone(),
                profile: f.profile,
                model: first_model(),
                from: f.from,
                speaker: f.speaker,
                made: f.made,
            });
        }
        Person {
            id: f.id,
            name: f.name,
            voices,
            made: f.made,
        }
    }
}

/// One speaker of a transcript.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Voice {
    pub speaker: u32,
    /// Their clean clips' embeddings, in the order heard.
    pub clips: Vec<Vec<f32>>,
    /// The model whose embeddings clips are.
    #[serde(default = "first_model")]
    pub model: String,
    /// Whether a clip to play was kept (heard/<transcript>.<n>.wav).
    pub audio: bool,
    /// The person they were named or recognized as.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<String>,
    /// Whether the person's name was recognized, not given by hand.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub proposed: bool,
    /// The people they were said not to be.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not: Vec<String>,
    /// Their name is text alone: the person it was has been forgotten, and
    /// is not saved again from it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub text: bool,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Heard {
    pub voices: Vec<Voice>,
}

/// A transcript's names as the voices changed them, for the window: the
/// whole list, and the speakers whose names were recognized.
#[derive(Clone, Serialize)]
pub struct Renamed {
    pub recent: String,
    pub names: Vec<String>,
    pub proposed: Vec<u32>,
}

fn root(data: &Path) -> PathBuf {
    data.join("voices")
}

fn heard_file(data: &Path, id: &str) -> PathBuf {
    root(data).join("heard").join(format!("{id}.json"))
}

pub fn heard_wav(data: &Path, id: &str, speaker: u32) -> PathBuf {
    root(data).join("heard").join(format!("{id}.{speaker}.wav"))
}

/// The clip of a person's voice, by the voice's id.
pub fn sample_wav(data: &Path, id: &str) -> PathBuf {
    root(data).join("people").join(format!("{id}.wav"))
}

/// A transcript's trouble in this module's words.
fn said(p: crate::strings::Problem) -> String {
    format!("{}: {}", p.key, p.detail)
}

/// The people. Until 2026-12-04 a speaker no one had named was saved too,
/// as one of "the Others", matched against no one and listed for naming
/// (Peter: "what is anyone meant to do with the unnamed ones"); those are
/// let go here, their clips with them, and gone from the file at its next
/// write. A speaker linked to one is no one (settle).
pub fn load_store(data: &Path) -> Store {
    let mut s: Store = fs::read(root(data).join("index.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    s.people.retain(|p| {
        let keep = !p.name.trim().is_empty() && !p.voices.is_empty();
        if !keep {
            let _ = fs::remove_file(sample_wav(data, &p.id));
            for v in &p.voices {
                let _ = fs::remove_file(sample_wav(data, &v.id));
            }
        }
        keep
    });
    s
}

fn save_store(data: &Path, s: &Store) -> Result<(), String> {
    write(
        &root(data).join("index.json"),
        &serde_json::to_vec(s).unwrap(),
    )
}

pub fn load_heard(data: &Path, id: &str) -> Option<Heard> {
    fs::read(heard_file(data, id))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
}

fn save_heard(data: &Path, id: &str, h: &Heard) -> Result<(), String> {
    write(&heard_file(data, id), &serde_json::to_vec(h).unwrap())
}

/// Written under another name and renamed into place.
fn write(p: &Path, b: &[u8]) -> Result<(), String> {
    if let Some(d) = p.parent() {
        fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let tmp = p.with_extension("part");
    fs::write(&tmp, b).map_err(|e| e.to_string())?;
    fs::rename(&tmp, p).map_err(|e| e.to_string())
}

/// The stretches as libpiquito takes them, in samples; "other" (0), a held
/// voice's, kept, as it is someone else's speech.
fn segs(stretches: &[Stretch]) -> Vec<SpkSeg> {
    stretches
        .iter()
        .map(|g| SpkSeg {
            start: (g.start * RATE as f64).round() as i64,
            end: (g.end * RATE as f64).round() as i64,
            speaker: g.speaker as i32,
        })
        .collect()
}

/// What hearing a transcript's speakers needs of its recording, cut on the
/// job's thread so that the recording need not be kept: each speaker's
/// clips' samples and the samples of the clip to play.
pub struct Cut {
    pub speakers: Vec<(u32, Vec<Vec<f32>>, Vec<f32>)>,
}

/// Each numbered speaker's clips in x, 16 kHz mono, from the transcript's
/// stretches.
pub fn cut(x: &[f32], stretches: &[Stretch]) -> Cut {
    let s = segs(stretches);
    let mut who: Vec<u32> = stretches
        .iter()
        .map(|g| g.speaker)
        .filter(|&n| n > 0)
        .collect();
    who.sort_unstable();
    who.dedup();
    let mut speakers = Vec::new();
    for n in who {
        // a clip is its pieces end to end: one, or for a speaker of short
        // answers several (pk_voice_pieces); one that runs past the
        // recording is left out
        let pieces = engine::voice_pieces(&s, n as i32, MAX_CLIPS);
        let whole = |c: &[(usize, usize)]| {
            let mut out = Vec::with_capacity(CLIP);
            for &(a, len) in c {
                out.extend_from_slice(x.get(a..a + len)?);
            }
            Some(out)
        };
        let clips: Vec<Vec<f32>> = pieces.iter().filter_map(|c| whole(c)).collect();
        // to play: from the first clip, on to the end of its stretch; a
        // clip of several pieces as it is
        let play = match pieces.first().map(|c| c.as_slice()) {
            Some(&[(a, _)]) => {
                let end = s
                    .iter()
                    .filter(|g| g.speaker == n as i32 && g.start <= a as i64 && g.end > a as i64)
                    .map(|g| g.end as usize)
                    .max()
                    .unwrap_or(a + CLIP);
                let b = end.min(a + PLAY).min(x.len());
                x.get(a..b).map(|c| c.to_vec()).unwrap_or_default()
            }
            Some(c) => whole(c).unwrap_or_default(),
            None => Vec::new(),
        };
        speakers.push((n, clips, play));
    }
    Cut { speakers }
}

/// The clips embedded and kept for transcript id, with each speaker's clip
/// to play; then, where recognizing speakers is on, each one recognized
/// (settle). The transcript's names as that changed them.
pub fn hear(data: &Path, id: &str, c: Cut, e: &mut Embed) -> Result<Option<Renamed>, String> {
    let model = e.model().to_string();
    renew(data, &model, &mut |x| e.run(x));
    let mut voices = Vec::new();
    for (n, clips, play) in c.speakers {
        let mut emb = Vec::new();
        for clip in &clips {
            emb.push(e.run(clip)?);
        }
        let audio = !play.is_empty()
            && crate::audio::save(
                &root(data).join("heard"),
                &format!("{id}.{n}"),
                &play,
                RATE as u32,
            )
            .is_ok();
        voices.push(Voice {
            speaker: n,
            clips: emb,
            model: model.clone(),
            audio,
            ..Default::default()
        });
    }
    let _g = LOCK.lock().unwrap();
    save_heard(data, id, &Heard { voices })?;
    if !load_store(data).is_on() {
        return Ok(None);
    }
    settle(data, id)
}

/// Every embedding of another model's made again with `model`'s, embed,
/// the first time a transcript is heard with it: a saved voice's from its
/// clip to play, and a transcript's speaker's from theirs, the one clip
/// where there were several, since the recording is not kept. The clip to
/// play opens with the 4 s the first embedding was of (cut). A voice with
/// no clip keeps its old embedding, which nothing is compared with.
///
/// The lock is taken a file at a time: a store of a hundred transcripts
/// is some hundreds of clips, half a minute on a phone, and a rename
/// meanwhile finds each voice whole, of one model or the other.
/// Whether hear will first make the saved voices again for model (renew):
/// a voice saved, or a speaker kept, with another model's embedding. The
/// apps say so while it runs, once, where it can take a minute: a voice a
/// clip of 4 s, 106 ms each on a Galaxy S24.
pub fn updating(data: &Path, model: &str) -> bool {
    let store = load_store(data);
    if store.model.as_deref() == Some(model) {
        return false;
    }
    if store
        .people
        .iter()
        .flat_map(|p| &p.voices)
        .any(|s| s.model != model)
    {
        return true;
    }
    fs::read_dir(root(data).join("heard"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|f| {
            f.file_name()
                .to_str()?
                .strip_suffix(".json")
                .map(String::from)
        })
        .filter_map(|id| load_heard(data, &id))
        .any(|h| h.voices.iter().any(|v| v.model != model && v.audio))
}

/// What renew embeds a held clip with: the speaker embedder's run.
type EmbedFn<'a> = dyn FnMut(&[f32]) -> Result<Vec<f32>, String> + 'a;

fn renew(data: &Path, model: &str, embed: &mut EmbedFn) {
    if load_store(data).model.as_deref() == Some(model) {
        return;
    }
    let mut again = |wav: PathBuf| {
        let x = crate::audio::load(&wav)?;
        embed(&x[..x.len().min(CLIP)]).ok()
    };
    let mut ids: Vec<String> = fs::read_dir(root(data).join("heard"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|f| Some(f.file_name().to_str()?.strip_suffix(".json")?.to_string()))
        .collect();
    ids.sort();
    for id in ids {
        let _g = LOCK.lock().unwrap();
        let Some(mut h) = load_heard(data, &id) else {
            continue;
        };
        let mut dirty = false;
        for v in h.voices.iter_mut().filter(|v| v.model != model && v.audio) {
            if let Some(c) = again(heard_wav(data, &id, v.speaker)) {
                v.clips = vec![c];
                v.model = model.to_string();
                dirty = true;
            }
        }
        if dirty {
            let _ = save_heard(data, &id, &h);
        }
    }
    let _g = LOCK.lock().unwrap();
    let mut store = load_store(data);
    for s in store.people.iter_mut().flat_map(|p| p.voices.iter_mut()) {
        if s.model != model {
            if let Some(c) = again(sample_wav(data, &s.id)) {
                s.profile = c;
                s.model = model.to_string();
            }
        }
    }
    store.model = Some(model.to_string());
    let _ = save_store(data, &store);
}

/// Transcript id's speakers who are no one yet: each one recognized as a
/// person, their name given as recognized; and one named by hand while
/// recognizing was off saved as who they were named. Under LOCK. The names
/// as changed, if they did.
fn settle(data: &Path, id: &str) -> Result<Option<Renamed>, String> {
    let Some(mut h) = load_heard(data, id) else {
        return Ok(None);
    };
    let mut store = load_store(data);
    // linked to a person who is no longer saved
    let gone = |store: &Store, v: &Voice| {
        v.person
            .as_ref()
            .is_some_and(|p| !store.people.iter().any(|q| &q.id == p))
    };
    // most transcripts, most times, have no one to settle: their words
    // need not be read
    if !h
        .voices
        .iter()
        .any(|v| !v.clips.is_empty() && (gone(&store, v) || (v.person.is_none() && !v.text)))
    {
        return Ok(None);
    }
    let Ok(mut t) = recent::load(data, id) else {
        return Ok(None);
    };
    let (mut changed, mut dirty) = (false, false);
    for v in h.voices.iter_mut().filter(|v| !v.clips.is_empty()) {
        let name = name_of(&t.names, v.speaker).to_string();
        if gone(&store, v) {
            v.person = None;
            v.proposed = false;
            v.text = !name.is_empty();
            dirty = true;
        }
        if v.person.is_some() || v.text {
            continue;
        }
        if !name.is_empty() {
            link_named(data, &mut store, id, v, &name);
            dirty = true;
        } else if let Some(p) = recognize(&store, v) {
            v.person = Some(store.people[p].id.clone());
            v.proposed = true;
            set_name(&mut t.names, v.speaker, &store.people[p].name);
            changed = true;
        }
    }
    if dirty || changed {
        save_store(data, &store)?;
        save_heard(data, id, &h)?;
    }
    if changed {
        recent::replace(data, &t).map_err(said)?;
    }
    Ok(changed.then(|| renamed(id, &t.names, &h)))
}

/// The names a file's earlier transcript had, for its new one's speakers:
/// the file transcribed again, or its speakers found again, keeps the
/// names its speakers were given by hand, with no voice matched. A speaker
/// with no clean clip is never recognized, nor one whose only clip is not
/// near enough (pk_voice_name), and came back as Speaker 4 from the file
/// he had just been named in (Peter's 9950X, 2026-12-04: "What did I do
/// wrong?"; that episode's two soundbites are 6 s and 7 s of speech).
///
/// A new speaker is the old one most of their speech was (half their
/// stretches' time or more, the same recording heard twice being the same
/// stretches), and takes that one's name where it was given by hand: one
/// recognized is recognized again, or not, by the rule. New speakers who
/// were one old speaker, joined by hand then, are joined now, their turns
/// the lowest-numbered's (as the window's join). A name that is text
/// alone, its person forgotten, is not carried: settle would save the
/// person again from it. The people saved from the old transcript's
/// speakers are saved from the new one's (to; the same transcript where
/// its speakers were found again, numbered as they are now). The names,
/// by speaker; none where none carry.
pub fn carry(
    data: &Path,
    old: &recent::Transcript,
    to: &str,
    segments: &mut [crate::transcribe::Segment],
    stretches: &mut [Stretch],
) -> Vec<String> {
    let _lock = LOCK.lock().unwrap();
    // recognized, or text alone: not names given by hand to carry
    let left: Vec<u32> = load_heard(data, &old.item.id)
        .map(|h| {
            h.voices
                .iter()
                .filter(|v| v.proposed || v.text)
                .map(|v| v.speaker)
                .collect()
        })
        .unwrap_or_default();
    let last = |g: &[Stretch]| g.iter().map(|g| g.speaker).max().unwrap_or(0) as usize;
    let (n, m) = (last(stretches), last(&old.stretches));
    let mut names = vec![String::new(); n];
    if n == 0 || m == 0 || old.names.iter().all(|x| x.trim().is_empty()) {
        return Vec::new();
    }
    // the time each new speaker speaks, and with each old one
    let (mut total, mut with) = (vec![0.0; n + 1], vec![vec![0.0; m + 1]; n + 1]);
    for g in stretches.iter().filter(|g| g.speaker > 0) {
        total[g.speaker as usize] += g.end - g.start;
        for h in old.stretches.iter().filter(|h| h.speaker > 0) {
            let both = g.end.min(h.end) - g.start.max(h.start);
            if both > 0.0 {
                with[g.speaker as usize][h.speaker as usize] += both;
            }
        }
    }
    // old speaker -> the first new speaker who was them
    let mut was: Vec<(u32, u32)> = Vec::new();
    for s in 1..=n {
        let Some(o) = (1..=m).max_by(|a, b| with[s][*a].total_cmp(&with[s][*b])) else {
            continue;
        };
        if total[s] <= 0.0 || with[s][o] * 2.0 < total[s] {
            continue;
        }
        let (s, o) = (s as u32, o as u32);
        let name = name_of(&old.names, o).trim();
        if name.is_empty() || left.contains(&o) {
            continue;
        }
        names[s as usize - 1] = name.to_string();
        match was.iter().find(|w| w.0 == o) {
            Some(&(_, first)) => {
                for seg in segments.iter_mut().filter(|x| x.speaker == Some(s)) {
                    seg.speaker = Some(first);
                }
                for g in stretches.iter_mut().filter(|g| g.speaker == s) {
                    g.speaker = first;
                }
            }
            None => was.push((o, s)),
        }
    }
    if names.iter().all(|x| x.is_empty()) {
        return Vec::new();
    }
    let mut store = load_store(data);
    let mut moved = false;
    for v in store.people.iter_mut().flat_map(|p| p.voices.iter_mut()) {
        let now = was
            .iter()
            .find(|w| v.from == old.item.id && w.0 == v.speaker);
        if let Some(&(_, s)) = now.filter(|w| to != old.item.id || w.1 != v.speaker) {
            (v.from, v.speaker) = (to.to_string(), s);
            moved = true;
        }
    }
    if moved {
        let _ = save_store(data, &store);
    }
    names
}

fn renamed(id: &str, names: &[String], h: &Heard) -> Renamed {
    Renamed {
        recent: id.to_string(),
        names: names.to_vec(),
        proposed: h
            .voices
            .iter()
            .filter(|v| v.proposed)
            .map(|v| v.speaker)
            .collect(),
    }
}

fn name_of(names: &[String], n: u32) -> &str {
    names
        .get(n as usize - 1)
        .map(|s| s.trim())
        .unwrap_or_default()
}

fn set_name(names: &mut Vec<String>, n: u32, name: &str) {
    while names.len() < n as usize {
        names.push(String::new());
    }
    names[n as usize - 1] = name.to_string();
}

/// Two names of one person: as typed but for case and the space around.
fn same(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// Later lists' transcripts in place of the same ones' earlier.
fn merge(out: &mut Vec<Renamed>, more: Vec<Renamed>) {
    for r in more {
        out.retain(|o| o.recent != r.recent);
        out.push(r);
    }
}

/// The person v is, by pk_voice_name, among those v was not said not to
/// be: every voice of a person's is a profile of theirs, where its
/// embedding is the model's that v's clips are.
fn recognize(store: &Store, v: &Voice) -> Option<usize> {
    let dim = v.clips.first()?.len();
    let (mut profiles, mut person) = (Vec::new(), Vec::new());
    for (i, p) in store.people.iter().enumerate() {
        if v.not.contains(&p.id) {
            continue;
        }
        for s in p
            .voices
            .iter()
            .filter(|s| s.model == v.model && s.profile.len() == dim)
        {
            profiles.push(s.profile.as_slice());
            person.push(i as i32);
        }
    }
    engine::voice_name(&v.clips, &profiles, &person, dim).map(|i| i as usize)
}

/// s made one of p's voices, their newest. Past MAX_VOICES the oldest of
/// those added goes, with its clip: the voice the person was saved by
/// stays, and the newest is what the user said last. libpiquito's test
/// could not tell this from keeping the first five (5,492 names against
/// 5,490; the limit was met in 2 of 30 orders of its episodes).
fn add_voice(data: &Path, p: &mut Person, s: Sample) {
    p.voices.push(s);
    while p.voices.len() > MAX_VOICES {
        let old = p.voices.remove(1);
        let _ = fs::remove_file(sample_wav(data, &old.id));
    }
}

/// An id no person and no voice has.
fn fresh_id(store: &Store) -> String {
    loop {
        let id = recent::new_id();
        if !store
            .people
            .iter()
            .any(|p| p.id == id || p.voices.iter().any(|s| s.id == id))
        {
            return id;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

/// v, speaker of transcript from, as a voice to save: the embedding of
/// the first clip that is their voice (pk_voice_first: a speaker's first
/// stretch can open on someone else's line), and their clip to play
/// copied beside the people's.
fn sample_of(data: &Path, store: &Store, from: &str, v: &Voice) -> Sample {
    let id = fresh_id(store);
    if v.audio {
        let dst = sample_wav(data, &id);
        if let Some(d) = dst.parent() {
            let _ = fs::create_dir_all(d);
        }
        let _ = fs::copy(heard_wav(data, from, v.speaker), dst);
    }
    Sample {
        id,
        profile: v.clips[engine::voice_first(&v.clips, v.clips[0].len())].clone(),
        model: v.model.clone(),
        from: from.to_string(),
        speaker: v.speaker,
        made: recent::now(),
    }
}

/// v given name by hand: the person of that name's, and their voice added
/// to that person's where the rule does not hear v as them already
/// (add_voice); or a new person's, saved from v. Whoever they were before,
/// they are not.
fn link_named(data: &Path, store: &mut Store, from: &str, v: &mut Voice, name: &str) {
    if let Some(w) = v.person.take() {
        if !v.not.contains(&w) {
            v.not.push(w);
        }
    }
    v.proposed = false;
    v.text = false;
    if let Some(i) = store.people.iter().position(|p| same(&p.name, name)) {
        let pid = store.people[i].id.clone();
        v.not.retain(|w| w != &pid);
        let p = &store.people[i];
        if recognize(store, v) != Some(i)
            && !p
                .voices
                .iter()
                .any(|s| s.from == from && s.speaker == v.speaker)
        {
            let s = sample_of(data, store, from, v);
            add_voice(data, &mut store.people[i], s);
        }
        v.person = Some(pid);
    } else {
        let s = sample_of(data, store, from, v);
        v.person = Some(s.id.clone());
        store.people.push(Person {
            id: s.id.clone(),
            name: name.trim().to_string(),
            made: s.made,
            voices: vec![s],
        });
    }
}

/// The window's names for transcript id, old to new: each speaker renamed
/// by hand saved as, or linked to, the person of that name (renamed_one).
/// Then the people recognized wherever else they speak (spread). The
/// transcripts whose names that changed; this one only where its names are
/// no longer the window's.
pub fn renamed_by_hand(
    data: &Path,
    id: &str,
    old: &[String],
    new: &[String],
) -> Result<Vec<Renamed>, String> {
    let _g = LOCK.lock().unwrap();
    let mut store = load_store(data);
    if !store.is_on() {
        return Ok(Vec::new());
    }
    let Some(h) = load_heard(data, id) else {
        return Ok(Vec::new());
    };
    let changes: Vec<u32> = h
        .voices
        .iter()
        .filter(|v| !v.clips.is_empty() && name_of(old, v.speaker) != name_of(new, v.speaker))
        .map(|v| v.speaker)
        .collect();
    if changes.is_empty() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for n in changes {
        let more = renamed_one(data, &mut store, id, n, name_of(new, n))?;
        merge(&mut out, more);
    }
    save_store(data, &store)?;
    merge(&mut out, spread(data, Some(id))?);
    out.retain(|r| {
        r.recent != id
            || (1..=r.names.len().max(new.len()) as u32)
                .any(|n| name_of(&r.names, n) != name_of(new, n))
    });
    Ok(out)
}

/// Speaker n of transcript id given the name b by hand ("": none, back to
/// "Speaker n"). Under LOCK; the store is the caller's to save.
///
/// Where one of a person's voices was saved from this very speaker, the
/// name is that voice's: named again, the person is renamed if this is
/// their only voice (a spelling put right is not a second person, whose
/// voice, the same one, would take every vote from the first), and else
/// the voice goes to the person of the new name; un-named, the voice is
/// let go, and the person with their last. Anyone else was recognized or
/// linked: un-named or named another, they are not that person, and are
/// not proposed as them again.
fn renamed_one(
    data: &Path,
    store: &mut Store,
    id: &str,
    n: u32,
    b: &str,
) -> Result<Vec<Renamed>, String> {
    let Some(mut h) = load_heard(data, id) else {
        return Ok(Vec::new());
    };
    let Some(v) = h.voices.iter_mut().find(|v| v.speaker == n) else {
        return Ok(Vec::new());
    };
    let theirs = |s: &Sample| s.from == id && s.speaker == n;
    let own = store
        .people
        .iter()
        .position(|p| v.person.as_deref() == Some(p.id.as_str()) && p.voices.iter().any(theirs));
    let Some(i) = own else {
        if b.is_empty() {
            if let Some(w) = v.person.take() {
                if !v.not.contains(&w) {
                    v.not.push(w);
                }
            }
            v.proposed = false;
            v.text = false;
        } else {
            link_named(data, store, id, v, b);
        }
        save_heard(data, id, &h)?;
        return Ok(Vec::new());
    };
    let pid = store.people[i].id.clone();
    if !b.is_empty() && (store.people[i].voices.len() == 1 || same(&store.people[i].name, b)) {
        return rename_in(data, store, &pid, b);
    }
    let k = store.people[i].voices.iter().position(theirs).unwrap();
    let s = store.people[i].voices.remove(k);
    let last = store.people[i].voices.is_empty();
    v.person = None;
    v.proposed = false;
    v.text = false;
    if b.is_empty() {
        let _ = fs::remove_file(sample_wav(data, &s.id));
    } else if let Some(q) = store.people.iter_mut().find(|q| same(&q.name, b)) {
        v.person = Some(q.id.clone());
        add_voice(data, q, s);
    } else {
        let id = fresh_id(store);
        v.person = Some(id.clone());
        store.people.push(Person {
            id,
            name: b.trim().to_string(),
            made: recent::now(),
            voices: vec![s],
        });
    }
    save_heard(data, id, &h)?;
    if !last {
        return Ok(Vec::new());
    }
    store.people.retain(|p| p.id != pid);
    unlink(data, &pid, false)
}

/// Person pid given name: renamed, or, where it is another person's name,
/// the two made one: the other kept, by their name as it was given first,
/// with this one's voices after their own (add_voice). Every
/// speaker linked to pid is theirs, by that name. Under LOCK; the store is
/// the caller's to save. The transcripts whose speakers that changed.
fn rename_in(
    data: &Path,
    store: &mut Store,
    pid: &str,
    name: &str,
) -> Result<Vec<Renamed>, String> {
    let Some(i) = store.people.iter().position(|p| p.id == pid) else {
        return Ok(Vec::new());
    };
    let into = store
        .people
        .iter()
        .position(|p| p.id != pid && same(&p.name, name));
    let (to, name) = match into {
        Some(_) => {
            let p = store.people.remove(i);
            let q = store
                .people
                .iter_mut()
                .find(|q| same(&q.name, name))
                .unwrap();
            for s in p.voices {
                add_voice(data, q, s);
            }
            (q.id.clone(), q.name.clone())
        }
        None => {
            store.people[i].name = name.trim().to_string();
            (pid.to_string(), name.trim().to_string())
        }
    };
    let mut out = Vec::new();
    for item in recent::list(data) {
        let Some(mut h) = load_heard(data, &item.id) else {
            continue;
        };
        let is = |v: &Voice| v.person.as_deref() == Some(pid);
        if !h
            .voices
            .iter()
            .any(|v| is(v) || v.not.iter().any(|w| w == pid))
        {
            continue;
        }
        let mut linked = false;
        for v in h.voices.iter_mut() {
            // not the one, not the two
            for w in v.not.iter_mut().filter(|w| *w == pid) {
                *w = to.clone();
            }
            if is(v) {
                v.person = Some(to.clone());
                linked = true;
            }
        }
        save_heard(data, &item.id, &h)?;
        if !linked {
            continue;
        }
        let Ok(mut t) = recent::load(data, &item.id) else {
            continue;
        };
        for v in h.voices.iter().filter(|v| v.person.as_deref() == Some(&to)) {
            set_name(&mut t.names, v.speaker, &name);
        }
        recent::replace(data, &t).map_err(said)?;
        out.push(renamed(&item.id, &t.names, &h));
    }
    Ok(out)
}

/// Person pid is no longer saved: the speakers linked to them are no
/// one's. A name given by hand stays, as text, and so does a recognized
/// one where keep (Forget, which says the names stay); else a recognized
/// name goes with the person it came from. Under LOCK. The transcripts
/// whose names or marks that changed.
fn unlink(data: &Path, pid: &str, keep: bool) -> Result<Vec<Renamed>, String> {
    let mut out = Vec::new();
    for item in recent::list(data) {
        let Some(mut h) = load_heard(data, &item.id) else {
            continue;
        };
        let is = |v: &Voice| v.person.as_deref() == Some(pid);
        if !h
            .voices
            .iter()
            .any(|v| is(v) || v.not.iter().any(|w| w == pid))
        {
            continue;
        }
        let linked = h.voices.iter().any(is);
        let mut t = match linked {
            true => recent::load(data, &item.id).ok(),
            false => None,
        };
        let mut shown = false;
        for v in h.voices.iter_mut() {
            v.not.retain(|w| w != pid);
            if !is(v) {
                continue;
            }
            v.person = None;
            if let Some(t) = t.as_mut() {
                if v.proposed && !keep {
                    set_name(&mut t.names, v.speaker, "");
                }
                v.text = !name_of(&t.names, v.speaker).is_empty();
            }
            shown |= v.proposed;
            v.proposed = false;
        }
        save_heard(data, &item.id, &h)?;
        if let Some(t) = t.filter(|_| shown) {
            recent::replace(data, &t).map_err(said)?;
            out.push(renamed(&item.id, &t.names, &h));
        }
    }
    Ok(out)
}

/// Every transcript's speakers who are no one yet recognized again, as the
/// people have changed; skip's left out.
fn spread(data: &Path, skip: Option<&str>) -> Result<Vec<Renamed>, String> {
    let mut out = Vec::new();
    for item in recent::list(data) {
        if Some(item.id.as_str()) == skip {
            continue;
        }
        if let Some(r) = settle(data, &item.id)? {
            out.push(r);
        }
    }
    Ok(out)
}

/// Turned on or off, by Saved speakers' checkbox. On, every transcript's
/// speakers already heard are recognized, and those named meanwhile saved.
pub fn set_on(data: &Path, on: bool) -> Result<Vec<Renamed>, String> {
    let _g = LOCK.lock().unwrap();
    let mut store = load_store(data);
    store.on = Some(on);
    save_store(data, &store)?;
    if !on {
        return Ok(Vec::new());
    }
    spread(data, None)
}

/// Which of transcript id's speakers have recognized names.
pub fn proposed(data: &Path, id: &str) -> Vec<u32> {
    load_heard(data, id)
        .map(|h| {
            h.voices
                .iter()
                .filter(|v| v.proposed)
                .map(|v| v.speaker)
                .collect()
        })
        .unwrap_or_default()
}

/// Which of transcript id's speakers have a clip to play.
pub fn heard_speakers(data: &Path, id: &str) -> Vec<u32> {
    load_heard(data, id)
        .map(|h| {
            h.voices
                .iter()
                .filter(|v| v.audio && heard_wav(data, id, v.speaker).is_file())
                .map(|v| v.speaker)
                .collect()
        })
        .unwrap_or_default()
}

/// A person for Saved speakers.
#[derive(Clone, Serialize)]
pub struct Listed {
    pub id: String,
    pub name: String,
    /// The transcripts on the recent list they speak in.
    pub transcripts: usize,
    /// Their voices, the one saved first first.
    pub voices: Vec<ListedVoice>,
}

#[derive(Clone, Serialize)]
pub struct ListedVoice {
    pub id: String,
    /// Whether its clip is there to play.
    pub audio: bool,
    /// The file of the transcript it was saved from, while that is on the
    /// recent list: what one voice of a person is told from another by.
    pub file: String,
}

/// Whether recognizing is on, and the people, by name.
pub fn list(data: &Path) -> (bool, Vec<Listed>) {
    let store = load_store(data);
    let items = recent::list(data);
    let heard: Vec<Heard> = items
        .iter()
        .filter_map(|i| load_heard(data, &i.id))
        .collect();
    let mut out: Vec<Listed> = store
        .people
        .iter()
        .map(|p| Listed {
            id: p.id.clone(),
            name: p.name.clone(),
            transcripts: heard
                .iter()
                .filter(|h| h.voices.iter().any(|v| v.person.as_deref() == Some(&p.id)))
                .count(),
            voices: p
                .voices
                .iter()
                .map(|s| ListedVoice {
                    id: s.id.clone(),
                    audio: sample_wav(data, &s.id).is_file(),
                    file: items
                        .iter()
                        .find(|i| i.id == s.from)
                        .map(|i| i.name.clone())
                        .unwrap_or_default(),
                })
                .collect(),
        })
        .collect();
    out.sort_by_key(|p| p.name.to_lowercase());
    (store.is_on(), out)
}

/// A person renamed in Saved speakers, and every transcript where they
/// speak given the new name; to another person's name, the two are one
/// (rename_in). Then the people recognized again elsewhere.
pub fn rename_person(data: &Path, pid: &str, name: &str) -> Result<Vec<Renamed>, String> {
    let _g = LOCK.lock().unwrap();
    if name.trim().is_empty() {
        return Ok(Vec::new());
    }
    let mut store = load_store(data);
    let mut out = rename_in(data, &mut store, pid, name)?;
    save_store(data, &store)?;
    merge(&mut out, spread(data, None)?);
    Ok(out)
}

/// A person forgotten: their voices and clips; the speakers they were
/// linked to keep the names they have, as text, and are no one's. The
/// transcripts whose marks that changed.
pub fn delete_person(data: &Path, pid: &str) -> Result<Vec<Renamed>, String> {
    let _g = LOCK.lock().unwrap();
    let mut store = load_store(data);
    for p in store.people.iter().filter(|p| p.id == pid) {
        for s in &p.voices {
            let _ = fs::remove_file(sample_wav(data, &s.id));
        }
    }
    store.people.retain(|p| p.id != pid);
    save_store(data, &store)?;
    unlink(data, pid, true)
}

/// One voice of a person's several let go, with its clip: the undo for two
/// people made one who were not. Their last voice stays; Forget is for
/// the person.
pub fn remove_voice(data: &Path, pid: &str, voice: &str) -> Result<(), String> {
    let _g = LOCK.lock().unwrap();
    let mut store = load_store(data);
    let Some(p) = store.people.iter_mut().find(|p| p.id == pid) else {
        return Ok(());
    };
    if p.voices.len() < 2 || !p.voices.iter().any(|s| s.id == voice) {
        return Ok(());
    }
    p.voices.retain(|s| s.id != voice);
    let _ = fs::remove_file(sample_wav(data, voice));
    save_store(data, &store)
}

/// Every saved voice let go: the people, and each transcript's clips and
/// embeddings. Whether recognizing is on stays as it was.
pub fn delete_all(data: &Path) -> Result<(), String> {
    let _g = LOCK.lock().unwrap();
    let on = load_store(data).on;
    let _ = fs::remove_dir_all(root(data));
    save_store(
        data,
        &Store {
            on,
            people: Vec::new(),
            model: None,
        },
    )
}

/// The voices of transcripts no longer on the recent list let go: each
/// one's embeddings and clips to play. The people stay. Nothing where the
/// list can't be read (recent::ids).
pub fn prune(data: &Path) {
    let _g = LOCK.lock().unwrap();
    let Some(keep) = recent::ids(data) else {
        return;
    };
    let Ok(rd) = fs::read_dir(root(data).join("heard")) else {
        return;
    };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let id = name.split('.').next().unwrap_or_default();
        if !keep.iter().any(|k| k == id) {
            let _ = fs::remove_file(e.path());
        }
    }
}

/// Whether transcript id's speakers have been heard.
pub fn has_heard(data: &Path, id: &str) -> bool {
    heard_file(data, id).is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A unit vector near axis k (cosine c with it), the rest along axis 5.
    fn near(k: usize, c: f32) -> Vec<f32> {
        let mut v = vec![0f32; 8];
        v[k] = c;
        v[5] = (1.0 - c * c).sqrt();
        v
    }

    /// The cost of hearing a transcript's speakers: VOICES_WAV, a 16 kHz
    /// mono WAV, with VOICES_TURNS, piquito-c speakers' "start end speaker"
    /// lines, through cut and hear with PIQUITO_EMBEDDER's model.
    ///
    ///     VOICES_WAV=… VOICES_TURNS=… PIQUITO_EMBEDDER=… \
    ///       cargo test --release --lib voices::tests::measure -- --ignored --nocapture
    #[test]
    #[ignore]
    fn measure() {
        let get = |k: &str| PathBuf::from(std::env::var_os(k).unwrap_or_else(|| panic!("{k}")));
        let x = crate::decode::decode(&get("VOICES_WAV")).unwrap();
        let st: Vec<Stretch> = fs::read_to_string(get("VOICES_TURNS"))
            .unwrap()
            .lines()
            .filter_map(|l| {
                let p: Vec<&str> = l.split_whitespace().collect();
                Some(Stretch {
                    start: p.first()?.parse().ok()?,
                    end: p.get(1)?.parse().ok()?,
                    speaker: p.get(2)?.parse::<u32>().ok()? + 1,
                })
            })
            .collect();
        let m = engine::Model::load(&get("PIQUITO_EMBEDDER")).unwrap();
        let data = tmp("measure");
        for threads in [1, 2, 4] {
            let mut e = Embed::new(&m, threads).unwrap();
            let t = std::time::Instant::now();
            let c = cut(&x, &st);
            let clips: usize = c.speakers.iter().map(|s| s.1.len()).sum();
            let n = c.speakers.len();
            let cut_s = t.elapsed().as_secs_f64();
            hear(&data, "1", c, &mut e).unwrap();
            println!(
                "{threads} threads: {:.0} min of audio, {n} speakers, {clips} clips: cut {cut_s:.3} s, all {:.3} s",
                x.len() as f64 / RATE as f64 / 60.0,
                t.elapsed().as_secs_f64()
            );
        }
        let _ = fs::remove_dir_all(&data);
    }

    /// A store's embeddings made again by PIQUITO_EMBEDDER's model:
    /// VOICES_DATA, a copy of an app's data folder, which is changed.
    ///
    ///     VOICES_DATA=… PIQUITO_EMBEDDER=… \
    ///       cargo test --release --lib voices::tests::renewed -- --ignored --nocapture
    #[test]
    #[ignore]
    fn renewed() {
        let get = |k: &str| PathBuf::from(std::env::var_os(k).unwrap_or_else(|| panic!("{k}")));
        let data = get("VOICES_DATA");
        let m = engine::Model::load(&get("PIQUITO_EMBEDDER")).unwrap();
        let mut e = Embed::new(&m, 0).unwrap();
        let count = |data: &Path, model: &str| {
            let s = load_store(data);
            let saved = s.people.iter().flat_map(|p| &p.voices);
            let heard: Vec<Voice> = fs::read_dir(root(data).join("heard"))
                .unwrap()
                .flatten()
                .filter_map(|f| serde_json::from_slice::<Heard>(&fs::read(f.path()).ok()?).ok())
                .flat_map(|h| h.voices)
                .collect();
            (
                saved.clone().count(),
                saved.filter(|v| v.model == model).count(),
                heard.len(),
                heard.iter().filter(|v| v.model == model).count(),
            )
        };
        let model = e.model().to_string();
        println!(
            "before: {:?} (saved voices, of {model}; speakers heard, of it)",
            count(&data, &model)
        );
        let (t, mut n) = (std::time::Instant::now(), 0);
        renew(&data, &model, &mut |x| {
            n += 1;
            e.run(x)
        });
        println!("{n} clips in {:.3} s", t.elapsed().as_secs_f64());
        println!("after: {:?}", count(&data, &model));
        let _g = LOCK.lock().unwrap();
        let s = load_store(&data);
        for id in recent::list(&data).iter().map(|i| &i.id) {
            for v in load_heard(&data, id).iter().flat_map(|h| &h.voices) {
                let was = v
                    .person
                    .as_ref()
                    .and_then(|p| s.people.iter().find(|q| &q.id == p));
                let now = recognize(
                    &s,
                    &Voice {
                        not: Vec::new(),
                        ..v.clone()
                    },
                )
                .map(|i| &s.people[i]);
                println!(
                    "  {id} speaker {}: {} -> {}",
                    v.speaker,
                    was.map_or("no one", |p| &p.name),
                    now.map_or("no one", |p| &p.name)
                );
            }
        }
    }

    /// Two recordings end to end: VOICES_A and VOICES_B, each a path
    /// without its extension to a 16 kHz WAV and piquito-c speakers' turns
    /// (.wav, .tsv); VOICES_NAMES, "n=Name,..." for A's speakers. A heard
    /// and named, then B heard: B's names as proposed.
    #[test]
    #[ignore]
    fn two_recordings() {
        let get = |k: &str| std::env::var(k).unwrap_or_else(|_| panic!("{k}"));
        let read = |p: &str| {
            let x = crate::decode::decode(Path::new(&format!("{p}.wav"))).unwrap();
            let st: Vec<Stretch> = fs::read_to_string(format!("{p}.tsv"))
                .unwrap()
                .lines()
                .filter_map(|l| {
                    let p: Vec<&str> = l.split_whitespace().collect();
                    Some(Stretch {
                        start: p.first()?.parse().ok()?,
                        end: p.get(1)?.parse().ok()?,
                        speaker: p.get(2)?.parse().ok()?,
                    })
                })
                .collect();
            (x, st)
        };
        let m = engine::Model::load(Path::new(&get("PIQUITO_EMBEDDER"))).unwrap();
        let mut e = Embed::new(&m, 2).unwrap();
        let data = tmp("two");
        let (a, b) = (get("VOICES_A"), get("VOICES_B"));
        let (xa, sa) = read(&a);
        transcript(&data, "1", &a, 8);
        hear(&data, "1", cut(&xa, &sa), &mut e).unwrap();
        let mut names = vec![String::new(); 8];
        for kv in get("VOICES_NAMES").split(',') {
            let (n, name) = kv.split_once('=').unwrap();
            names[n.parse::<usize>().unwrap() - 1] = name.to_string();
        }
        renamed_by_hand(&data, "1", &vec![String::new(); 8], &names).unwrap();
        let (xb, sb) = read(&b);
        transcript(&data, "2", &b, 8);
        let r = hear(&data, "2", cut(&xb, &sb), &mut e).unwrap();
        println!("B: {:?}", r.map(|r| (r.names, r.proposed)));
        let s = load_store(&data);
        println!("saved: {} people", s.people.len());
        let _ = fs::remove_dir_all(&data);
    }

    fn voice(n: u32, k: usize) -> Voice {
        Voice {
            speaker: n,
            clips: vec![near(k, 0.9), near(k, 0.9), near(k, 0.9)],
            audio: false,
            ..Default::default()
        }
    }

    fn transcript(data: &Path, id: &str, path: &str, speakers: u32) {
        let t = recent::Transcript {
            item: recent::Item {
                id: id.into(),
                path: PathBuf::from(path),
                name: path.into(),
                duration: 1.0,
                finished: 0,
                took: 0.0,
                transcribed: 0.0,
                model: String::new(),
                fps: 0.0,
                size: 0,
                modified: 0,
            },
            peaks: Vec::new(),
            segments: Vec::new(),
            names: vec![String::new(); speakers as usize],
            stretches: Vec::new(),
            diarizer: "d".into(),
            hidden: false,
            marks: Vec::new(),
            language: String::new(),
            made: None,
            versions: Vec::new(),
            passages: Vec::new(),
        };
        recent::add(data, &t).unwrap();
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("piquito-voices-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// Transcript id on the recent list with these speakers heard.
    fn heard(data: &Path, id: &str, voices: Vec<Voice>) {
        transcript(data, id, &format!("/{id}.wav"), voices.len() as u32);
        save_heard(data, id, &Heard { voices }).unwrap();
    }

    /// The window's part of a rename: the names kept with the transcript,
    /// then told here.
    fn rename(data: &Path, id: &str, new: &[&str]) -> Vec<Renamed> {
        let mut t = recent::load(data, id).unwrap();
        let old = t.names.clone();
        t.names = new.iter().map(|s| s.to_string()).collect();
        recent::replace(data, &t).unwrap();
        renamed_by_hand(data, id, &old, &t.names).unwrap()
    }

    fn names(data: &Path, id: &str) -> Vec<String> {
        recent::load(data, id).unwrap().names
    }

    fn voice_of(data: &Path, id: &str, n: u32) -> Voice {
        let h = load_heard(data, id).unwrap();
        h.voices.into_iter().find(|v| v.speaker == n).unwrap()
    }

    fn settled(data: &Path, id: &str) -> Option<Renamed> {
        let _g = LOCK.lock().unwrap();
        settle(data, id).unwrap()
    }

    /// A speaker heard in one clip, a soundbite of a few seconds, is
    /// recognized by it when it is near enough, or less near and well
    /// clear of everyone else (pk_voice_name's rule for one clip), and
    /// saved by it when named.
    #[test]
    fn one_clip_is_enough_when_near() {
        let data = tmp("one");
        let one = |n: u32, k: usize, c: f32| Voice {
            clips: vec![near(k, c)],
            ..voice(n, k)
        };
        heard(&data, "1", vec![one(1, 0, 0.9), one(2, 1, 0.9)]);
        rename(&data, "1", &["Donald", "Kara"]);
        assert_eq!(load_store(&data).people.len(), 2, "saved from one clip");
        // the same voice; and one at about 0.52 with it and 0.43 with Kara
        heard(&data, "2", vec![one(1, 0, 0.9), one(2, 0, 0.1)]);
        let r = settled(&data, "2").unwrap();
        assert_eq!(r.names, ["Donald", ""]);
        assert_eq!(r.proposed, [1]);
        assert_eq!(voice_of(&data, "2", 2).person, None);
        // at about 0.50 with it and nowhere near Kara
        let mut clear = vec![0f32; 8];
        clear[0] = 0.55;
        clear[6] = (1f32 - 0.55 * 0.55).sqrt();
        let lone = Voice {
            clips: vec![clear],
            ..voice(1, 0)
        };
        heard(&data, "3", vec![lone]);
        assert_eq!(settled(&data, "3").unwrap().names, ["Donald"]);
        let _ = fs::remove_dir_all(&data);
    }

    /// A file transcribed again keeps the names given by hand, a speaker
    /// with one clip or none too; a recognized name is the rule's to give
    /// again; speakers who were one are one; and the people are saved from
    /// the new transcript's speakers, with no voice added.
    #[test]
    fn a_file_transcribed_again_keeps_its_names() {
        let data = tmp("carry");
        let st = |a: f64, b: f64, n: u32| Stretch {
            start: a,
            end: b,
            speaker: n,
        };
        let one = |n: u32, k: usize| Voice {
            clips: vec![near(k, 0.9)],
            ..voice(n, k)
        };
        // 3 has one clean clip and 4 none: neither is ever recognized
        let voices = || vec![voice(1, 0), voice(2, 1), one(3, 2)];
        heard(&data, "1", voices());
        let mut old = recent::load(&data, "1").unwrap();
        old.stretches = vec![
            st(0.0, 10.0, 1),
            st(10.0, 20.0, 2),
            st(20.0, 30.0, 1),
            st(30.0, 33.0, 3),
            st(33.0, 35.0, 4),
        ];
        recent::replace(&data, &old).unwrap();
        rename(&data, "1", &["Kara", "Scott", "Donald", "Ed"]);
        assert_eq!(load_store(&data).people.len(), 3, "Ed has no clip to save");
        // Scott as if recognized, not named by hand
        let mut h = load_heard(&data, "1").unwrap();
        h.voices[1].proposed = true;
        save_heard(&data, "1", &h).unwrap();
        let old = recent::load(&data, "1").unwrap();

        // heard again: the same stretches, but 20-30 s a speaker of its own
        let mut stretches = vec![
            st(0.0, 10.0, 1),
            st(10.0, 20.0, 2),
            st(20.0, 30.0, 5),
            st(30.0, 33.0, 3),
            st(33.0, 35.0, 4),
        ];
        let mut segments: Vec<crate::transcribe::Segment> = stretches
            .iter()
            .map(|g| crate::transcribe::Segment {
                start: g.start,
                end: g.end,
                text: String::new(),
                words: Vec::new(),
                speaker: Some(g.speaker),
            })
            .collect();
        let names = carry(&data, &old, "2", &mut segments, &mut stretches);
        assert_eq!(names, ["Kara", "", "Donald", "Ed", "Kara"]);
        assert_eq!(
            segments
                .iter()
                .map(|s| s.speaker.unwrap())
                .collect::<Vec<_>>(),
            [1, 2, 1, 3, 4]
        );
        assert_eq!(stretches[2].speaker, 1);
        let s = load_store(&data);
        let from = |name: &str| {
            let v = &s.people.iter().find(|p| p.name == name).unwrap().voices;
            (v.len(), v[0].from.clone(), v[0].speaker)
        };
        assert_eq!(from("Kara"), (1, "2".to_string(), 1));
        assert_eq!(from("Donald"), (1, "2".to_string(), 3));
        assert_eq!(from("Scott"), (1, "1".to_string(), 2), "not carried");

        // the new transcript in the old one's place, its speakers heard
        heard(&data, "2", voices());
        let mut t = recent::load(&data, "2").unwrap();
        (t.names, t.stretches) = (names, stretches);
        recent::replace(&data, &t).unwrap();
        let r = settled(&data, "2").unwrap();
        assert_eq!(r.names, ["Kara", "Scott", "Donald", "Ed", "Kara"]);
        assert_eq!(r.proposed, [2], "Scott is recognized again");
        let s = load_store(&data);
        assert_eq!(s.people.len(), 3);
        assert!(
            s.people.iter().all(|p| p.voices.len() == 1),
            "no voice added"
        );
        assert!(voice_of(&data, "2", 3).person.is_some(), "one clip, named");

        // speakers found again on the same transcript, numbered the other
        // way round: the people's voices are the speakers as numbered now
        heard(&data, "4", vec![voice(1, 3), voice(2, 4)]);
        let mut again = recent::load(&data, "4").unwrap();
        again.stretches = vec![st(0.0, 5.0, 1), st(5.0, 9.0, 2)];
        recent::replace(&data, &again).unwrap();
        rename(&data, "4", &["Ann", "Bo"]);
        // and Bo forgotten: a name that is text alone
        let mut s = load_store(&data);
        s.people.retain(|p| p.name != "Bo");
        save_store(&data, &s).unwrap();
        let mut h = load_heard(&data, "4").unwrap();
        (h.voices[1].person, h.voices[1].text) = (None, true);
        save_heard(&data, "4", &h).unwrap();
        let again = recent::load(&data, "4").unwrap();
        let mut turned = vec![st(0.0, 5.0, 2), st(5.0, 9.0, 1)];
        let names = carry(&data, &again, "4", &mut [], &mut turned);
        assert_eq!(names, ["", "Ann"], "Bo's name is not carried");
        let s = load_store(&data);
        let ann = &s.people.iter().find(|p| p.name == "Ann").unwrap().voices;
        assert_eq!(
            (ann.len(), ann[0].from.as_str(), ann[0].speaker),
            (1, "4", 2)
        );

        // nothing named before: nothing carried
        let mut none = old;
        none.names = Vec::new();
        assert!(carry(&data, &none, "3", &mut segments, &mut t.stretches).is_empty());
        let _ = fs::remove_dir_all(&data);
    }

    /// Nothing asked: named in one transcript, recognized in the next. No
    /// one is saved until named. A recognized name taken away is not given
    /// again, and the speaker named someone else is that person.
    #[test]
    fn named_then_recognized_then_corrected() {
        let data = tmp("flow");
        heard(&data, "1", vec![voice(1, 0), voice(2, 1)]);
        assert!(settled(&data, "1").is_none());
        assert!(
            load_store(&data).people.is_empty(),
            "no one named, no one saved"
        );
        rename(&data, "1", &["Kara", ""]);
        let s = load_store(&data);
        assert_eq!(s.people.len(), 1);
        assert_eq!(
            (s.people[0].name.as_str(), s.people[0].voices.len()),
            ("Kara", 1)
        );
        let kara = s.people[0].id.clone();

        // a second transcript: speaker 2 is Kara's voice, speaker 1 a stranger
        heard(&data, "2", vec![voice(1, 3), voice(2, 0)]);
        let r = settled(&data, "2").unwrap();
        assert_eq!(r.names, vec!["".to_string(), "Kara".to_string()]);
        assert_eq!(r.proposed, vec![2]);
        assert_eq!(proposed(&data, "2"), vec![2]);

        // the name emptied: "Speaker 2" again, and not Kara for good
        assert!(rename(&data, "2", &["", ""]).is_empty());
        let v = voice_of(&data, "2", 2);
        assert_eq!(
            (v.person, v.proposed, v.not),
            (None, false, vec![kara.clone()])
        );
        assert!(settled(&data, "2").is_none());
        assert_eq!(names(&data, "2"), vec!["", ""]);
        assert_eq!(load_store(&data).people.len(), 1, "Kara is still saved");

        // named someone else: a person of their own
        rename(&data, "2", &["", "Ed"]);
        let s = load_store(&data);
        assert_eq!(s.people.len(), 2);
        let v = voice_of(&data, "2", 2);
        assert_eq!(
            v.person.as_deref(),
            s.people
                .iter()
                .find(|p| p.name == "Ed")
                .map(|p| p.id.as_str())
        );
        assert_eq!(v.not, vec![kara]);
        let _ = fs::remove_dir_all(&data);
    }

    /// Turned off, nothing is saved; turned on again, the speakers named
    /// meanwhile are.
    #[test]
    fn off_saves_nothing() {
        let data = tmp("off");
        set_on(&data, false).unwrap();
        heard(&data, "1", vec![voice(1, 0)]);
        assert!(rename(&data, "1", &["Kara"]).is_empty());
        assert!(load_store(&data).people.is_empty());
        assert!(!list(&data).0);
        set_on(&data, true).unwrap();
        let s = load_store(&data);
        assert_eq!(s.people.len(), 1);
        assert_eq!(s.people[0].name, "Kara");
        let _ = fs::remove_dir_all(&data);
    }

    /// The speaker a person was saved from, named again: the person is
    /// renamed, wherever they were recognized, and is not two people of
    /// one voice. Un-named, the person goes, and the names recognized from
    /// them.
    #[test]
    fn a_name_put_right_renames_the_person() {
        let data = tmp("spelling");
        heard(&data, "1", vec![voice(1, 0)]);
        heard(&data, "2", vec![voice(1, 0)]);
        let r = rename(&data, "1", &["Scot"]);
        assert_eq!(r.len(), 1, "recognized in the other transcript");
        assert_eq!(names(&data, "2"), vec!["Scot"]);
        let r = rename(&data, "1", &["Scott"]);
        let s = load_store(&data);
        assert_eq!(s.people.len(), 1);
        assert_eq!(s.people[0].name, "Scott");
        assert_eq!(names(&data, "2"), vec!["Scott"]);
        assert_eq!(
            r.iter().map(|r| r.recent.as_str()).collect::<Vec<_>>(),
            vec!["2"]
        );
        assert_eq!(proposed(&data, "2"), vec![1], "still marked as recognized");

        let r = rename(&data, "1", &[""]);
        assert!(load_store(&data).people.is_empty());
        assert_eq!(names(&data, "2"), vec![""]);
        assert_eq!(r.len(), 1);
        assert!(r[0].proposed.is_empty());
        let _ = fs::remove_dir_all(&data);
    }

    /// A speaker the rule did not recognize, given a saved person's name:
    /// one more voice of that person, by which they are recognized after;
    /// past MAX_VOICES the oldest added goes. A recognized speaker adds
    /// none.
    #[test]
    fn a_saved_name_adds_a_voice() {
        let data = tmp("several");
        heard(&data, "1", vec![voice(1, 0)]);
        rename(&data, "1", &["Kara"]);
        heard(&data, "2", vec![voice(1, 0)]);
        assert!(settled(&data, "2").is_some());
        assert_eq!(load_store(&data).people[0].voices.len(), 1);
        for (id, k) in [("3", 1), ("4", 2), ("5", 3), ("6", 4), ("7", 6), ("8", 7)] {
            heard(&data, id, vec![voice(1, k)]);
            assert!(settled(&data, id).is_none(), "another voice: no one");
            rename(&data, id, &["kara"]);
            assert_eq!(
                voice_of(&data, id, 1).person,
                Some(load_store(&data).people[0].id.clone())
            );
        }
        let s = load_store(&data);
        assert_eq!(s.people.len(), 1);
        let from: Vec<&str> = s.people[0].voices.iter().map(|v| v.from.as_str()).collect();
        assert_eq!(from, ["1", "5", "6", "7", "8"], "the first, and the newest");
        let (on, l) = list(&data);
        assert!(on);
        assert_eq!((l[0].transcripts, l[0].voices.len()), (8, MAX_VOICES));

        // heard as the voice added last: recognized, and no voice added
        heard(&data, "9", vec![voice(1, 7)]);
        let r = settled(&data, "9").unwrap();
        assert_eq!((r.names, r.proposed), (vec!["Kara".to_string()], vec![1]));
        assert_eq!(load_store(&data).people[0].voices.len(), MAX_VOICES);

        // one voice of several, named someone else: the voice goes with it
        rename(&data, "5", &["Ed"]);
        let s = load_store(&data);
        assert_eq!(s.people.len(), 2);
        let ed = s.people.iter().find(|p| p.name == "Ed").unwrap();
        assert_eq!((ed.voices.len(), ed.voices[0].from.as_str()), (1, "5"));
        let kara = s.people.iter().find(|p| p.name == "Kara").unwrap();
        assert_eq!(kara.voices.len(), MAX_VOICES - 1);
        // and two people of two voices each are told apart
        heard(&data, "10", vec![voice(1, 3), voice(2, 6)]);
        let r = settled(&data, "10").unwrap();
        assert_eq!(r.names, vec!["Ed".to_string(), "Kara".to_string()]);

        // a voice removed in Saved speakers; the last one stays
        remove_voice(&data, &kara.id, &kara.voices[1].id).unwrap();
        remove_voice(&data, &ed.id, &ed.voices[0].id).unwrap();
        let s = load_store(&data);
        assert_eq!(
            s.people.iter().map(|p| p.voices.len()).sum::<usize>(),
            MAX_VOICES - 2 + 1
        );
        let _ = fs::remove_dir_all(&data);
    }

    /// Renamed in Saved speakers, every transcript they are in says so; to
    /// another person's name, the two are one, with the voices of both.
    /// Forgotten, the names stay and no one is saved from them again.
    #[test]
    fn renamed_merged_forgotten() {
        let data = tmp("rename");
        heard(&data, "1", vec![voice(1, 0)]);
        heard(&data, "2", vec![voice(1, 1)]);
        rename(&data, "1", &["Scott"]);
        rename(&data, "2", &["Scott (ad)"]);
        let s = load_store(&data);
        assert_eq!(s.people.len(), 2);
        let ad = s
            .people
            .iter()
            .find(|p| p.name == "Scott (ad)")
            .unwrap()
            .id
            .clone();
        let r = rename_person(&data, &ad, "Scott G").unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!(names(&data, "2"), vec!["Scott G"]);
        rename_person(&data, &ad, "scott").unwrap();
        let s = load_store(&data);
        assert_eq!(s.people.len(), 1, "two people of one name are one");
        assert_eq!(s.people[0].voices.len(), 2);
        assert_eq!(names(&data, "2"), vec!["Scott"], "by the name given first");
        assert_eq!(voice_of(&data, "2", 1).person, Some(s.people[0].id.clone()));

        let pid = s.people[0].id.clone();
        delete_person(&data, &pid).unwrap();
        assert!(load_store(&data).people.is_empty());
        assert_eq!(names(&data, "1"), vec!["Scott"]);
        assert!(voice_of(&data, "1", 1).text);
        // the people changing elsewhere does not save Scott again
        heard(&data, "3", vec![voice(1, 2)]);
        rename(&data, "3", &["Ed"]);
        let s = load_store(&data);
        assert_eq!(s.people.len(), 1);
        assert_eq!(s.people[0].name, "Ed");

        delete_all(&data).unwrap();
        assert!(load_store(&data).people.is_empty());
        assert!(!has_heard(&data, "1"));
        let _ = fs::remove_dir_all(&data);
    }

    /// Embeddings are their model's. A speaker heard with one model is not
    /// matched against a voice saved with another, though the numbers are
    /// the same; and the first transcript heard with a new model makes
    /// every embedding again from its clip to play, once.
    #[test]
    fn another_model() {
        let data = tmp("model");
        let old = |n: u32, k: usize, audio: bool| Voice {
            model: first_model(),
            audio,
            ..voice(n, k)
        };
        heard(&data, "1", vec![old(1, 0, true), old(2, 1, false)]);
        rename(&data, "1", &["Ann", "Bob"]);
        let ann = load_store(&data).people[0].voices[0].clone();
        assert_eq!(ann.model, FIRST_MODEL);
        // 6 s to play, as cut keeps, for the speaker and for the person
        let play = vec![0.25f32; 6 * RATE];
        let wav = |dir: &str, id: &str| {
            crate::audio::save(&root(&data).join(dir), id, &play, RATE as u32).unwrap();
        };
        wav("heard", "1.1");
        wav("people", &ann.id);

        // the same numbers from another model are no one's
        let new = |n: u32, k: usize| Voice {
            model: "b4".into(),
            ..voice(n, k)
        };
        assert_eq!(recognize(&load_store(&data), &old(1, 0, false)), Some(0));
        assert_eq!(recognize(&load_store(&data), &new(1, 0)), None);
        assert!(updating(&data, "b4"));
        assert!(
            !updating(&data, FIRST_MODEL),
            "all of them the first model's already"
        );

        // made again: 4 s of each clip, embedded as the new model would
        let mut calls = Vec::new();
        let mut embed = |x: &[f32]| {
            calls.push(x.len());
            Ok(near(2, 0.9))
        };
        renew(&data, "b4", &mut embed);
        renew(&data, "b4", &mut embed);
        assert_eq!(calls, vec![CLIP, CLIP], "once each, and not again");
        assert!(!updating(&data, "b4"), "nothing left to make again");
        let s = load_store(&data);
        assert_eq!(s.model.as_deref(), Some("b4"));
        assert_eq!(s.people[0].voices[0].model, "b4");
        assert_eq!(s.people[0].voices[0].profile, near(2, 0.9));
        // Bob had no clip to play: his voice is as it was, and compared with nothing
        assert_eq!(s.people[1].voices[0].model, FIRST_MODEL);
        let v = voice_of(&data, "1", 1);
        assert_eq!((v.model.as_str(), v.clips.len()), ("b4", 1));
        assert_eq!(
            v.person,
            Some(s.people[0].id.clone()),
            "who they are is kept"
        );
        assert_eq!(voice_of(&data, "1", 2).clips.len(), 3);
        assert_eq!(recognize(&s, &new(1, 2)), Some(0));
        assert_eq!(recognize(&s, &new(1, 1)), None);

        // a file of before the models were named is the first model's
        let b = fs::read(heard_file(&data, "1")).unwrap();
        let mut j: serde_json::Value = serde_json::from_slice(&b).unwrap();
        j["voices"][1].as_object_mut().unwrap().remove("model");
        fs::write(heard_file(&data, "1"), serde_json::to_vec(&j).unwrap()).unwrap();
        assert_eq!(voice_of(&data, "1", 2).model, FIRST_MODEL);
        let _ = fs::remove_dir_all(&data);
    }

    /// index.json as the builds before 2026-12-04 wrote it: a person one
    /// voice, the Others saved beside them, the question answered.
    #[test]
    fn the_store_before_several_voices() {
        let data = tmp("before");
        heard(&data, "1", vec![voice(1, 0), voice(2, 1)]);
        let mut h = load_heard(&data, "1").unwrap();
        h.voices[0].person = Some("100".into());
        h.voices[1].person = Some("200".into());
        save_heard(&data, "1", &h).unwrap();
        let mut t = recent::load(&data, "1").unwrap();
        t.names = vec!["Kara".into(), String::new()];
        recent::replace(&data, &t).unwrap();
        let old = serde_json::json!({
            "on": true,
            "people": [
                {"id": "100", "name": "Kara", "profile": near(0, 0.9), "from": "1", "speaker": 1, "made": 5},
                {"id": "200", "name": "", "profile": near(1, 0.9), "from": "1", "speaker": 2, "made": 6},
            ],
        });
        write(&root(&data).join("index.json"), old.to_string().as_bytes()).unwrap();
        fs::create_dir_all(root(&data).join("people")).unwrap();
        fs::write(sample_wav(&data, "200"), b"x").unwrap();

        let s = load_store(&data);
        assert!(s.is_on());
        assert_eq!(s.people.len(), 1, "the Other is let go");
        assert!(!sample_wav(&data, "200").exists());
        let p = &s.people[0];
        assert_eq!(
            (p.id.as_str(), p.voices.len(), p.voices[0].id.as_str()),
            ("100", 1, "100")
        );
        assert_eq!(
            (p.voices[0].from.as_str(), p.voices[0].speaker, p.made),
            ("1", 1, 5)
        );
        // the Other's speaker is no one, and can be named
        assert!(settled(&data, "1").is_none());
        assert_eq!(voice_of(&data, "1", 2).person, None);
        rename(&data, "1", &["Kara", "Ed"]);
        assert_eq!(load_store(&data).people.len(), 2);
        let _ = fs::remove_dir_all(&data);
    }

    /// Clips are cut where pk_voice_pieces says, and the one to play runs
    /// on to its stretch's end, at most 6 s. A speaker with two stretches
    /// is heard in every 4 s window of them, and one of short answers in
    /// the answers end to end.
    #[test]
    fn cut_follows_the_stretches() {
        let x: Vec<f32> = (0..30 * RATE).map(|i| i as f32).collect();
        let st = |start: f64, end: f64, speaker: u32| Stretch {
            start,
            end,
            speaker,
        };
        let st = vec![
            st(0.0, 10.0, 1),
            st(10.0, 12.0, 2),
            st(12.0, 17.0, 1),
            st(18.0, 20.0, 3),
            st(21.0, 23.0, 3),
            st(24.0, 26.0, 3),
        ];
        let c = cut(&x, &st);
        let (n, clips, play) = &c.speakers[0];
        assert_eq!(*n, 1);
        let at = |sec: f64| (sec * RATE as f64) as f32;
        assert_eq!(
            clips.iter().map(|c| c[0]).collect::<Vec<_>>(),
            [at(0.25), at(4.25), at(12.25)]
        );
        assert!(clips.iter().all(|c| c.len() == CLIP));
        assert_eq!(play.len(), PLAY);
        // speaker 3's three answers of 2 s: 1.5 s of each, 4 s of that
        let (_, clips, play) = &c.speakers[2];
        assert_eq!(clips.len(), 1);
        assert_eq!(clips[0].len(), CLIP);
        assert_eq!(clips[0][0], at(18.25));
        assert_eq!(clips[0][RATE * 3 / 2], at(21.25));
        assert_eq!(clips[0][RATE * 3], at(24.25));
        assert_eq!(play, &clips[0]);
        // speaker 2's 2 s: no clean clip, nothing to play
        assert!(c.speakers[1].1.is_empty() && c.speakers[1].2.is_empty());
    }
}
