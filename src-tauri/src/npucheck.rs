//! The check a Snapdragon is held to before an NPU graph compiled for
//! another chip of its Hexagon runs there (editions::fit 2: the same
//! Hexagon version, no more VTCM than it has).
//!
//! A graph gives the same transcript to the byte on every chip of its
//! version that runs it well (libpiquito's tools/qnn/CLIMB.md, 2026-12-13:
//! the X Elite's nano and Ultra on an S23 Ultra, the S26's nano on an S26+
//! and its 2B on the X2 Elite), so the check is exact. The graph's
//! transcript of check.wav, libpiquito's tools/qnn/check.wav (a 9.84 s
//! pangram, one chunk to every model), must have the SHA-256
//! that models.json holds for it (Runtime::Qnn's check), which piquito-c
//! gave on the chip the graph was compiled for; the text is piquito-c's
//! plain output, which this app's .txt is byte for byte. A graph that gives
//! another transcript is refused where QNN's refusals are (model::
//! refuse_npu on Windows, Engine.refuse on Android, each editions::refuse),
//! and the CPU's edition runs, as after any refusal. Windows's QNN names
//! no SoC (2147483647), so there every graph is another chip's and checked.
//!
//! A record that the check began is written before the graph is first
//! loaded. A crash or a hang in the load or the check (on Windows, a
//! watchdog's reset of the whole PC) leaves that record, and the next run
//! takes it for a refusal, so a graph that brought the device down is never
//! tried again there. A check that passed lets the graph run here until the
//! app, the driver or the graph changes (Device::here, the graph's
//! SHA-256). A chip of the graph's own (fit 3) is not checked: each was
//! measured where its graph was made.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::editions::{self, Device, Edition, Runtime};
use crate::model::Entry;

/// That a check of an NPU's edition began, or passed, on a device.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Record {
    model: String,
    edition: String,
    /// The SHA-256 of the graph checked.
    encoder: String,
    here: String,
    passed: bool,
}

fn records_in(dir: &Path) -> PathBuf {
    dir.join("checks.json")
}

fn read(dir: &Path) -> Vec<Record> {
    fs::read(records_in(dir))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn write(dir: &Path, r: &[Record]) {
    let _ = fs::create_dir_all(dir);
    if let Ok(b) = serde_json::to_vec_pretty(r) {
        let _ = fs::write(records_in(dir), b);
    }
}

/// What happens before an NPU's edition runs.
#[derive(Debug, PartialEq, Eq)]
pub enum Before {
    /// It runs: a graph for this chip, or one whose check passed here.
    Run,
    /// Its transcript of check.wav must have this SHA-256 first; the record
    /// that the check began is written.
    Check(&'static str),
    /// It may not run here, for this reason, for the caller to refuse.
    Refused(String),
}

/// Why a check that began never ended: the app stopped during it.
pub const STOPPED: &str = "the app stopped while checking the NPU, in a crash or a hang";

/// Why a graph for another chip without a check value doesn't run:
/// models.json gives every QNN edition one (libpiquito's tools/catalog.py),
/// so this is a catalog's mistake.
pub const NO_CHECK: &str = "no check for a graph made for another chip";

/// Whether ed of e is yet to be checked here (d): a graph made for another
/// chip of this Hexagon, with no check that passed here.
pub fn due(dir: &Path, e: &Entry, ed: &Edition, d: &Device) -> bool {
    let Runtime::Qnn { .. } = ed.runtime else {
        return false;
    };
    let Some(enc) = ed.encoder.as_ref() else {
        return false;
    };
    editions::fit(ed, d) == 2
        && !read(dir).iter().any(|x| {
            x.passed
                && x.model == e.name
                && x.edition == ed.id
                && x.encoder == enc.sha256
                && x.here == d.here
        })
}

/// What happens before ed of e runs here (d), in the models folder dir.
pub fn before(dir: &Path, e: &Entry, ed: &Edition, d: &Device) -> Before {
    let Runtime::Qnn { check, .. } = ed.runtime else {
        return Before::Run;
    };
    if editions::fit(ed, d) != 2 {
        return Before::Run;
    }
    let Some(enc) = ed.encoder.as_ref() else {
        return Before::Run;
    };
    let mut r = read(dir);
    let mine = |x: &Record| {
        x.model == e.name && x.edition == ed.id && x.encoder == enc.sha256 && x.here == d.here
    };
    match r.iter().find(|x| mine(x)).map(|x| x.passed) {
        Some(true) => return Before::Run,
        Some(false) => return Before::Refused(STOPPED.into()),
        None => {}
    }
    let Some(sha) = check else {
        return Before::Refused(NO_CHECK.into());
    };
    r.retain(|x| !(x.model == e.name && x.edition == ed.id));
    r.push(Record {
        model: e.name.into(),
        edition: ed.id.into(),
        encoder: enc.sha256.into(),
        here: d.here.clone(),
        passed: false,
    });
    write(dir, &r);
    Before::Check(sha)
}

/// A check of ed of e here (d) that passed: it runs here from now on. One
/// that failed is a refusal (editions::refuse), which takes its record away.
pub fn passed(dir: &Path, e: &Entry, ed: &Edition, d: &Device) {
    let mut r = read(dir);
    for x in r.iter_mut() {
        if x.model == e.name && x.edition == ed.id && x.here == d.here {
            x.passed = true;
        }
    }
    write(dir, &r);
}

/// The records of model's edition (every edition where None) gone: refused
/// or deleted (editions::refuse, editions::forget).
pub fn clear(dir: &Path, model: &str, edition: Option<&str>) {
    let mut r = read(dir);
    let n = r.len();
    r.retain(|x| !(x.model == model && edition.is_none_or(|ed| x.edition == ed)));
    if r.len() != n {
        write(dir, &r);
    }
}

/// check.wav as LSC1 (lsc.rs), built into the apps that run QNN graphs:
/// 16-bit samples kept losslessly, which read back as the WAV's do, each
/// over 32768 (the_clip_is_check_wav). Made by make_the_clip.
#[cfg(any(target_os = "android", all(windows, target_arch = "aarch64"), test))]
static CLIP: &[u8] = include_bytes!("check.lsc");

/// The SHA-256, in hex, of asr's transcript of check.wav as piquito-c
/// prints it, a sentence a line: format.rs's .txt.
#[cfg(any(target_os = "android", all(windows, target_arch = "aarch64"), test))]
pub fn heard(model: &crate::engine::Model, asr: &mut crate::engine::Asr) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let x = match crate::lsc::read_held(CLIP) {
        Some((rate, x)) if rate as usize == crate::decode::RATE => x,
        _ => return Err("the NPU's check clip doesn't read".into()),
    };
    // piquito-c's defaults: no language told (each run sets its own again)
    asr.set_ask(model, None, false);
    let (segments, _) = crate::transcribe::run(model, asr, &x, None, |_, _| {}, || false)?;
    let name = model.name();
    let t = crate::format::Transcript {
        name: "check.wav",
        duration: x.len() as f64 / crate::decode::RATE as f64,
        model: Some(name.as_str()),
        segments: &segments,
        names: None,
        called: &[],
        diarizer: None,
        name_lone: true,
        made: None,
        marks: &[],
    };
    let text = crate::format::text(&t, "txt", false)?;
    Ok(Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

/// The check, of a graph the caller has given asr (Asr::use_qnn): Ok where
/// its transcript of check.wav has the SHA-256 sha, else why.
#[cfg(any(target_os = "android", all(windows, target_arch = "aarch64"), test))]
pub fn run(
    model: &crate::engine::Model,
    asr: &mut crate::engine::Asr,
    sha: &str,
) -> Result<(), String> {
    let got = heard(model, asr)?;
    if got == sha {
        Ok(())
    } else {
        Err(format!(
            "the NPU's check gave another transcript ({} where its graph gives {})",
            &got[..12],
            &sha[..sha.len().min(12)]
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::CATALOG;

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("npucheck-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// A QNN edition of a catalog model, with the check given (the catalog's
    /// own where None), and a device of its Hexagon whose chip is another
    /// (fit 2) and one of its own (fit 3).
    fn graph(given: Option<&'static str>) -> (&'static Entry, &'static Edition, Device, Device) {
        for e in CATALOG {
            for ed in e.editions {
                if let Runtime::Qnn {
                    chip,
                    systems,
                    check,
                } = ed.runtime
                {
                    let mut ed = *ed;
                    ed.runtime = Runtime::Qnn {
                        chip,
                        systems,
                        check: given.or(check),
                    };
                    let ed: &'static Edition = Box::leak(Box::new(ed));
                    let n: Vec<&str> = chip.split(',').collect();
                    let other = format!("12345,{},{},{},{}", n[1], n[2], n[3], n[4]);
                    let device = |qnn: String| Device {
                        system: systems[0].into(),
                        os: (36, 0),
                        qnn: Some(qnn),
                        here: format!("{} test", systems[0]),
                        cores: 0,
                        arm: true,
                        gpu: false,
                        gpu_first: false,
                        memory: 0,
                        probed: Vec::new(),
                    };
                    return (e, ed, device(other), device(chip.to_string()));
                }
            }
        }
        panic!("no QNN edition in the catalog");
    }

    /// Another chip of the Hexagon is checked once; its own chip never;
    /// a check that passed lets it run; a check that began and never ended
    /// is a refusal at the next run, as is one that failed.
    #[test]
    fn a_check_begun_then_passed_failed_or_left() {
        const SHA: &str = "86eeaf1816d3a0185c0ea6467cff0c1fd1dfd9918043a2b1dc3c9cf0dd7121ba";
        let (e, ed, other, own) = graph(Some(SHA));
        assert_eq!(editions::fit(ed, &other), 2);
        assert_eq!(before(&dir("own"), e, ed, &own), Before::Run);

        let d = dir("passed");
        assert!(due(&d, e, ed, &other));
        assert!(!due(&d, e, ed, &own));
        assert_eq!(before(&d, e, ed, &other), Before::Check(SHA));
        assert!(due(&d, e, ed, &other));
        passed(&d, e, ed, &other);
        assert!(!due(&d, e, ed, &other));
        assert_eq!(before(&d, e, ed, &other), Before::Run);

        let d = dir("left");
        assert!(matches!(before(&d, e, ed, &other), Before::Check(_)));
        // the app stopped here; the next run, whose caller refuses it
        assert_eq!(before(&d, e, ed, &other), Before::Refused(STOPPED.into()));
        editions::refuse(&d, e, ed, &other, STOPPED);
        assert!(read(&d).is_empty());

        // a check that failed, refused as QNN's refusals are (a refusal is
        // recorded only of a graph installed, which this test has not)
        let d = dir("failed");
        assert!(matches!(before(&d, e, ed, &other), Before::Check(_)));
        editions::refuse(&d, e, ed, &other, "another transcript");
        assert!(read(&d).is_empty());
        // and a model deleted takes its records with it
        let d = dir("forgot");
        assert!(matches!(before(&d, e, ed, &other), Before::Check(_)));
        passed(&d, e, ed, &other);
        editions::forget(&d, e);
        assert!(read(&d).is_empty());
    }

    /// Every QNN edition in the catalog has its check, or another chip of
    /// its Hexagon refuses it.
    #[test]
    fn a_graph_without_a_check_is_refused_on_another_chip() {
        let (e, ed, other, _) = graph(None);
        let Runtime::Qnn { check, .. } = ed.runtime else {
            unreachable!()
        };
        let want = match check {
            Some(sha) => Before::Check(sha),
            None => Before::Refused(NO_CHECK.into()),
        };
        assert_eq!(before(&dir("catalog"), e, ed, &other), want);
    }

    /// check.wav heard by nano on this computer's CPU gives the SHA-256
    /// piquito-c gives (libpiquito's tools/qnn/CLIMB.md, check.wav): the
    /// app's text and piquito-c's are the same bytes. PIQUITO_NANO names
    /// nano's whole .pkf.
    #[test]
    #[ignore]
    fn check_wav_on_the_cpu_is_piquito_c_s() {
        let m = PathBuf::from(std::env::var_os("PIQUITO_NANO").expect("PIQUITO_NANO"));
        let model = crate::engine::Model::load(&m).unwrap();
        let mut asr = crate::engine::Asr::new(&model, 0).unwrap();
        let got = heard(&model, &mut asr).unwrap();
        assert!(got.starts_with("86eeaf1816d3"), "{got}");
    }

    fn check_wav() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../vendor/piquito/tools/qnn/check.wav")
    }

    /// The clip built in reads as libpiquito's check.wav reads, to the bit.
    #[test]
    fn the_clip_is_check_wav() {
        let (rate, x) = crate::lsc::read_held(CLIP).unwrap();
        let wav = crate::decode::decode(&check_wav()).unwrap();
        assert_eq!(rate as usize, crate::decode::RATE);
        assert_eq!(x.len(), wav.len());
        assert!(x.iter().zip(&wav).all(|(a, b)| a.to_bits() == b.to_bits()));
    }

    /// src/check.lsc from libpiquito's check.wav as vendored: run it after
    /// vendoring a libpiquito whose check.wav changed.
    #[test]
    #[ignore]
    fn make_the_clip() {
        let x = crate::decode::decode(&check_wav()).unwrap();
        let mut f =
            fs::File::create(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/check.lsc")).unwrap();
        crate::lsc::write(&mut f, crate::decode::RATE as u32, &x).unwrap();
    }
}
