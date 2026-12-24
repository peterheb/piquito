//! A transcript in the formats Save writes, for the window and piquito-cli
//! alike, so that the two write the same bytes: text and Markdown of its
//! sentences, each with its time if asked; SRT and WebVTT of its subtitle
//! track, the engine's cues (pk_captions); and JSON, piquito/1, the
//! document piquito-c's --json writes too (libpiquito's docs/API-1.0.md):
//! what made it, the sentences with every word's time, the cues as their
//! lines, the passages where the model likely failed, and in piquito-cli's
//! the chunks with their tokens.

use crate::engine;
use crate::model;
use crate::transcribe::{Mark, Segment, Window};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The formats, by the extension each is saved under
pub const FORMATS: &[&str] = &["txt", "md", "srt", "vtt", "json"];

/// Where stem.ext can go in dir without writing over anything: stem.ext,
/// else "stem 2.ext" ("stem (2).ext" on Windows, as Explorer numbers
/// copies), and so on.
pub fn free_path(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let first = dir.join(format!("{stem}.{ext}"));
    if !first.exists() {
        return first;
    }
    (2..)
        .map(|n| {
            dir.join(if cfg!(windows) {
                format!("{stem} ({n}).{ext}")
            } else {
                format!("{stem} {n}.{ext}")
            })
        })
        .find(|p| !p.exists())
        .unwrap()
}

/// A transcript's name, its original's without the extension
pub fn stem_of(original: &Path) -> String {
    original
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "transcript".into())
}

/// A model as the JSON names it (piquito/1's "models"): its name, which a
/// newer file may carry too, its file's digest (pk_model_caps' id, 64 hex
/// digits), and its family, the file's architecture ("parakeet-tdt",
/// "cohere-asr", "sortformer"), as piquito-c's json_model writes one.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Named {
    pub name: String,
    pub id: String,
    pub family: String,
}

impl Named {
    pub fn of(m: &engine::Model) -> Named {
        let c = m.caps();
        Named {
            name: m.name(),
            id: c.id,
            family: c.family,
        }
    }
}

/// Every option that shaped a transcript, as it was in force (piquito-c's
/// json_asked): the language the model was told, None where it heard the
/// language itself; the style ("verbatim", "clean"), None for the model's
/// own; the longest chunk in seconds; whether speech the model wrote nothing
/// for was heard again (retry) and a cut in mid-sentence heard with the
/// speech past it (context_cut); and Parakeet's fast mode, which the apps
/// never ask.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Asked {
    pub language: Option<String>,
    pub style: Option<String>,
    pub max_chunk: f64,
    pub retry: bool,
    pub context_cut: bool,
    pub fast: bool,
}

/// How fine a transcript's times are: what each is a multiple of, in
/// seconds (pk_model_caps' time_step_s: 0.08 for Parakeet, 0.01 for
/// Cohere), and whose they are, "recognizer", None where the model gives
/// its words none.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Times {
    pub step: f64,
    pub from: Option<String>,
}

/// What made a transcript, as its JSON says (piquito/1's "engine",
/// "models", "asked" and "times"): taken from the engine and the models
/// as it is transcribed, and kept with it, since the file a model's name
/// stands for may be another by the time the transcript is saved (a model
/// updated, or deleted). The diarizer's where one found its speakers.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Made {
    pub engine: String,
    pub recognizer: Named,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diarizer: Option<Named>,
    pub asked: Asked,
    pub times: Times,
}

impl Made {
    /// A run of model by asr, as asr is asked now (Asr::asking).
    pub fn of(model: &engine::Model, asr: &engine::Asr) -> Made {
        let caps = model.caps();
        let a = asr.asking(model);
        Made {
            engine: engine::version(),
            recognizer: Named::of(model),
            diarizer: None,
            asked: Asked {
                language: a.language,
                style: match a.style {
                    engine::STYLE_VERBATIM => Some("verbatim".into()),
                    engine::STYLE_CLEAN => Some("clean".into()),
                    _ => None,
                },
                max_chunk: a.max_chunk_s,
                retry: a.retry,
                context_cut: a.context,
                fast: false,
            },
            times: Times {
                step: caps.time_step_s,
                from: caps.word_times.then(|| "recognizer".into()),
            },
        }
    }

    /// The same, its speakers found by diarizer.
    pub fn heard_by(mut self, diarizer: Option<&engine::Model>) -> Made {
        self.diarizer = diarizer.map(Named::of);
        self
    }
}

/// What a transcript is written from: the file's name, the recording's
/// length in seconds, the model that made it, and its segments; and where
/// it shows its speakers (the window's switch, piquito-cli's --speakers),
/// their names, the name of speaker n at n - 1, empty or not there for one
/// not named, and the diarizer that found them, where it is known. What an
/// app's window calls each of them unnamed, in its language, is in called:
/// "Other" first, then speaker n at n; empty, as piquito-cli has it, for
/// piquito-c's "Speaker n".
/// Without names a file has no speakers, whatever its segments know of
/// them. A lone voice is named in the text only with name_lone, as
/// piquito-cli names it (piquito-c does too): the apps show one voice as they
/// show none, and their JSON keeps its speaker all the same. For the JSON
/// alone: what made it (None for a transcript kept by a build from before
/// it was kept), and the passages where the model likely failed.
#[derive(Clone, Copy)]
pub struct Transcript<'a> {
    pub name: &'a str,
    pub duration: f64,
    pub model: Option<&'a str>,
    pub segments: &'a [Segment],
    pub names: Option<&'a [String]>,
    pub called: &'a [String],
    pub diarizer: Option<&'a str>,
    pub name_lone: bool,
    pub made: Option<&'a Made>,
    pub marks: &'a [Mark],
}

/// What the held voices that took no number are called in a file
/// (piquito-c's OTHER): one name for what may be several voices.
const OTHER: &str = "Other";

impl Transcript<'_> {
    /// The speaker of a segment, where the file shows speakers: 0 for the
    /// held voices that took no number (pk_held_others), Other, named at
    /// their turns as a speaker is and "speaker": 0 in the JSON, as piquito-c
    /// writes them (its core/cli.c, OTHER).
    fn speaker(&self, s: &Segment) -> Option<u32> {
        self.names.and(s.speaker)
    }

    /// Whether segment i starts a turn, where the file shows speakers: its
    /// speaker another than the one before.
    fn turn(&self, i: usize) -> bool {
        let segs = self.segments;
        self.names.is_some()
            && i > 0
            && segs[i].speaker.is_some()
            && segs[i].speaker != segs[i - 1].speaker
    }

    /// The transcript as its text and cues name its speakers: none for a
    /// lone voice, unless name_lone.
    fn shown(&self) -> Self {
        let lone = || {
            let mut who = self.segments.iter().filter_map(|s| s.speaker);
            who.next().is_none_or(|a| who.all(|b| b == a))
        };
        Transcript {
            names: self.names.filter(|_| self.name_lone || !lone()),
            ..*self
        }
    }

    /// Speaker n's name: the one given, else what the window calls it
    /// (called), so that a file reads as the screen did, else "Speaker n",
    /// and 0's "Other", as piquito-c writes them (its core/cli.c, --speakers).
    fn name_of(&self, n: u32) -> String {
        let at = |names: &[String], i: usize| {
            let s = names.get(i)?.trim();
            (!s.is_empty()).then(|| s.to_string())
        };
        let i = n as usize;
        self.names
            .filter(|_| n > 0)
            .and_then(|names| at(names, i - 1))
            .or_else(|| at(self.called, i))
            .unwrap_or_else(|| match n {
                0 => OTHER.to_string(),
                n => format!("Speaker {n}"),
            })
    }
}

/// Transcript's called from the JSON array the phones give it in; none, and so
/// piquito-c's words, where it cannot be read.
#[cfg_attr(not(any(target_os = "android", target_os = "ios")), allow(dead_code))]
pub fn called(json: &str) -> Vec<String> {
    serde_json::from_str(json).unwrap_or_default()
}

/// t in a format: times before each sentence of .txt and .md if asked.
pub fn text(t: &Transcript, ext: &str, times: bool) -> Result<String, String> {
    text_windows(t, ext, times, &[])
}

/// text(), and in json the chunks the engine transcribed with their tokens,
/// where windows has them, as piquito-c writes them (piquito-cli's; the
/// apps keep no chunks with a transcript, and their files leave them out).
pub fn text_windows(
    t: &Transcript,
    ext: &str,
    times: bool,
    windows: &[Window],
) -> Result<String, String> {
    // the JSON's speakers are the transcript's own, a lone voice's too, and
    // its words piquito-c's in every language of the window: a program reads it
    let all = &Transcript { called: &[], ..*t };
    let t = &t.shown();
    let segs = t.segments;
    // the name that starts each segment beginning a turn, where the file shows
    // speakers: a turn is a speaker's segments in a row
    let turns: Vec<Option<String>> = segs
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let who = t.speaker(s)?;
            let before = i.checked_sub(1).and_then(|p| t.speaker(&segs[p]));
            (before != Some(who)).then(|| t.name_of(who))
        })
        .collect();
    Ok(match ext {
        // a turn starts after a blank line, with its speaker's name, as
        // piquito-c writes it (cli.c's print_sentences)
        "txt" => {
            let mut out = String::new();
            for (i, (s, name)) in segs.iter().zip(&turns).enumerate() {
                if i > 0 && (name.is_some() || t.turn(i)) {
                    out.push('\n');
                }
                if times {
                    out.push_str(&stamp(s.start));
                    out.push_str("  ");
                }
                if let Some(n) = name {
                    out.push_str(n);
                    out.push_str(": ");
                }
                out.push_str(&s.text);
                out.push('\n');
            }
            if out.is_empty() {
                out.push('\n');
            }
            out
        }
        "md" => {
            let paras: Vec<String> = segs
                .iter()
                .zip(&turns)
                .map(|(s, name)| {
                    let said = match name {
                        Some(n) => format!("**{}:** {}", md_esc(n), md_esc(&s.text)),
                        None => md_esc(&s.text),
                    };
                    if times {
                        format!("`{}` {said}", stamp(s.start))
                    } else {
                        said
                    }
                })
                .collect();
            format!("# {}\n\n{}\n", md_esc(t.name), paras.join("\n\n"))
        }
        "srt" => cues(t)?
            .iter()
            .enumerate()
            .map(|(i, c)| {
                format!(
                    "{}\n{} --> {}\n{}\n\n",
                    i + 1,
                    ms_stamp(c.start, ','),
                    ms_stamp(c.end, ','),
                    c.text
                )
            })
            .collect(),
        // with speakers each cue names its voice too, as piquito-c's does
        "vtt" => {
            let body: String = cues(t)?
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    let voice = c.speaker.map_or(String::new(), |n| {
                        format!("<v {}>", vtt_text(&t.name_of(n)))
                    });
                    format!(
                        "{}\n{} --> {}\n{voice}{}\n\n",
                        i + 1,
                        ms_stamp(c.start, '.'),
                        ms_stamp(c.end, '.'),
                        vtt_text(&c.text)
                    )
                })
                .collect();
            format!("WEBVTT\n\n{body}")
        }
        "json" => json(all, &cues(all)?, windows),
        _ => return Err(format!("No such format: {ext}")),
    })
}

/// A cue as the files write it: its times in milliseconds, its text with a
/// line break where its second line begins, and an ellipsis after one cut
/// at a pause in mid-sentence (PK_CUE_PAUSE); and its first word, the
/// transcript's first-th, whose speaker the JSON gives it even where its
/// text names none (json).
pub struct Cue {
    pub start: i64,
    pub end: i64,
    pub text: String,
    pub first: usize,
    /// Whose words they are, where the transcript shows speakers: a change
    /// of speaker ends a cue, so a cue is one speaker's.
    pub speaker: Option<u32>,
}

const PK_CUE_PAUSE: i32 = 8;

/// The subtitle track of t: English's rules for a model of English alone,
/// and for any other the engine's own guess whether its words are English.
/// With speakers, a change of speaker ends a cue, and the first word of each
/// turn carries its speaker's name, "Speaker 1: ", so that its line counts
/// the name (pk_captions; piquito-c's --srt writes the same).
pub fn cues(t: &Transcript) -> Result<Vec<Cue>, String> {
    let (timed, words, raw) = captioned(t)?;
    Ok(raw
        .iter()
        .map(|c| {
            let (first, n) = (c.first as usize, c.n as usize);
            let mut text = String::new();
            for (k, w) in timed.iter().enumerate().skip(first).take(n) {
                if k > first && k as i32 == c.line2 {
                    text.push('\n');
                } else if k > first && !w.glued {
                    text.push(' ');
                }
                text.push_str(&w.text);
            }
            if c.flags & PK_CUE_PAUSE != 0 {
                text.push('\u{2026}');
            }
            Cue {
                start: c.start,
                end: c.end,
                text,
                first,
                speaker: words.get(first).and_then(|s| *s),
            }
        })
        .collect())
}

/// The words' language, before any name goes in: the one the model was
/// told, else English for a model of English alone, else the engine's guess
/// from all of them (pk_language_guess), as piquito-c's --language and
/// file_language have it.
fn language(t: &Transcript, timed: &[engine::TWord]) -> Option<String> {
    if let Some(l) = t.made.and_then(|m| m.asked.language.clone()) {
        return Some(l);
    }
    let english = match t.model.and_then(model::entry) {
        Some(e) if e.languages == ["en"] => 1,
        _ => -1,
    };
    engine::captions_lang(timed, english)
}

/// t's words as pk_captions is given them, a turn's first with its name in
/// front where t shows speakers (shown: not a lone voice's, unless asked);
/// each word's speaker; and the cues.
#[allow(clippy::type_complexity)]
fn captioned(
    t: &Transcript,
) -> Result<(Vec<engine::TWord>, Vec<Option<u32>>, Vec<engine::Cue>), String> {
    let t = &t.shown();
    let ms = |s: f64| (s * 1000.0).round() as i64;
    let words: Vec<(&crate::transcribe::Word, Option<u32>)> = t
        .segments
        .iter()
        .flat_map(|s| s.words.iter().map(move |w| (w, t.speaker(s))))
        .collect();
    let mut timed: Vec<engine::TWord> = words
        .iter()
        .map(|(w, _)| engine::TWord {
            text: w.text.clone(),
            start: ms(w.start),
            end: ms(w.end),
            said: ms(w.end),
            glued: w.glued,
        })
        .collect();
    let lang = language(t, &timed);
    let speaker: Option<Vec<i32>> = words
        .iter()
        .any(|(_, s)| s.is_some())
        .then(|| words.iter().map(|(_, s)| s.unwrap_or(0) as i32).collect());
    if let Some(spk) = &speaker {
        for i in 0..timed.len() {
            if words[i].1.is_some() && (i == 0 || spk[i] != spk[i - 1]) {
                timed[i].text = format!("{}: {}", t.name_of(spk[i] as u32), timed[i].text);
            }
        }
    }
    let raw = engine::captions(&timed, speaker.as_deref(), lang.as_deref(), ms(t.duration))?;
    Ok((timed, words.iter().map(|(_, s)| *s).collect(), raw))
}

/// The document piquito-c's --json writes too, piquito/1 (libpiquito's
/// docs/API-1.0.md), byte for byte for the same recording, model and
/// options, but for -v's "run", which piquito-c alone writes: the engine and
/// the models that made it, each with its file's digest and family; the
/// file and its length; what was asked; the language, the one the model was
/// told or the words' own; how fine the times are; with speakers, each
/// speaker present by id, a lone voice's too; the segments, each with its
/// words; the cues, each with its speaker and its lines, the SRT's; the
/// passages where the model likely failed; and with windows the chunks
/// the engine transcribed (piquito-cli's; the apps' files leave them out), each
/// with its words as the first of the transcript's and how many, and its
/// tokens. A transcript kept from before its Made was gives its models'
/// names alone, and no "asked" or "times". A segment to a few lines, a word
/// to a line, a cue to a line.
fn json(t: &Transcript, cues: &[Cue], windows: &[Window]) -> String {
    let j = |s: &str| serde_json::to_string(s).unwrap();
    let null = |s: &Option<String>| s.as_deref().map_or_else(|| "null".into(), j);
    let seg = |s: &Segment| {
        let words: Vec<String> = s
            .words
            .iter()
            .map(|w| {
                format!(
                    "      {{\"word\": {}, \"start\": {}, \"end\": {}}}",
                    j(&w.text),
                    r3(w.start),
                    r3(w.end)
                )
            })
            .collect();
        let who = t
            .speaker(s)
            .map_or(String::new(), |n| format!(", \"speaker\": {n}"));
        format!(
            "    {{\"start\": {}, \"end\": {}{who}, \"text\": {}, \"words\": [\n{}\n    ]}}",
            r3(s.start),
            r3(s.end),
            j(&s.text),
            words.join(",\n")
        )
    };
    let present: std::collections::BTreeSet<u32> =
        t.segments.iter().filter_map(|s| t.speaker(s)).collect();
    // a diarizer ran: the speakers, none where no one said a word, as
    // piquito-c writes them; not where the speakers are hidden (no names).
    // Other is last, id 0 and "other": true, so that a reader tells it from
    // a speaker by neither its name nor its place.
    let mut list: Vec<String> = present
        .iter()
        .filter(|&&n| n > 0)
        .map(|&n| format!("    {{\"id\": {n}, \"name\": {}}}", j(&t.name_of(n))))
        .collect();
    if present.contains(&0) {
        list.push(format!(
            "    {{\"id\": 0, \"name\": {}, \"other\": true}}",
            j(OTHER)
        ));
    }
    let heard = t.names.is_some() && (!list.is_empty() || t.diarizer.is_some());
    let speakers = match heard {
        true => format!(",\n  \"speakers\": {}", json_list(&list)),
        false => String::new(),
    };
    // the models, as piquito-c's json_made: the recognizer, and the
    // diarizer where the speakers are written; a name alone where what made
    // the transcript was not kept
    let named = |n: &Named| {
        format!(
            "{{\"name\": {}, \"id\": {}, \"family\": {}}}",
            j(&n.name),
            j(&n.id),
            j(&n.family)
        )
    };
    let name_only = |n: &str| format!("{{\"name\": {}}}", j(n));
    let made = t.made;
    let mut models = Vec::new();
    match made {
        Some(m) => models.push(format!("\"recognizer\": {}", named(&m.recognizer))),
        None => {
            if let Some(n) = t.model.filter(|m| !m.is_empty()) {
                models.push(format!("\"recognizer\": {}", name_only(n)));
            }
        }
    }
    if let Some(d) = t.diarizer.filter(|_| heard) {
        let d = match made.and_then(|m| m.diarizer.as_ref()) {
            Some(n) => named(n),
            None => name_only(d),
        };
        models.push(format!("\"diarizer\": {d}"));
    }
    let engine = made.map_or_else(engine::version, |m| m.engine.clone());
    let asked = made.map_or(String::new(), |m| {
        let a = &m.asked;
        // "context": words to expect, which neither the apps nor piquito-c ask
        format!(
            ",\n  \"asked\": {{\"language\": {}, \"style\": {}, \"context\": null, \"max_chunk\": {}, \"retry\": {}, \"context_cut\": {}, \"fast\": {}}}",
            null(&a.language),
            null(&a.style),
            r3(a.max_chunk),
            a.retry,
            a.context_cut,
            a.fast
        )
    });
    let times = made.map_or(String::new(), |m| {
        format!(
            ",\n  \"times\": {{\"step\": {}, \"from\": {}}}",
            r3(m.times.step),
            null(&m.times.from)
        )
    });
    // each word's speaker, for its cue's: a lone voice's too, which the
    // cue's lines leave unnamed
    let spoken: Vec<Option<u32>> = t
        .segments
        .iter()
        .flat_map(|s| s.words.iter().map(move |_| t.speaker(s)))
        .collect();
    let cue = |c: &Cue| {
        let who = spoken
            .get(c.first)
            .copied()
            .flatten()
            .map_or(String::new(), |n| format!(", \"speaker\": {n}"));
        let lines: Vec<String> = c.text.split('\n').map(j).collect();
        format!(
            "    {{\"start\": {}, \"end\": {}{who}, \"lines\": [{}]}}",
            r3(c.start as f64 / 1000.0),
            r3(c.end as f64 / 1000.0),
            lines.join(", ")
        )
    };
    let timed: Vec<engine::TWord> = t
        .segments
        .iter()
        .flat_map(|s| {
            s.words.iter().map(|w| engine::TWord {
                text: w.text.clone(),
                glued: w.glued,
                ..Default::default()
            })
        })
        .collect();
    let lang = null(&language(t, &timed));
    let segs: Vec<String> = t.segments.iter().map(seg).collect();
    let cues: Vec<String> = cues.iter().map(cue).collect();
    // the passages where the model likely failed, as piquito-c's json_marks
    let marks: Vec<String> = t
        .marks
        .iter()
        .map(|m| {
            let kinds: Vec<String> = m.kinds.iter().map(|k| j(k)).collect();
            format!(
                "    {{\"start\": {}, \"end\": {}, \"kinds\": [{}], \"unheard\": {}}}",
                r3(m.start),
                r3(m.end),
                kinds.join(", "),
                r3(m.unheard)
            )
        })
        .collect();
    // each chunk: its stretch, the silence to the next, its words as the
    // first of the transcript's words (counted across the segments) and
    // how many (a sentence carried across a cut has words in two), the
    // stretches of it heard again, and its tokens
    let mut first = 0;
    let chunks: Vec<String> = windows
        .iter()
        .enumerate()
        .map(|(i, w)| {
            let gap = windows.get(i + 1).map_or("null".into(), |n| r3(n.start - w.end));
            let retried = match w.retried {
                0 => String::new(),
                n => format!(", \"retried\": {n}"),
            };
            let tokens: Vec<String> = w
                .tokens
                .iter()
                .map(|k| {
                    let (key, text) = piece(&k.piece);
                    format!(
                        "{{\"id\": {}, \"{key}\": {}, \"start\": {}, \"end\": {}}}",
                        k.id,
                        j(&text),
                        r3(k.start as f64 / 1000.0),
                        r3(k.end as f64 / 1000.0)
                    )
                })
                .collect();
            let line = format!(
                "    {{\"start\": {}, \"end\": {}, \"gap\": {}, \"first_word\": {}, \"words\": {}{retried}, \"tokens\": [{}]}}",
                r3(w.start),
                r3(w.end),
                gap,
                first,
                w.words,
                tokens.join(", ")
            );
            first += w.words;
            line
        })
        .collect();
    let chunks = if chunks.is_empty() {
        String::new()
    } else {
        format!(",\n  \"chunks\": [\n{}\n  ]", chunks.join(",\n"))
    };
    format!(
        "{{\n  \"format\": \"piquito/1\",\n  \"engine\": {{\"version\": {}}},\n  \"models\": {{{}}},\n  \"file\": {},\n  \"duration\": {}{asked},\n  \"language\": {lang}{times}{speakers},\n  \"segments\": {},\n  \"captions\": {},\n  \"marks\": {}{chunks}\n}}\n",
        j(&engine),
        models.join(", "),
        j(t.name),
        r3(t.duration),
        json_list(&segs),
        json_list(&cues),
        json_list(&marks),
    )
}

/// A token's piece as the JSON writes it, as piquito-c's json_doc does:
/// ("piece", its text) where its bytes are whole characters of UTF-8, at
/// most 255 of them and none past a NUL; else ("bytes", them in hex, at
/// most 127), a byte of a character that is no text alone.
fn piece(p: &[u8]) -> (&'static str, String) {
    if utf8_whole(p) {
        let p = &p[..p.len().min(255)];
        let p = &p[..p.iter().position(|&b| b == 0).unwrap_or(p.len())];
        ("piece", String::from_utf8_lossy(p).into_owned())
    } else {
        let hex = p.iter().take(127).map(|b| format!("{b:02x}")).collect();
        ("bytes", hex)
    }
}

/// Whether p is whole characters of UTF-8 by their lead and continuation
/// bytes alone, as piquito-c's utf8_whole reads them.
fn utf8_whole(p: &[u8]) -> bool {
    let mut i = 0;
    while i < p.len() {
        let c = p[i];
        let k = match c {
            _ if c < 0x80 => 1,
            _ if c & 0xE0 == 0xC0 => 2,
            _ if c & 0xF0 == 0xE0 => 3,
            _ if c & 0xF8 == 0xF0 => 4,
            _ => return false,
        };
        if k > p.len() - i || p[i + 1..i + k].iter().any(|&b| b & 0xC0 != 0x80) {
            return false;
        }
        i += k;
    }
    true
}

/// A JSON list of items one to a line, indented under its key; a list of
/// nothing is [], as piquito-c writes it.
fn json_list(items: &[String]) -> String {
    if items.is_empty() {
        "[]".into()
    } else {
        format!("[\n{}\n  ]", items.join(",\n"))
    }
}

/// A number to three decimals, written as JavaScript writes it: the
/// shortest digits that read back the same, "60" for 60.0, never "-0"
fn r3(x: f64) -> String {
    let v = (x * 1000.0).round() / 1000.0;
    format!("{}", if v == 0.0 { 0.0 } else { v })
}

/// hh:mm:ss of whole seconds
fn hms(s: f64) -> String {
    let s = s.max(0.0).floor() as u64;
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// hh:mm:ss.cc, the window's own time: hundredths, rounded
fn stamp(s: f64) -> String {
    let cs = (s * 100.0).round().max(0.0) as u64;
    format!("{}.{:02}", hms((cs / 100) as f64), cs % 100)
}

/// hh:mm:ss,mmm or hh:mm:ss.mmm of milliseconds, as SRT and WebVTT write one
fn ms_stamp(ms: i64, sep: char) -> String {
    let ms = ms.max(0);
    format!("{}{sep}{:03}", hms((ms / 1000) as f64), ms % 1000)
}

/// What Markdown would read as markup, as text: a backslash before each of
/// \ ` * _ [ ] < >, and before a heading's #, a list's number and period or
/// its - or + and space at the start
fn md_esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if matches!(c, '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>') {
            out.push('\\');
        }
        out.push(c);
    }
    let digits = out.bytes().take_while(u8::is_ascii_digit).count();
    let marker = out.starts_with('#')
        || (digits > 0 && out.as_bytes().get(digits) == Some(&b'.'))
        || out.starts_with("- ")
        || out.starts_with("+ ");
    if marker {
        out.insert(0, '\\');
    }
    out
}

/// WebVTT reads & < > as markup, so the words' are written as text
fn vtt_text(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Whether a phone's transcript is one its diarizer heard and found no one
/// in, not hidden: the screen has no speakers to show and no switch for
/// them, and the JSON still says who listened ("speakers": []).
#[cfg_attr(
    not(any(target_os = "android", target_os = "ios", test)),
    allow(dead_code)
)]
pub fn no_one_spoke(diarizer: &str, hidden: bool, segments: &[Segment]) -> bool {
    !hidden && !diarizer.is_empty() && segments.iter().all(|s| s.speaker.is_none())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transcribe::Word;

    fn word(text: &str, start: f64, end: f64) -> Word {
        Word {
            start,
            end,
            text: text.into(),
            glued: false,
        }
    }

    fn segment(words: Vec<Word>) -> Segment {
        let text = words
            .iter()
            .map(|w| w.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        Segment {
            start: words[0].start,
            end: words.last().unwrap().end,
            text,
            words,
            speaker: None,
        }
    }

    fn said(speaker: u32, words: Vec<Word>) -> Segment {
        Segment {
            speaker: Some(speaker),
            ..segment(words)
        }
    }

    /// What made a transcript of Parakeet v2's, as piquito-c's --json names
    /// it (libpiquito 798112e, the catalog's files), with the speaker model
    /// where heard.
    fn v2(heard: bool) -> Made {
        Made {
            engine: "1.0.0-rc.1".into(),
            recognizer: Named {
                name: "parakeet-tdt-0.6b-v2".into(),
                id: "c5c98afb3510492a98ca8b9f5a311b65bfecb40857b6fd834df2eb0d872146ba".into(),
                family: "parakeet-tdt".into(),
            },
            diarizer: heard.then(|| Named {
                name: "Nemotron-3-Diarization".into(),
                id: "7c8bfa4864041b5bc689e23fd8278c3982d206ad3ab98c16c52d7e8654deec5e".into(),
                family: "sortformer".into(),
            }),
            asked: Asked {
                language: None,
                style: None,
                max_chunk: 30.72,
                retry: true,
                context_cut: true,
                fast: false,
            },
            times: Times {
                step: 0.08,
                from: Some("recognizer".into()),
            },
        }
    }

    /// v2(true)'s "models", as piquito-c writes them
    const MODELS: &str = r#""models": {"recognizer": {"name": "parakeet-tdt-0.6b-v2", "id": "c5c98afb3510492a98ca8b9f5a311b65bfecb40857b6fd834df2eb0d872146ba", "family": "parakeet-tdt"}, "diarizer": {"name": "Nemotron-3-Diarization", "id": "7c8bfa4864041b5bc689e23fd8278c3982d206ad3ab98c16c52d7e8654deec5e", "family": "sortformer"}}"#;

    /// A held voice's turn that took no number (speaker 0) is Other's in
    /// every format: named at its start as a speaker's is, "speaker": 0 in
    /// the JSON, and last in its speakers with "other": true, whatever the
    /// order the voices were heard in.
    #[test]
    fn other_in_every_format() {
        let segs = vec![
            said(0, vec![word("Stay", 0.5, 0.8), word("tuned.", 0.8, 1.3)]),
            said(1, vec![word("Good", 1.6, 1.9), word("morning.", 1.9, 2.3)]),
            said(0, vec![word("Yes.", 2.6, 3.0)]),
        ];
        let names = vec!["Ada".to_string()];
        let made = v2(true);
        let t = Transcript {
            name: "talk.wav",
            duration: 5.0,
            model: Some("parakeet-tdt-0.6b-v2"),
            segments: &segs,
            names: Some(&names),
            called: &[],
            diarizer: Some("Nemotron-3-Diarization"),
            name_lone: false,
            made: Some(&made),
            marks: &[],
        };
        assert_eq!(
            text(&t, "txt", false).unwrap(),
            "Other: Stay tuned.\n\nAda: Good morning.\n\nOther: Yes.\n"
        );
        assert_eq!(
            text(&t, "md", false).unwrap(),
            "# talk.wav\n\n**Other:** Stay tuned.\n\n**Ada:** Good morning.\n\n**Other:** Yes.\n"
        );
        let vtt = text(&t, "vtt", false).unwrap();
        assert!(vtt.contains("\n<v Other>Other: Stay tuned.\n"), "{vtt}");
        let srt = text(&t, "srt", false).unwrap();
        assert!(srt.contains("\nOther: Yes.\n"), "{srt}");
        let json = text(&t, "json", false).unwrap();
        assert!(
            json.contains(
                "\n  \"speakers\": [\n    {\"id\": 1, \"name\": \"Ada\"},\n    {\"id\": 0, \"name\": \"Other\", \"other\": true}\n  ],\n"
            ),
            "{json}"
        );
        assert!(
            json.contains("\"speaker\": 0, \"text\": \"Stay tuned.\""),
            "{json}"
        );
        assert!(
            json.contains("\"speaker\": 0, \"lines\": [\"Other: Yes.\"]}"),
            "{json}"
        );
    }

    /// A file names its speakers as the window does: what it calls one
    /// without a name, and Other, are the window's words in text, Markdown
    /// and subtitles, a name given stays itself, and a speaker the window
    /// said nothing for is piquito-c's; the JSON is English throughout.
    #[test]
    fn unnamed_speakers_in_the_windows_words() {
        let segs = vec![
            said(0, vec![word("Stay", 0.0, 0.3), word("tuned.", 0.3, 0.4)]),
            said(1, vec![word("Yes.", 0.5, 0.8)]),
            said(2, vec![word("No.", 1.6, 1.9)]),
            said(3, vec![word("Why?", 2.6, 3.0)]),
        ];
        let names = vec![String::new(), "Ada".to_string()];
        let called = called("[\"その他\",\"話者1\",\"話者2\"]");
        let made = v2(true);
        let t = Transcript {
            name: "talk.wav",
            duration: 3.0,
            model: Some("Parakeet TDT 0.6B v2"),
            segments: &segs,
            names: Some(&names),
            called: &called,
            diarizer: Some("Nemotron 3 Diarization"),
            name_lone: false,
            made: Some(&made),
            marks: &[],
        };
        assert_eq!(
            text(&t, "txt", false).unwrap(),
            "その他: Stay tuned.\n\n話者1: Yes.\n\nAda: No.\n\nSpeaker 3: Why?\n"
        );
        let md = text(&t, "md", false).unwrap();
        assert!(md.contains("**話者1:** Yes."), "{md}");
        let srt = text(&t, "srt", false).unwrap();
        assert!(
            srt.contains("\n話者1: Yes.\n") && srt.contains("\nその他: "),
            "{srt}"
        );
        let vtt = text(&t, "vtt", false).unwrap();
        assert!(vtt.contains("<v 話者1>話者1: Yes."), "{vtt}");
        let english = Transcript { called: &[], ..t };
        let json = text(&t, "json", false).unwrap();
        assert_eq!(json, text(&english, "json", false).unwrap());
        assert!(
            json.contains("\"Speaker 1: Yes.\"") && json.contains("\"Other: "),
            "{json}"
        );
        // what cannot be read is no words at all
        assert!(super::called("nonsense").is_empty());
    }

    /// Turns, a one-sentence interruption, and a name given to one speaker
    /// of two, in every format; and the same segments without names, which
    /// have no speakers in any.
    #[test]
    fn speakers_in_every_format() {
        let segs = vec![
            said(1, vec![word("Good", 0.5, 0.8), word("morning.", 0.8, 1.3)]),
            said(1, vec![word("Shall", 1.6, 1.9), word("we?", 1.9, 2.3)]),
            said(2, vec![word("Yes.", 2.6, 3.0)]),
            said(1, vec![word("Then", 3.4, 3.7), word("begin.", 3.7, 4.2)]),
        ];
        let names = vec!["Ada <A>".to_string()];
        let made = v2(true);
        let t = Transcript {
            name: "talk.wav",
            duration: 5.0,
            model: Some("parakeet-tdt-0.6b-v2"),
            segments: &segs,
            names: Some(&names),
            called: &[],
            diarizer: Some("Nemotron-3-Diarization"),
            name_lone: false,
            made: Some(&made),
            marks: &[],
        };
        assert_eq!(
            text(&t, "txt", false).unwrap(),
            "Ada <A>: Good morning.\nShall we?\n\nSpeaker 2: Yes.\n\nAda <A>: Then begin.\n"
        );
        assert_eq!(
            text(&t, "txt", true).unwrap(),
            "00:00:00.50  Ada <A>: Good morning.\n00:00:01.60  Shall we?\n\n00:00:02.60  Speaker 2: Yes.\n\n00:00:03.40  Ada <A>: Then begin.\n"
        );
        assert_eq!(
            text(&t, "md", false).unwrap(),
            "# talk.wav\n\n**Ada \\<A\\>:** Good morning.\n\nShall we?\n\n**Speaker 2:** Yes.\n\n**Ada \\<A\\>:** Then begin.\n"
        );
        // a change of speaker ends a cue, and a turn's first cue names them;
        // the engine cuts the rest where it reads best (here at the pause)
        let c: Vec<(Option<u32>, String)> = cues(&t)
            .unwrap()
            .into_iter()
            .map(|c| (c.speaker, c.text))
            .collect();
        assert_eq!(
            c,
            [
                (Some(1), "Ada <A>: Good morning.".to_string()),
                (Some(1), "Shall we?".to_string()),
                (Some(2), "Speaker 2: Yes.".to_string()),
                (Some(1), "Ada <A>: Then begin.".to_string()),
            ]
        );
        let vtt = text(&t, "vtt", false).unwrap();
        assert!(
            vtt.contains("\n<v Ada &lt;A&gt;>Ada &lt;A&gt;: Good morning."),
            "{vtt}"
        );
        assert!(vtt.contains("\n<v Speaker 2>Speaker 2: Yes.\n"), "{vtt}");
        let srt = text(&t, "srt", false).unwrap();
        assert!(
            srt.contains("\nSpeaker 2: Yes.\n") && !srt.contains("<v"),
            "{srt}"
        );
        let json = text(&t, "json", false).unwrap();
        assert!(json.contains(&format!("\n  {MODELS},\n")), "{json}");
        assert!(
            json.contains(
                "\n  \"speakers\": [\n    {\"id\": 1, \"name\": \"Ada <A>\"},\n    {\"id\": 2, \"name\": \"Speaker 2\"}\n  ],\n"
            ),
            "{json}"
        );
        assert!(
            json.contains(
                "{\"start\": 2.6, \"end\": 3, \"speaker\": 2, \"text\": \"Yes.\", \"words\": [\n"
            ),
            "{json}"
        );
        assert!(
            json.contains("\"speaker\": 2, \"lines\": [\"Speaker 2: Yes.\"]}"),
            "{json}"
        );
        // no names: no speakers anywhere, and no diarizer among the models
        let plain = Transcript { names: None, ..t };
        assert_eq!(
            text(&plain, "txt", false).unwrap(),
            "Good morning.\nShall we?\nYes.\nThen begin.\n"
        );
        for ext in ["srt", "vtt", "json"] {
            let s = text(&plain, ext, false).unwrap();
            assert!(
                !s.contains("Speaker") && !s.contains("speaker") && !s.contains("diarizer"),
                "{ext}: {s}"
            );
        }
    }

    /// One voice: the apps' text and cues name no one, as with speakers off,
    /// and the JSON keeps the speaker; piquito-cli's (name_lone) name it, as
    /// piquito-c's do.
    #[test]
    fn a_lone_voice() {
        let segs = vec![
            said(1, vec![word("Good", 0.5, 0.8), word("morning.", 0.8, 1.3)]),
            said(1, vec![word("Shall", 1.6, 1.9), word("we?", 1.9, 2.3)]),
        ];
        let made = v2(true);
        let t = Transcript {
            name: "talk.wav",
            duration: 3.0,
            model: Some("parakeet-tdt-0.6b-v2"),
            segments: &segs,
            names: Some(&[]),
            called: &[],
            diarizer: Some("Nemotron-3-Diarization"),
            name_lone: false,
            made: Some(&made),
            marks: &[],
        };
        assert_eq!(
            text(&t, "txt", false).unwrap(),
            "Good morning.\nShall we?\n"
        );
        assert!(!text(&t, "srt", false).unwrap().contains("Speaker"));
        let json = text(&t, "json", false).unwrap();
        assert!(
            json.contains("\"speakers\": [\n    {\"id\": 1, \"name\": \"Speaker 1\"}\n  ],"),
            "{json}"
        );
        assert!(
            json.contains("\"speaker\": 1, \"text\": \"Good morning.\""),
            "{json}"
        );
        assert!(
            json.contains("\"speaker\": 1, \"lines\": [\"Good morning.\"]"),
            "{json}"
        );
        let named = Transcript {
            name_lone: true,
            ..t
        };
        assert_eq!(
            text(&named, "txt", false).unwrap(),
            "Speaker 1: Good morning.\nShall we?\n"
        );
        assert!(text(&named, "json", false)
            .unwrap()
            .contains("\"lines\": [\"Speaker 1: Good morning."),);
    }

    /// The whole document, piquito/1, as piquito-c's --json writes it too:
    /// what made it, a mark, and piquito-cli's chunks with their tokens, one
    /// chunk heard again, one token a byte of a character.
    #[test]
    fn the_json_document() {
        let segs = vec![
            said(1, vec![word("Good", 0.5, 0.8), word("morning.", 0.8, 1.3)]),
            said(2, vec![word("Yes.", 2.6, 3.0)]),
        ];
        let made = v2(true);
        let marks = [Mark {
            start: 1.3,
            end: 2.6,
            unheard: 1.04,
            kinds: vec!["gap".into()],
        }];
        let t = Transcript {
            name: "talk.wav",
            duration: 4.0,
            model: Some("parakeet-tdt-0.6b-v2"),
            segments: &segs,
            names: Some(&[]),
            called: &[],
            diarizer: Some("Nemotron-3-Diarization"),
            name_lone: true,
            made: Some(&made),
            marks: &marks,
        };
        let token = |id, piece: &[u8], start, end| crate::transcribe::Token {
            id,
            piece: piece.to_vec(),
            start,
            end,
        };
        let windows = [
            Window {
                start: 0.25,
                end: 2.4,
                words: 2,
                retried: 0,
                tokens: vec![
                    token(1, "▁Good".as_bytes(), 500, 800),
                    token(2, "▁morning".as_bytes(), 800, 1300),
                    token(3, b".", 1300, 1300),
                ],
            },
            Window {
                start: 2.4,
                end: 4.0,
                words: 1,
                retried: 1,
                tokens: vec![token(4, b"\xE3", 2600, 2680), token(5, b"", 2680, 3000)],
            },
        ];
        assert_eq!(text_windows(&t, "json", false, &windows).unwrap(), DOCUMENT);
    }

    const DOCUMENT: &str = r#"{
  "format": "piquito/1",
  "engine": {"version": "1.0.0-rc.1"},
  "models": {"recognizer": {"name": "parakeet-tdt-0.6b-v2", "id": "c5c98afb3510492a98ca8b9f5a311b65bfecb40857b6fd834df2eb0d872146ba", "family": "parakeet-tdt"}, "diarizer": {"name": "Nemotron-3-Diarization", "id": "7c8bfa4864041b5bc689e23fd8278c3982d206ad3ab98c16c52d7e8654deec5e", "family": "sortformer"}},
  "file": "talk.wav",
  "duration": 4,
  "asked": {"language": null, "style": null, "context": null, "max_chunk": 30.72, "retry": true, "context_cut": true, "fast": false},
  "language": "en",
  "times": {"step": 0.08, "from": "recognizer"},
  "speakers": [
    {"id": 1, "name": "Speaker 1"},
    {"id": 2, "name": "Speaker 2"}
  ],
  "segments": [
    {"start": 0.5, "end": 1.3, "speaker": 1, "text": "Good morning.", "words": [
      {"word": "Good", "start": 0.5, "end": 0.8},
      {"word": "morning.", "start": 0.8, "end": 1.3}
    ]},
    {"start": 2.6, "end": 3, "speaker": 2, "text": "Yes.", "words": [
      {"word": "Yes.", "start": 2.6, "end": 3}
    ]}
  ],
  "captions": [
    {"start": 0.5, "end": 1.8, "speaker": 1, "lines": ["Speaker 1: Good morning."]},
    {"start": 2.6, "end": 3.6, "speaker": 2, "lines": ["Speaker 2: Yes."]}
  ],
  "marks": [
    {"start": 1.3, "end": 2.6, "kinds": ["gap"], "unheard": 1.04}
  ],
  "chunks": [
    {"start": 0.25, "end": 2.4, "gap": 0, "first_word": 0, "words": 2, "tokens": [{"id": 1, "piece": "▁Good", "start": 0.5, "end": 0.8}, {"id": 2, "piece": "▁morning", "start": 0.8, "end": 1.3}, {"id": 3, "piece": ".", "start": 1.3, "end": 1.3}]},
    {"start": 2.4, "end": 4, "gap": null, "first_word": 2, "words": 1, "retried": 1, "tokens": [{"id": 4, "bytes": "e3", "start": 2.6, "end": 2.68}, {"id": 5, "piece": "", "start": 2.68, "end": 3}]}
  ]
}
"#;

    /// A transcript kept before what made it was kept: its models by name
    /// alone, and no "asked" or "times", which it cannot know; the marks
    /// none.
    #[test]
    fn kept_before_made() {
        let segs = vec![said(1, vec![word("Yes.", 2.6, 3.0)])];
        let t = Transcript {
            name: "talk.wav",
            duration: 4.0,
            model: Some("parakeet-tdt-0.6b-v2"),
            segments: &segs,
            names: Some(&[]),
            called: &[],
            diarizer: Some("Nemotron-3-Diarization"),
            name_lone: false,
            made: None,
            marks: &[],
        };
        let json = text(&t, "json", false).unwrap();
        let head = format!(
            "{{\n  \"format\": \"piquito/1\",\n  \"engine\": {{\"version\": \"{}\"}},\n  \"models\": {{\"recognizer\": {{\"name\": \"parakeet-tdt-0.6b-v2\"}}, \"diarizer\": {{\"name\": \"Nemotron-3-Diarization\"}}}},\n  \"file\": \"talk.wav\",\n  \"duration\": 4,\n  \"language\": \"en\",\n  \"speakers\": [\n",
            engine::version()
        );
        assert!(json.starts_with(&head), "{json}");
        assert!(json.ends_with("\n  \"marks\": []\n}\n"), "{json}");
    }

    /// A language the model was told is the document's, and its captions',
    /// as piquito-c's --language is, whatever the words would say.
    #[test]
    fn a_language_asked() {
        let segs = vec![segment(vec![
            word("Guten", 0.5, 0.8),
            word("Morgen.", 0.8, 1.3),
        ])];
        let mut made = v2(false);
        made.recognizer.name = "cohere-transcribe-2.0-nano".into();
        made.asked.language = Some("de".into());
        let t = Transcript {
            name: "talk.wav",
            duration: 2.0,
            model: Some("cohere-transcribe-2.0-nano"),
            segments: &segs,
            names: None,
            called: &[],
            diarizer: None,
            name_lone: false,
            made: Some(&made),
            marks: &[],
        };
        let json = text(&t, "json", false).unwrap();
        assert!(
            json.contains("\n  \"asked\": {\"language\": \"de\", \"style\": null, \"context\": null, \"max_chunk\": 30.72, \"retry\": true, \"context_cut\": true, \"fast\": false},\n  \"language\": \"de\",\n"),
            "{json}"
        );
        assert_eq!(language(&t, &[]).as_deref(), Some("de"));
    }

    /// A token's piece as piquito-c writes one: text where its bytes are
    /// whole characters, else them in hex.
    #[test]
    fn pieces() {
        assert_eq!(piece("▁Dublin".as_bytes()), ("piece", "▁Dublin".into()));
        assert_eq!(piece("\u{3042}".as_bytes()), ("piece", "\u{3042}".into()));
        assert_eq!(piece(b"\xE3\x81"), ("bytes", "e381".into()));
        assert_eq!(piece(b"a\xFFb"), ("bytes", "61ff62".into()));
        assert_eq!(piece(b"a\0b"), ("piece", "a".into()));
    }

    #[test]
    fn times_as_the_window_writes_them() {
        assert_eq!(stamp(0.001), "00:00:00.00");
        assert_eq!(stamp(3725.456), "01:02:05.46");
        assert_eq!(stamp(-1.0), "00:00:00.00");
        assert_eq!(ms_stamp(2721, ','), "00:00:02,721");
        assert_eq!(ms_stamp(3_725_046, '.'), "01:02:05.046");
        assert_eq!(r3(60.0), "60");
        assert_eq!(r3(2.7214), "2.721");
        assert_eq!(r3(-0.0001), "0");
    }

    #[test]
    fn markup_written_as_text() {
        assert_eq!(
            md_esc("a *b* [c] <d> e_f `g` h\\i"),
            "a \\*b\\* \\[c\\] \\<d\\> e\\_f \\`g\\` h\\\\i"
        );
        assert_eq!(md_esc("# not a heading"), "\\# not a heading");
        assert_eq!(md_esc("1999. A year"), "\\1999. A year");
        assert_eq!(md_esc("- not a list"), "\\- not a list");
        assert_eq!(md_esc("1999 was a year"), "1999 was a year");
        assert_eq!(vtt_text("a < b & c > d"), "a &lt; b &amp; c &gt; d");
    }

    #[test]
    fn text_and_markdown() {
        let segs = vec![
            segment(vec![word("Hello", 0.0, 0.4), word("there.", 0.4, 0.9)]),
            segment(vec![word("# Two", 61.5, 62.0)]),
        ];
        let t = Transcript {
            name: "a_b.mp3",
            duration: 63.0,
            model: Some("parakeet-tdt-0.6b-v2"),
            segments: &segs,
            names: None,
            called: &[],
            diarizer: None,
            name_lone: false,
            made: None,
            marks: &[],
        };
        assert_eq!(text(&t, "txt", false).unwrap(), "Hello there.\n# Two\n");
        assert_eq!(
            text(&t, "txt", true).unwrap(),
            "00:00:00.00  Hello there.\n00:01:01.50  # Two\n"
        );
        assert_eq!(
            text(&t, "md", true).unwrap(),
            "# a\\_b.mp3\n\n`00:00:00.00` Hello there.\n\n`00:01:01.50` \\# Two\n"
        );
        assert!(text(&t, "doc", false).is_err());
    }

    /// A diarizer that ran over a recording no one said a word in: it is
    /// among the models and its speakers are none, as piquito-c writes them;
    /// hidden (no names), neither is.
    #[test]
    fn no_one_spoke() {
        let made = v2(true);
        let t = Transcript {
            name: "quiet.wav",
            duration: 10.0,
            model: Some("parakeet-tdt-0.6b-v2"),
            segments: &[],
            names: Some(&[]),
            called: &[],
            diarizer: Some("Nemotron-3-Diarization"),
            name_lone: true,
            made: Some(&made),
            marks: &[],
        };
        let json = text(&t, "json", false).unwrap();
        assert!(json.contains(&format!("\n  {MODELS},\n")), "{json}");
        assert!(
            json.contains("\n  \"speakers\": [],\n  \"segments\": [],\n"),
            "{json}"
        );
        assert!(super::no_one_spoke("Nemotron-3-Diarization", false, &[]));
        assert!(
            !super::no_one_spoke("", false, &[])
                && !super::no_one_spoke("Nemotron-3-Diarization", true, &[])
        );
        let hidden = text(&Transcript { names: None, ..t }, "json", false).unwrap();
        assert!(
            !hidden.contains("speakers") && !hidden.contains("diarizer"),
            "{hidden}"
        );
    }
}
