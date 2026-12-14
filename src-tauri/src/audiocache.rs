//! A transcript's recording as the engine heard it, 16 kHz mono, kept in the
//! cache so that finding its speakers again, or transcribing it again, reads
//! it back instead of decoding the original once more: Android's decoder
//! took 20 to 32 s over a 39-minute podcast on a Galaxy S25 Ultra (0.9.8
//! vc7, android-9950x, 2026-11-19).
//!
//! Each entry is an LSC1 file (lsc.rs, the lossless snippet codec; PKT-50):
//! a recording whose samples were 16-bit, as one at 16 kHz is, comes back
//! with the decoder's own f32 bits, so a transcript from it is the one a
//! fresh decode gives; one that was resampled comes back rounded to 16 bits.
//! An entry's name carries a hash of the recording it came from - where it
//! was, its size and its modification time - so a recording that has
//! changed since misses, and its old entry is let go.

use std::fs::{self, File};
use std::io::{self, BufWriter};
use std::path::{Path, PathBuf};

/// Most the cache keeps, its oldest transcripts' let go first: LSC1 at 16 kHz
/// holds 1,115 to 1,865 minutes a GiB of speech (PKT-50, ~/pktito-lsc), so 18
/// to 31 hours on a phone, where f32 held four and a half; a phone's storage
/// holds its photos too, and Android may empty the cache when it runs short.
/// A computer's 2 GiB, 37 to 62 hours of speech, where its 16-bit WAVs held
/// 18; music takes more (the M4 Pro's 0.9.8 cache, much of it songs, came
/// to 58% of its WAVs' bytes, so about 31 hours).
#[cfg(any(target_os = "android", target_os = "ios"))]
const CACHE_BYTES: u64 = 1 << 30;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
const CACHE_BYTES: u64 = 2 << 30;

/// An entry's ending. The format's own version is in the file (LSC1).
const EXT: &str = "lsnip";

/// The recording an entry was made from: where it was (a path, or the
/// content URI Android named it by), its size in bytes, and its modification
/// time as the caller reads it (any unit, so long as it is always the same).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub what: String,
    pub size: u64,
    pub modified: i64,
}

impl Source {
    /// FNV-1a over where, size and time: a recording that changed is another
    /// entry's name.
    fn key(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        let bytes = self.what.as_bytes().iter().chain(&[0]).copied();
        for b in bytes
            .chain(self.size.to_le_bytes())
            .chain(self.modified.to_le_bytes())
        {
            h = (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
        }
        h
    }
}

/// Where the cache keeps transcript id's samples made from src.
pub fn path_in(dir: &Path, id: &str, src: &Source) -> PathBuf {
    dir.join(format!("{id}-{:016x}.{EXT}", src.key()))
}

/// The transcript an entry's file name is for; None for a name the cache did
/// not give (a half-written entry, the f32 entries of 0.9.8).
fn id_of(name: &str) -> Option<&str> {
    let (id, key) = name
        .strip_suffix(EXT)?
        .strip_suffix('.')?
        .rsplit_once('-')?;
    (key.len() == 16 && key.bytes().all(|b| b.is_ascii_hexdigit())).then_some(id)
}

/// The samples kept for transcript id, if they were made from `src` as it is
/// now and read whole, every CRC checked; None otherwise, and an entry that
/// does not read is let go: the recording is decoded again.
pub fn load(dir: &Path, id: &str, src: &Source) -> Option<Vec<f32>> {
    let p = path_in(dir, id, src);
    let f = File::open(&p).ok()?;
    let len = f.metadata().ok()?.len();
    match crate::lsc::read(&f, len) {
        Some((rate, x)) if rate == crate::decode::RATE as u32 => Some(x),
        _ => {
            drop(f);
            let _ = fs::remove_file(&p);
            None
        }
    }
}

/// The samples kept for transcript id whatever its recording has become
/// since: the window's player plays what the transcript was made from (the
/// desktop's audio cache, main.rs). None where there are none that read.
pub fn load_any(dir: &Path, id: &str) -> Option<Vec<f32>> {
    entries(dir)
        .into_iter()
        .filter(|e| id_of(&e.0) == Some(id))
        .find_map(|(_, p)| {
            let f = File::open(&p).ok()?;
            let len = f.metadata().ok()?.len();
            crate::lsc::read(&f, len)
                .filter(|(rate, _)| *rate == crate::decode::RATE as u32)
                .map(|(_, x)| x)
        })
}

/// Whether transcript id has samples kept, as they are named; load_any
/// says whether they read.
pub fn has(dir: &Path, id: &str) -> bool {
    entries(dir).iter().any(|e| id_of(&e.0) == Some(id))
}

/// x, transcript id's samples, made from src: written under another name and
/// renamed into place, so that a crash part way leaves no entry, only a
/// .part that the next prune lets go; then the id's entries for the
/// recording as it was before are let go. Only a recording read to its end
/// is saved, never one a Stop or a failure cut short.
pub fn save(dir: &Path, id: &str, src: &Source, x: &[f32]) -> io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let dst = path_in(dir, id, src);
    let tmp = dst.with_extension(format!("{EXT}.part"));
    let mut w = BufWriter::with_capacity(1 << 17, File::create(&tmp)?);
    crate::lsc::write(&mut w, crate::decode::RATE as u32, x)?;
    w.into_inner().map_err(|e| e.into_error())?.sync_all()?;
    fs::rename(&tmp, &dst)?;
    let name = dst.file_name();
    for f in entries(dir) {
        if id_of(&f.0) == Some(id) && Some(f.0.as_ref()) != name {
            let _ = fs::remove_file(&f.1);
        }
    }
    Ok(dst)
}

/// The cache's files, named and where.
fn entries(dir: &Path) -> Vec<(String, PathBuf)> {
    let Ok(list) = fs::read_dir(dir) else {
        return Vec::new();
    };
    list.flatten()
        .filter(|f| f.file_type().is_ok_and(|t| t.is_file()))
        .map(|f| (f.file_name().to_string_lossy().into_owned(), f.path()))
        .collect()
}

/// Gives transcript `to` the samples kept for transcript `from`, where `to`
/// has none: a new transcript of the same recording takes the old one's
/// place on the recent list (recent.rs, add). Whether they are still the
/// recording's, load says, by the name's hash.
pub fn adopt(dir: &Path, from: &str, to: &str) {
    let list = entries(dir);
    if from == to || list.iter().any(|e| id_of(&e.0) == Some(to)) {
        return;
    }
    for (name, p) in list {
        if id_of(&name) == Some(from) {
            let key = &name[from.len()..];
            let _ = fs::rename(&p, dir.join(format!("{to}{key}")));
        }
    }
}

/// Lets go of transcript id's samples: the transcript is deleted.
pub fn remove(dir: &Path, id: &str) {
    for (name, p) in entries(dir) {
        if id_of(&name) == Some(id) {
            let _ = fs::remove_file(p);
        }
    }
}

/// At the start of a run: let go of the samples of every transcript not in
/// `keep` (the recent list, newest first), of any half-written entry and of
/// any file the cache did not name (0.9.8's f32 entries, decoded again when
/// asked for), then of the oldest kept ones while the cache holds more than
/// CACHE_BYTES.
pub fn prune(dir: &Path, keep: &[String]) {
    prune_to(dir, keep, CACHE_BYTES)
}

fn prune_to(dir: &Path, keep: &[String], most: u64) {
    let mut kept: Vec<(usize, u64, PathBuf)> = Vec::new();
    for (name, p) in entries(dir) {
        match id_of(&name).and_then(|id| keep.iter().position(|k| k == id)) {
            Some(i) => {
                let len = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                kept.push((i, len, p));
            }
            _ => {
                let _ = fs::remove_file(p);
            }
        }
    }
    kept.sort_by_key(|k| k.0);
    let mut total = 0u64;
    for (_, len, p) in kept {
        total += len;
        if total > most {
            let _ = fs::remove_file(p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("pkapp-audiocache-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn src() -> Source {
        Source {
            what: "content://media/external/audio/media/1000045337".into(),
            size: 29_910_000,
            modified: 1_763_500_000_123,
        }
    }

    /// A recording that was 16-bit, as decoded: each sample over 32768.
    fn signal() -> Vec<f32> {
        (0..100_003)
            .map(|i| (((i as f32) * 0.001).sin() * 23_000.0).round() / 32768.0 + 0.0)
            .collect()
    }

    #[test]
    fn round_trip_is_exact() {
        let d = dir("exact");
        let x = signal();
        let p = save(&d, "t1", &src(), &x).unwrap();
        let y = load(&d, "t1", &src()).unwrap();
        assert_eq!(x.len(), y.len());
        assert!(x.iter().zip(&y).all(|(a, b)| a.to_bits() == b.to_bits()));
        assert_eq!(&fs::read(&p).unwrap()[..4], b"LSC1");
        assert_eq!(entries(&d).len(), 1, "no .part left");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn resampled_audio_comes_back_rounded() {
        let d = dir("rounded");
        let x: Vec<f32> = (0..50_000)
            .map(|i| ((i as f32) * 0.002).sin() * 0.6)
            .collect();
        save(&d, "t1", &src(), &x).unwrap();
        let y = load(&d, "t1", &src()).unwrap();
        assert!(x
            .iter()
            .zip(&y)
            .all(|(a, b)| (a - b).abs() <= 0.5 / 32768.0 + 1e-9));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_changed_recording_misses() {
        let d = dir("changed");
        save(&d, "t1", &src(), &signal()).unwrap();
        for other in [
            Source {
                size: src().size + 1,
                ..src()
            },
            Source {
                modified: src().modified + 1,
                ..src()
            },
            Source {
                what: "content://other".into(),
                ..src()
            },
        ] {
            assert!(load(&d, "t1", &other).is_none());
            // saved again as the recording is now, the old entry goes
            save(&d, "t1", &other, &signal()).unwrap();
            assert!(!path_in(&d, "t1", &src()).exists());
            assert!(load(&d, "t1", &other).is_some());
            save(&d, "t1", &src(), &signal()).unwrap();
        }
        assert!(load(&d, "t1", &src()).is_some());
        assert!(load(&d, "t2", &src()).is_none());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_cut_entry_misses_and_goes() {
        let d = dir("cut");
        let p = save(&d, "t1", &src(), &signal()).unwrap();
        let len = fs::metadata(&p).unwrap().len();
        let f = fs::OpenOptions::new().write(true).open(&p).unwrap();
        f.set_len(len - 4).unwrap();
        drop(f);
        assert!(load(&d, "t1", &src()).is_none());
        assert!(!p.exists());
        fs::write(&p, b"LSC1").unwrap();
        assert!(load(&d, "t1", &src()).is_none());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn prune_keeps_the_newest_under_the_cap() {
        let d = dir("prune");
        let x: Vec<f32> = (0..20_000)
            .map(|i| ((i * 7919) % 4001) as f32 / 32768.0)
            .collect();
        for id in ["a", "b", "c", "gone"] {
            save(&d, id, &src(), &x).unwrap();
        }
        fs::write(d.join("a-0123456789abcdef.lsnip.part"), b"half").unwrap();
        fs::write(d.join("a.f32"), b"0.9.8's").unwrap();
        let one = fs::metadata(path_in(&d, "a", &src())).unwrap().len();
        // newest first: a, b, c; room for two
        prune_to(&d, &["a".into(), "b".into(), "c".into()], 2 * one);
        let left: Vec<String> = entries(&d).into_iter().map(|e| e.0).collect();
        assert_eq!(left.len(), 2, "{left:?}");
        assert!(path_in(&d, "a", &src()).exists() && path_in(&d, "b", &src()).exists());
        remove(&d, "a");
        assert!(!path_in(&d, "a", &src()).exists());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_new_transcript_adopts_the_old_ones_samples() {
        let d = dir("adopt");
        save(&d, "old", &src(), &signal()).unwrap();
        assert!(has(&d, "old") && load_any(&d, "old").is_some());
        adopt(&d, "old", "new");
        assert!(load(&d, "old", &src()).is_none());
        assert_eq!(load(&d, "new", &src()).unwrap().len(), signal().len());
        // not over samples of its own
        save(&d, "other", &src(), &[0.5]).unwrap();
        adopt(&d, "other", "new");
        assert_eq!(load(&d, "new", &src()).unwrap().len(), signal().len());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn ids_with_dashes_are_named_back() {
        assert_eq!(id_of("r-1-2-0123456789abcdef.lsnip"), Some("r-1-2"));
        assert_eq!(id_of("r-0123456789abcdef.lsnip.part"), None);
        assert_eq!(id_of("r.f32"), None);
    }
}
