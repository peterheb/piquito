//! A model's download as the window runs it: on a thread of its own, saying
//! how it goes as it goes, trying again by itself while the network is away
//! (2 s after it went, then twice as long each time, 30 s at most), and
//! paused, resumed or cancelled from the window.

use crate::editions;
use crate::model::{self, Ctl, Entry, Stop, Wanted};
use crate::strings::Problem;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

/// How a download stands, for the window.
#[derive(Clone, Serialize)]
pub struct State {
    pub name: String,
    /// The models that come with it, setup's for a language of its own
    /// (editions::recommend_set), counted in one with it; none for most.
    pub with: Vec<&'static str>,
    /// "downloading", "checking", "paused", "failed", "done" or "cancelled"
    pub step: &'static str,
    pub got: u64,
    pub total: u64,
    /// Bytes a second over the last few seconds; 0 until known.
    pub speed: f64,
    pub host: String,
    /// A failure: what happened.
    pub problem: Option<Problem>,
    /// A failure it is trying again after, by itself.
    pub retry: bool,
    /// After a failure, trying again now: the failure stands until bytes come.
    pub trying: bool,
}

pub struct Job {
    pub ctl: Ctl,
    /// Try again now, not after the wait.
    now: AtomicBool,
    alive: AtomicBool,
    /// the bytes of the files before the one under way, where a download
    /// is of several (model::wanted): its progress is the whole's
    before: AtomicU64,
    /// the models of it that were not here when it began, which Cancel
    /// deletes whole, one already in too
    fresh: Vec<&'static Entry>,
    /// the bytes of those of its models all here before it began, that the
    /// download it goes on with brought: counted as come
    came: u64,
    state: Mutex<State>,
}

impl Job {
    /// A job for what Manage models offers for e on this computer
    /// (model::wanted, editions::offer): a download, Faster's or an
    /// update's, its files counted as one, and with it each of with, setup's
    /// second model, in the same count. None where nothing is offered. With
    /// first, no model is in use yet: those of a set already here are what
    /// it brought before it was paused or the app closed, so they count in
    /// its figure and are Cancel's to delete.
    pub fn new(e: &'static Entry, with: &[&'static Entry], dir: &Path, first: bool) -> Option<Job> {
        let set = || std::iter::once(e).chain(with.iter().copied());
        let files: Vec<Wanted> = set().flat_map(|e| model::wanted(dir, e)).collect();
        if files.is_empty() {
            return None;
        }
        let mut job = Job::files(&files);
        let ours = first && !with.is_empty();
        job.fresh = set()
            .filter(|e| ours || model::runs(dir, e).is_none())
            .collect();
        job.came = set()
            .filter(|_| ours)
            .filter(|e| model::wanted(dir, e).is_empty())
            .map(|e| editions::view(dir, e, editions::Device::this()).bytes)
            .sum();
        // named for e, whose files may all be here already
        let came = job.came;
        job.set(|s| {
            (s.name, s.with) = (e.name.into(), with.iter().map(|e| e.name).collect());
            (s.got, s.total) = (s.got + came, s.total + came);
        });
        Some(job)
    }

    /// What it had deleted, for a cancel: what each of its models' stopped
    /// download kept, and of a set the models that came with it whole.
    pub fn undo(&self, dir: &Path) {
        let st = self.state();
        for e in model::entry(&st.name)
            .into_iter()
            .chain(st.with.iter().filter_map(|n| model::entry(n)))
        {
            let whole = !st.with.is_empty() && self.fresh.iter().any(|f| f.name == e.name);
            if whole {
                for p in editions::parts(e) {
                    editions::remove_part(dir, p);
                }
            } else {
                let _ = model::remove_parts(dir, e);
            }
        }
    }

    /// A job for files of one model's, in turn, counted as one: what the
    /// Android app chose to download of it, the edition for the phone it
    /// is on (the whole .pkf, or the slim one and the graph for its NPU),
    /// or for a whole .pkf here the graph alone (android.rs, download).
    pub fn files(files: &[Wanted]) -> Job {
        let job = Job::for_file(&files[0]);
        job.set(|s| {
            s.total = files.iter().map(|w| w.bytes).sum();
            s.got = files
                .iter()
                .map(|w| if w.here() { w.bytes } else { w.partial() })
                .sum();
        });
        job
    }

    /// A job for any file models.piquito.net serves (model::Wanted).
    pub fn for_file(w: &Wanted) -> Job {
        Job {
            ctl: Ctl::default(),
            now: AtomicBool::new(false),
            alive: AtomicBool::new(false),
            before: AtomicU64::new(0),
            fresh: Vec::new(),
            came: 0,
            state: Mutex::new(State {
                name: w.name.clone(),
                with: Vec::new(),
                step: "downloading",
                got: w.partial(),
                total: w.bytes,
                speed: 0.0,
                host: model::host(&w.url).into(),
                problem: None,
                retry: false,
                trying: false,
            }),
        }
    }

    pub fn state(&self) -> State {
        self.state.lock().unwrap().clone()
    }

    pub fn name(&self) -> String {
        self.state.lock().unwrap().name.clone()
    }

    /// Whether its thread is running: downloading, or waiting to try again.
    pub fn alive(&self) -> bool {
        self.alive.load(Ordering::Acquire)
    }

    /// For one whose thread has ended: cancelled, its part deleted by the caller.
    pub fn set_step(&self, step: &'static str) {
        self.set(|s| s.step = step);
    }

    /// Go on: now, if it is waiting to try again; else the window starts it.
    pub fn resume_now(&self) {
        self.ctl.pause.store(false, Ordering::Relaxed);
        self.now.store(true, Ordering::Relaxed);
    }

    /// Run the download on a thread, telling `tell` each change of state
    /// (progress at most ten times a second); `done` gets the checked file.
    pub fn start(
        self: &std::sync::Arc<Job>,
        dir: PathBuf,
        tell: impl Fn(&State) + Send + 'static,
        done: impl FnOnce(PathBuf) + Send + 'static,
    ) {
        self.alive.store(true, Ordering::Release);
        self.ctl.pause.store(false, Ordering::Relaxed);
        let job = self.clone();
        struct Over(std::sync::Arc<Job>);
        impl Drop for Over {
            fn drop(&mut self) {
                self.0.alive.store(false, Ordering::Release);
            }
        }
        thread::spawn(move || {
            let over = Over(job);
            let job = &over.0;
            if let Some(p) = job.run(&dir, &tell) {
                done(p);
            }
            tell(&job.state());
        });
    }

    /// start() for any file models.piquito.net serves.
    pub fn start_file(
        self: &std::sync::Arc<Job>,
        w: Wanted,
        tell: impl Fn(&State) + Send + 'static,
        done: impl FnOnce(PathBuf) + Send + 'static,
    ) {
        self.alive.store(true, Ordering::Release);
        self.ctl.pause.store(false, Ordering::Relaxed);
        let job = self.clone();
        // Over when the thread is: after done has the file, so a waiter that
        // sees alive() false finds it, and on a panic in tell or done too
        // (an eprintln! to a closed stderr), where a waiter would otherwise
        // wait forever.
        struct Over(std::sync::Arc<Job>);
        impl Drop for Over {
            fn drop(&mut self) {
                self.0.alive.store(false, Ordering::Release);
            }
        }
        thread::spawn(move || {
            let over = Over(job);
            let job = &over.0;
            if let Some(p) = job.run_file(&w, &tell) {
                done(p);
            }
            tell(&job.state());
        });
    }

    /// start_file() for several files, counted as one (files, run_files):
    /// the speaker models, a set.
    pub fn start_files(
        self: &std::sync::Arc<Job>,
        files: Vec<Wanted>,
        tell: impl Fn(&State) + Send + 'static,
    ) {
        self.alive.store(true, Ordering::Release);
        self.ctl.pause.store(false, Ordering::Relaxed);
        let job = self.clone();
        struct Over(std::sync::Arc<Job>);
        impl Drop for Over {
            fn drop(&mut self) {
                self.0.alive.store(false, Ordering::Release);
            }
        }
        thread::spawn(move || {
            let over = Over(job);
            let job = &over.0;
            job.run_files(&files, &tell);
            tell(&job.state());
        });
    }

    /// The download of its models (new) on this thread: `tell` hears each
    /// change of state as it goes, and state() says how it ended; the first
    /// model's checked file, or None where it stopped short. start runs it on
    /// a thread of its own.
    fn run(&self, dir: &Path, tell: &impl Fn(&State)) -> Option<PathBuf> {
        let st = self.state();
        let e = model::entry(&st.name)?;
        let set: Vec<&'static Entry> = std::iter::once(e)
            .chain(st.with.iter().filter_map(|n| model::entry(n)))
            .collect();
        let files: Vec<(&Entry, Vec<Wanted>)> =
            set.iter().map(|e| (*e, model::wanted(dir, e))).collect();
        let mut before = self.came;
        for (e, files) in &files {
            for w in files {
                if !w.here() {
                    self.before.store(before, Ordering::Relaxed);
                    if self.run_file(w, tell).is_none() {
                        // cancelled: what it had of the files before goes too
                        if self.state().step == "cancelled" {
                            self.undo(dir);
                        }
                        return None;
                    }
                }
                before += w.bytes;
            }
            // a new Neural Engine encoder out of its archive (v2's 547 MB in
            // 0.24 s on the M4 Pro, 2026-11-08), said as the download is, at
            // its end, not as a step of its own (PKT-67); one that replaces
            // an encoder waits for it to be let go (editions::settle)
            if editions::pending(dir, e) {
                self.set(|s| s.step = "checking");
                if let Err(why) = editions::settle_new(dir, e) {
                    self.set(|s| {
                        (s.step, s.speed, s.retry, s.trying) = ("failed", 0.0, false, false);
                        s.problem = Some(Problem::new("download.damaged").detail(why));
                    });
                    return None;
                }
            }
        }
        self.before.store(0, Ordering::Relaxed);
        self.set(|s| s.step = "done");
        model::file_of(dir, e)
    }

    /// files()'s download on this thread, as run() downloads an edition:
    /// each file not here in turn, the progress the whole's. A cancel
    /// deletes every file of it, done or not, and one at a file's place
    /// that is not the catalog's: an older graph an update of the app
    /// left, its catalog's graph a new one. The last file's path once all
    /// are here. The Android app runs it on a thread of its own
    /// (android.rs, download), which a job or a service keeps alive for it.
    pub fn run_files(&self, files: &[Wanted], tell: &impl Fn(&State)) -> Option<PathBuf> {
        let mut before = 0;
        for w in files {
            if !w.here() {
                self.before.store(before, Ordering::Relaxed);
                if self.run_file(w, tell).is_none() {
                    if self.state().step == "cancelled" {
                        for f in files {
                            let _ = std::fs::remove_file(&f.part);
                            let _ = std::fs::remove_file(&f.dst);
                        }
                    }
                    return None;
                }
            }
            before += w.bytes;
        }
        self.before.store(0, Ordering::Relaxed);
        files.last().map(|w| w.dst.clone())
    }

    /// run() for any file models.piquito.net serves.
    pub fn run_file(&self, w: &Wanted, tell: &impl Fn(&State)) -> Option<PathBuf> {
        let mut wait = Duration::from_secs(2);
        loop {
            let started = self.state.lock().unwrap().got;
            let (mut t0, mut b0) = (Instant::now(), started);
            let mut shown = Instant::now() - Duration::from_secs(1);
            // after a failure the window keeps saying so until bytes come, not
            // "downloading" for each try at a network that is still away
            self.set(|s| {
                if s.step == "failed" {
                    s.trying = true;
                } else {
                    s.step = "downloading";
                }
            });
            tell(&self.state());
            let r = model::download_file(w, &self.ctl, |got, checking| {
                let now = Instant::now();
                let dt = now.duration_since(t0).as_secs_f64();
                let got = self.before.load(Ordering::Relaxed) + got;
                self.set(|s| {
                    s.got = got;
                    s.step = if checking { "checking" } else { "downloading" };
                    (s.retry, s.trying) = (false, false);
                    // a rate over a second or more, smoothed over a few
                    if dt >= 1.0 {
                        let rate = got.saturating_sub(b0) as f64 / dt;
                        s.speed = if s.speed > 0.0 {
                            0.7 * s.speed + 0.3 * rate
                        } else {
                            rate
                        };
                    }
                });
                if dt >= 1.0 {
                    (t0, b0) = (now, got);
                }
                if checking || now.duration_since(shown) >= Duration::from_millis(100) {
                    shown = now;
                    tell(&self.state());
                }
            });
            match r {
                Ok(p) => {
                    self.set(|s| s.step = "done");
                    return Some(p);
                }
                Err(Stop::Paused) => {
                    self.set(|s| {
                        s.step = "paused";
                        s.speed = 0.0;
                    });
                    return None;
                }
                Err(Stop::Cancelled) => {
                    let _ = std::fs::remove_file(&w.part);
                    self.set(|s| s.step = "cancelled");
                    return None;
                }
                Err(Stop::Hard(p)) => {
                    let got = self.before.load(Ordering::Relaxed) + w.partial();
                    self.set(|s| {
                        (s.step, s.got, s.speed, s.retry, s.trying) =
                            ("failed", got, 0.0, false, false);
                        s.problem = Some(p);
                    });
                    return None;
                }
                Err(Stop::Net(p)) => {
                    let got = self.before.load(Ordering::Relaxed) + w.partial();
                    if got > started {
                        // it was getting somewhere: the next wait starts short again
                        wait = Duration::from_secs(2);
                    }
                    self.set(|s| {
                        (s.step, s.got, s.speed, s.retry, s.trying) =
                            ("failed", got, 0.0, true, false);
                        s.problem = Some(p);
                    });
                    tell(&self.state());
                    let until = Instant::now() + wait;
                    while Instant::now() < until && !self.now.swap(false, Ordering::Relaxed) {
                        if self.ctl.cancel.load(Ordering::Relaxed) {
                            let _ = std::fs::remove_file(&w.part);
                            self.set(|s| s.step = "cancelled");
                            return None;
                        }
                        if self.ctl.pause.load(Ordering::Relaxed) {
                            self.set(|s| s.step = "paused");
                            return None;
                        }
                        thread::sleep(Duration::from_millis(100));
                    }
                    wait = (wait * 2).min(Duration::from_secs(30));
                }
            }
        }
    }

    fn set(&self, f: impl FnOnce(&mut State)) {
        f(&mut self.state.lock().unwrap());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editions::{Device, Refusals};
    use std::fs;

    /// Setup's two models as one download, gone on with after the first of
    /// them came: with no model in use yet, the first counts in the figure
    /// and Cancel deletes it; with one in use, it was here before, and it
    /// stays.
    #[test]
    fn a_set_gone_on_with_counts_and_undoes_what_it_brought() {
        let nano = model::entry("cohere-transcribe-2.0-nano").unwrap();
        let haas = model::entry("haas-ja-v1.5").unwrap();
        let ed = |e| editions::choose(e, Device::this(), &Refusals::default());
        let parts = |e| {
            [Some(&ed(e).model), ed(e).encoder.as_ref()]
                .into_iter()
                .flatten()
        };
        let bytes = |e| parts(e).map(|p| p.bytes).sum::<u64>();
        for first in [true, false] {
            let dir = std::env::temp_dir().join(format!(
                "piquito-download-set-{first}-{}",
                std::process::id()
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            let files: Vec<PathBuf> = parts(nano).map(|p| editions::installed(&dir, p)).collect();
            for (f, p) in files.iter().zip(parts(nano)) {
                if f.extension().is_some_and(|x| x == "mlmodelc") {
                    fs::create_dir(f).unwrap();
                    fs::write(f.join("model.mil"), b"here").unwrap();
                } else {
                    fs::write(f, b"here").unwrap();
                }
                fs::write(format!("{}.sha256", f.display()), p.sha256).unwrap();
            }
            assert!(model::wanted(&dir, nano).is_empty());
            let job = Job::new(nano, &[haas], &dir, first).unwrap();
            let st = job.state();
            assert_eq!((st.name.as_str(), st.with), (nano.name, vec![haas.name]));
            let came = if first { bytes(nano) } else { 0 };
            assert_eq!((st.got, st.total), (came, came + bytes(haas)));
            job.undo(&dir);
            assert!(files.iter().all(|f| f.exists() != first), "first {first}");
            fs::remove_dir_all(&dir).unwrap();
        }
    }
}
