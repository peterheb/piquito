//! The audio as the window draws and plays it: the outline of its loudness
//! for the waveform, and a 16-bit WAV of exactly the samples the engine heard,
//! so that a transcript plays back in step with its timestamps whatever the
//! original's format, and whether or not the webview can play it. The
//! desktop keeps each transcript's audio as LSC1 (audiocache.rs, main.rs's
//! heard_dir) and makes the WAV when it is played: a run's, or an opened
//! transcript's, let go at the next start.

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};

/// Slices in a waveform's outline: more than any window draws bars, so the
/// window takes the loudest of the slices under each bar. At 3 px a bar
/// (ui/app.js), 2400 fill a strip 7200 px wide.
pub const PEAKS: usize = 2400;

/// Most the cache keeps of the recent list's audio, its oldest let go
/// first: 16 kHz 16-bit audio is 115 MB an hour, so 18 hours of it. A
/// phone's 512 MB is four and a half: its storage holds its photos too,
/// and Android may empty the cache when it runs short.
#[cfg(not(target_os = "android"))]
const CACHE_BYTES: u64 = 2 << 30;
#[cfg(target_os = "android")]
const CACHE_BYTES: u64 = 512 << 20;

/// The loudness of x in n even slices: each slice's RMS in dB, over the 48
/// dB below the loudest slice, as 0 to 255. Decibels, not amplitude, so
/// that quiet speech still shows beside loud.
pub fn peaks(x: &[f32], n: usize) -> Vec<u8> {
    if x.is_empty() {
        return vec![0; n];
    }
    let db: Vec<f64> = (0..n)
        .map(|i| {
            let a = i * x.len() / n;
            let b = ((i + 1) * x.len() / n).max(a + 1);
            let sum: f64 = x[a..b].iter().map(|&v| v as f64 * v as f64).sum();
            10.0 * (sum / (b - a) as f64 + 1e-12).log10()
        })
        .collect();
    let top = db.iter().cloned().fold(f64::MIN, f64::max);
    db.iter()
        .map(|&d| (((d - (top - 48.0)) / 48.0).clamp(0.0, 1.0) * 255.0).round() as u8)
        .collect()
}

/// peaks() of a recording still being read (LIB-8), for the waveform while
/// it is: n slices of its estimated length, each one's RMS once the decoder
/// has passed it, the ones still to come silent. peaks() of the whole
/// recording replaces it at the end, the length then known.
pub struct Rising {
    len: usize,
    sums: Vec<f64>,
    at: usize,
}

impl Rising {
    pub fn new(len: usize, n: usize) -> Rising {
        Rising {
            len: len.max(1),
            sums: vec![0.0; n],
            at: 0,
        }
    }

    /// The decoder's next samples.
    pub fn add(&mut self, x: &[f32]) {
        let n = self.sums.len();
        for &v in x {
            let i = (self.at * n / self.len).min(n - 1);
            self.sums[i] += v as f64 * v as f64;
            self.at += 1;
        }
    }

    /// The samples added so far.
    pub fn seen(&self) -> usize {
        self.at
    }

    /// As peaks() gives them, over the slices the decoder has reached.
    pub fn peaks(&self) -> Vec<u8> {
        let n = self.sums.len();
        let reached = (self.at * n / self.len).min(n);
        let db: Vec<f64> = (0..reached)
            .map(|i| {
                let a = i * self.len / n;
                let b = ((i + 1) * self.len / n).max(a + 1);
                10.0 * (self.sums[i] / (b - a) as f64 + 1e-12).log10()
            })
            .collect();
        let top = db.iter().cloned().fold(f64::MIN, f64::max);
        let mut out: Vec<u8> = db
            .iter()
            .map(|&d| (((d - (top - 48.0)) / 48.0).clamp(0.0, 1.0) * 255.0).round() as u8)
            .collect();
        out.resize(n, 0);
        out
    }
}

/// Where the cache keeps a transcript's audio.
pub fn wav_in(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.wav"))
}

/// x, 16 kHz mono, as a 16-bit WAV at dir/id.wav, written under another name
/// and renamed into place, so that a half-written file is never played.
pub fn save(dir: &Path, id: &str, x: &[f32], rate: u32) -> io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let dst = wav_in(dir, id);
    let tmp = dir.join(format!("{id}.wav.part"));
    let mut w = BufWriter::new(File::create(&tmp)?);
    let data = (x.len() * 2) as u32;
    w.write_all(b"RIFF")?;
    w.write_all(&(36 + data).to_le_bytes())?;
    w.write_all(b"WAVEfmt ")?;
    w.write_all(&16u32.to_le_bytes())?;
    w.write_all(&1u16.to_le_bytes())?; // PCM
    w.write_all(&1u16.to_le_bytes())?; // one channel
    w.write_all(&rate.to_le_bytes())?;
    w.write_all(&(rate * 2).to_le_bytes())?;
    w.write_all(&2u16.to_le_bytes())?;
    w.write_all(&16u16.to_le_bytes())?;
    w.write_all(b"data")?;
    w.write_all(&data.to_le_bytes())?;
    let mut buf = Vec::with_capacity(1 << 16);
    for chunk in x.chunks(1 << 15) {
        buf.clear();
        for &v in chunk {
            // a 16-bit sample over 32768, as every reader here takes it
            // (the engine's WAV reader, lsc.rs), so that kept audio comes back
            // to the same samples
            let k = (v * 32768.0).round().clamp(-32768.0, 32767.0) as i16;
            buf.extend_from_slice(&k.to_le_bytes());
        }
        w.write_all(&buf)?;
    }
    w.into_inner().map_err(|e| e.into_error())?.sync_all()?;
    fs::rename(&tmp, &dst)?;
    Ok(dst)
}

/// A WAV that save wrote, back as its samples: 16-bit, one channel, its
/// header save's 44 bytes. None for any other file.
pub fn load(p: &Path) -> Option<Vec<f32>> {
    let b = fs::read(p).ok()?;
    if b.len() < 44 || &b[..4] != b"RIFF" || &b[8..16] != b"WAVEfmt " || &b[36..40] != b"data" {
        return None;
    }
    if b[20..24] != [1, 0, 1, 0] || b[34..36] != [16, 0] {
        return None;
    }
    Some(
        b[44..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| i16::from_le_bytes(*c) as f32 / 32768.0)
            .collect(),
    )
}

/// Each WAV in dir of a transcript in `keep` kept as LSC1 in heard
/// (audiocache), made from src(id), unless it is there already; then the
/// WAV let go, but those of the ids in `handed`, which the window has and
/// may be playing: it is looked at and let go under that lock, which whoever
/// hands the window a WAV holds as it adds the id and looks for the file.
/// A WAV that doesn't read, or whose LSC1 can't be written, stays.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn to_kept(
    dir: &Path,
    heard: &Path,
    keep: &[String],
    src: impl Fn(&str) -> crate::audiocache::Source,
    handed: &std::sync::Mutex<Vec<String>>,
) {
    for id in keep {
        let wav = wav_in(dir, id);
        if !wav.is_file() {
            continue;
        }
        if !crate::audiocache::has(heard, id) {
            let Ok(x) = crate::decode::decode(&wav) else {
                continue;
            };
            if crate::audiocache::save(heard, id, &src(id), &x).is_err() {
                continue;
            }
        }
        let h = handed.lock().unwrap();
        if !h.iter().any(|h| h == id) {
            let _ = fs::remove_file(&wav);
        }
    }
}

/// At the start of a run: let go of the audio no transcript in `keep` (the
/// recent list, newest first) needs, then cap the rest.
pub fn prune(dir: &Path, keep: &[String]) {
    let Ok(list) = fs::read_dir(dir) else { return };
    let wanted: HashSet<&str> = keep.iter().map(|s| s.as_str()).collect();
    for f in list.flatten() {
        let name = f.file_name().to_string_lossy().into_owned();
        let id = name.strip_suffix(".wav").unwrap_or("");
        if !wanted.contains(id) {
            let _ = fs::remove_file(f.path());
        }
    }
    cap(dir, keep);
}

/// Let go of the oldest transcripts' audio in `keep` while the cache holds
/// more than CACHE_BYTES of it; this run's other audio stays till the next.
/// A transcript whose audio is gone plays again once its original is read
/// again.
pub fn cap(dir: &Path, keep: &[String]) {
    let mut total = 0u64;
    for id in keep {
        let p = wav_in(dir, id);
        let Ok(m) = fs::metadata(&p) else { continue };
        total += m.len();
        if total > CACHE_BYTES {
            let _ = fs::remove_file(p);
        }
    }
}

#[cfg(all(test, not(any(target_os = "android", target_os = "ios"))))]
mod kept_tests {
    use super::*;
    use crate::audiocache;

    #[test]
    fn wavs_become_lsc1_and_come_back_the_same() {
        let d = std::env::temp_dir().join(format!("pkapp-to-kept-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let heard = d.join("heard");
        let x: Vec<f32> = (0..48_000)
            .map(|i| ((i as f32) * 0.01).sin() * 0.5)
            .collect();
        for id in ["a", "b", "playing", "gone"] {
            save(&d, id, &x, 16_000).unwrap();
        }
        let wav_a = crate::decode::decode(&wav_in(&d, "a")).unwrap();
        let src = |id: &str| audiocache::Source {
            what: format!("/music/{id}.mp3"),
            size: 1,
            modified: 2,
        };
        let handed = std::sync::Mutex::new(vec!["playing".to_string()]);
        let keep: Vec<String> = ["a", "b", "playing"].map(String::from).to_vec();
        to_kept(&d, &heard, &keep, src, &handed);
        // kept, the WAVs gone but the one playing and the one not asked about
        for id in ["a", "b", "playing"] {
            assert!(audiocache::has(&heard, id), "{id}");
        }
        assert!(!wav_in(&d, "a").exists() && !wav_in(&d, "b").exists());
        assert!(wav_in(&d, "playing").exists() && wav_in(&d, "gone").exists());
        // made again from LSC1, the WAV's samples, bit for bit
        let y = audiocache::load_any(&heard, "a").unwrap();
        assert_eq!(wav_a.len(), y.len());
        assert!(wav_a
            .iter()
            .zip(&y)
            .all(|(a, b)| a.to_bits() == b.to_bits()));
        save(&d, "a", &y, 16_000).unwrap();
        let again = crate::decode::decode(&wav_in(&d, "a")).unwrap();
        assert!(again
            .iter()
            .zip(&y)
            .all(|(a, b)| a.to_bits() == b.to_bits()));
        // a second start: nothing to convert, the WAV made since let go
        to_kept(&d, &heard, &keep, src, &std::sync::Mutex::new(Vec::new()));
        assert!(!wav_in(&d, "a").exists() && !wav_in(&d, "playing").exists());
        let _ = fs::remove_dir_all(&d);
    }

    /// PK_AUDIO_COPY=dir: 0.9.8's WAVs there converted, timed (cargo test
    /// --release kept_tests::a_copy -- --ignored --nocapture).
    #[test]
    #[ignore]
    fn a_copy() {
        let d = PathBuf::from(std::env::var("PK_AUDIO_COPY").unwrap());
        let keep: Vec<String> = fs::read_dir(&d)
            .unwrap()
            .flatten()
            .filter_map(|f| {
                f.file_name()
                    .to_str()?
                    .strip_suffix(".wav")
                    .map(String::from)
            })
            .collect();
        let before: u64 = keep
            .iter()
            .map(|id| fs::metadata(wav_in(&d, id)).unwrap().len())
            .sum();
        let heard = d.join("heard");
        let long = keep
            .iter()
            .max_by_key(|id| fs::metadata(wav_in(&d, id)).map(|m| m.len()).unwrap_or(0))
            .unwrap()
            .clone();
        let t = std::time::Instant::now();
        let src = |id: &str| audiocache::Source {
            what: id.into(),
            size: 0,
            modified: 0,
        };
        to_kept(&d, &heard, &keep, src, &std::sync::Mutex::new(Vec::new()));
        let after: u64 = fs::read_dir(&heard)
            .unwrap()
            .flatten()
            .map(|f| f.metadata().unwrap().len())
            .sum();
        println!(
            "{} WAVs, {:.0} MB ({:.1} h) -> {:.0} MB LSC1 ({:.1}%), {:.1} s",
            keep.len(),
            before as f64 / 1e6,
            before as f64 / 32000.0 / 3600.0,
            after as f64 / 1e6,
            100.0 * after as f64 / before as f64,
            t.elapsed().as_secs_f64()
        );
        assert!(keep
            .iter()
            .all(|id| audiocache::load_any(&heard, id).is_some()));
        // the longest, opened: its WAV made from LSC1 (main.rs, wav_from_kept)
        let t = std::time::Instant::now();
        let x = audiocache::load_any(&heard, &long).unwrap();
        let read = t.elapsed().as_secs_f64();
        save(&d, &long, &x, 16_000).unwrap();
        println!(
            "opening {long}, {:.1} min: LSC1 read {:.2} s, WAV written {:.2} s",
            x.len() as f64 / 16_000.0 / 60.0,
            read,
            t.elapsed().as_secs_f64() - read
        );
    }
}
