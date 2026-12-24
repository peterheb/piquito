//! piquito-cli: the app's transcription from a terminal. It reads every file
//! the window reads, through the same decoders (decode.rs), uses the model
//! the app is set to unless told another, and writes Save's formats with
//! the window's own code (format.rs), so its files and the window's are the
//! same bytes. It comes with the app, beside the window's program: the
//! bundles carry every program in src/bin.

use piquito_app::{awake, decode, download, editions, engine, format, model, score, transcribe};
use std::fs;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf, MAIN_SEPARATOR};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const USAGE: &str = "\
usage: piquito-cli [options] FILE...        transcribe
       piquito-cli bench [options] PATH...  time a transcription
       piquito-cli models                   list the models, here and in use
       piquito-cli download [--cpu] [--to DIR] MODEL
                                           download a model
FILE is audio or video; one goes to stdout, several each beside its file.
PATH is a file or a folder of them. Past --, every argument is a FILE.

  -m, --model MODEL   a model's name, as piquito-cli models lists it, or a
                      .pkf file (default: the app's; piquito-cli models
                      says which is in use, and for which language)
      --txt, --md, --srt, --vtt, --json
                      the transcript's format (txt)
      --times         each sentence's start time, in txt and md
      --speakers      who said what: each turn named, Speaker 1 and on
      --diarizer FILE the diarizer's .pkf for --speakers (and says it)
  -o, --output PATH   write to PATH; with several files, into folder PATH
  -t, --threads N     threads (default: one per core)
      --cpu, --gpu, --npu
                      where the encoder runs, and nowhere else: piquito-cli
                      says why and stops where it cannot. Without one it
                      chooses, as the app does
                        --cpu  the CPU: the same transcript on every computer
                               (with download, the model for any CPU)
                        --gpu  a GPU, through CUDA, Metal or Vulkan
                        --npu  a Mac's Neural Engine, or on Windows on Arm
                               a Snapdragon's NPU
      --to DIR        with download, into DIR, apart from the app's models
                      (which the app may delete: AliceBench keeps its own)
  -q, --quiet         no progress

bench takes -m, -t, -q, --cpu, --gpu, --npu and:
      --json          results as JSON, with each transcript's SHA-256
      --ref DIR       score each against DIR/NAME.txt (word error rate and
                      character edits)

piquito-cli ends 0, or 1 where a run failed (a file, a model or a device that
is not there), or 2 where the command line cannot be acted on.
";

fn main() {
    #[cfg(target_os = "android")]
    if !decode::binder_pool() {
        eprintln!("piquito-cli: no binder thread pool, which Android's decoder answers through");
    }
    // its downloads say they are piquito-cli's, not the window's
    model::set_client("piquito-cli");
    // the app's data folder by its 1.0 name, a 0.9 install's moved to it,
    // before any command reads it (model::data_dir)
    let _ = model::data_dir();
    // a name that is not Unicode, which NTFS allows (a lone surrogate) and
    // nothing after this can carry, is said rather than a panic
    let args: Vec<String> = match std::env::args_os()
        .skip(1)
        .map(|a| a.into_string())
        .collect()
    {
        Ok(a) => a,
        Err(bad) => {
            eprintln!(
                "piquito-cli: {}: the name is not valid Unicode; rename the file to use it",
                bad.to_string_lossy()
            );
            std::process::exit(2);
        }
    };
    // a command line that cannot be acted on, on any computer (an option
    // not known, two that contradict, no file), ends 2; a run that failed
    // ends 1, so that a script can tell a call to correct from one to retry
    std::process::exit(match parse(&args) {
        Err(why) => {
            eprintln!("piquito-cli: {why}");
            2
        }
        Ok(cmd) => match run(cmd) {
            Ok(code) => code,
            Err(why) => {
                eprintln!("piquito-cli: {why}");
                1
            }
        },
    });
}

/// What a command line asks for
enum Cmd {
    Help,
    Version,
    Models,
    Download {
        name: String,
        cpu: bool,
        to: Option<PathBuf>,
    },
    Transcribe(Opts),
    Bench(Opts),
}

struct Opts {
    files: Vec<String>,
    model: Option<String>,
    ext: String,
    times: bool,
    output: Option<PathBuf>,
    threads: i32,
    quiet: bool,
    /// where the encoder runs, said: the CPU even where the Neural Engine's
    /// encoder is here or a GPU that the engine would run it on, a GPU, or the
    /// NPU. One at most, and it is that or piquito-cli stops with the reason
    cpu: bool,
    gpu: bool,
    npu: bool,
    /// bench's references, a folder of NAME.txt
    reference: Option<PathBuf>,
    /// who said what, with the diarizer at diarizer or the app's
    speakers: bool,
    diarizer: Option<PathBuf>,
}

fn run(cmd: Cmd) -> Result<i32, String> {
    match cmd {
        Cmd::Help => {
            print!("{USAGE}");
            Ok(0)
        }
        Cmd::Version => {
            println!("piquito-cli {}", env!("CARGO_PKG_VERSION"));
            Ok(0)
        }
        Cmd::Models => models(),
        Cmd::Download { name, cpu, to } => fetch(&name, cpu, to),
        Cmd::Transcribe(o) => transcribe_all(&o),
        Cmd::Bench(o) => bench_all(&o),
    }
}

/// The command line as a Cmd, or why it cannot be acted on
fn parse(args: &[String]) -> Result<Cmd, String> {
    match args.first().map(String::as_str) {
        None | Some("-h" | "--help" | "help") => return Ok(Cmd::Help),
        Some("--version") => return Ok(Cmd::Version),
        Some("models") => return Ok(Cmd::Models),
        Some("download") => {
            let (mut cpu, mut to, mut name) = (false, None, None);
            let mut rest = args[1..].iter();
            while let Some(a) = rest.next() {
                match a.as_str() {
                    "--cpu" => cpu = true,
                    "--to" => to = Some(PathBuf::from(rest.next().ok_or("--to needs a folder")?)),
                    o if o.starts_with('-') => {
                        return Err(format!("download takes --cpu and --to, not {o}"))
                    }
                    _ if name.is_some() => return Err("download takes one model".into()),
                    _ => name = Some(a),
                }
            }
            let name =
                name.ok_or("download needs a model's name (piquito-cli models lists them)")?;
            if speaker_model(name).is_none() {
                entry(name)?;
            }
            return Ok(Cmd::Download {
                name: name.clone(),
                cpu,
                to,
            });
        }
        _ => {}
    }
    let bench = args[0] == "bench";
    let args = if bench { &args[1..] } else { args };
    let mut o = Opts {
        files: vec![],
        model: None,
        ext: "txt".into(),
        times: false,
        output: None,
        threads: transcribe::threads_wanted(),
        quiet: false,
        cpu: false,
        gpu: false,
        npu: false,
        reference: None,
        speakers: false,
        diarizer: None,
    };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = |flag: &str| it.next().cloned().ok_or(format!("{flag} needs a value"));
        match a.as_str() {
            "-m" | "--model" => {
                let m = value(a)?;
                // a name the catalog lacks is the same mistake on every
                // computer, so it ends 2 here; a file is looked for when the
                // run starts, and one that is not there ends 1
                if !is_file(&m) {
                    entry(&m)?;
                }
                o.model = Some(m)
            }
            "--txt" | "--md" | "--srt" | "--vtt" | "--json" => o.ext = a[2..].into(),
            "--times" => o.times = true,
            "--speakers" => o.speakers = true,
            "--diarizer" => {
                o.diarizer = Some(PathBuf::from(value(a)?));
                o.speakers = true;
            }
            "-o" | "--output" => o.output = Some(PathBuf::from(value(a)?)),
            "-t" | "--threads" => {
                o.threads = value(a)?
                    .parse()
                    .map_err(|_| format!("{a} needs a number"))?
            }
            "-q" | "--quiet" => o.quiet = true,
            "--cpu" => o.cpu = true,
            "--gpu" => o.gpu = true,
            "--npu" => o.npu = true,
            "--ref" if bench => o.reference = Some(PathBuf::from(value(a)?)),
            // past it every argument is a file's name, one that starts
            // with a dash too
            "--" => o.files.extend(it.by_ref().cloned()),
            "-" => return Err("reads files, not standard input".into()),
            f if f.starts_with('-') => return Err(format!("no option {f}\n{USAGE}")),
            f => o.files.push(f.into()),
        }
    }
    if [o.cpu, o.gpu, o.npu].iter().filter(|&&d| d).count() > 1 {
        return Err("one of --cpu, --gpu and --npu".into());
    }
    if o.files.is_empty() {
        return Err(format!("no files given\n{USAGE}"));
    }
    Ok(if bench {
        Cmd::Bench(o)
    } else {
        Cmd::Transcribe(o)
    })
}

/// A model loaded to transcribe with, and what its transcripts' JSON names
struct Loaded {
    path: PathBuf,
    model: engine::Model,
    asr: engine::Asr,
    made: format::Made,
}

impl Loaded {
    fn new(
        path: PathBuf,
        o: &Opts,
        diarizer: Option<&engine::Model>,
        awake: &awake::Awake,
    ) -> Result<Loaded, String> {
        let model = engine::Model::load(&path)?;
        let mut asr = engine::Asr::new(&model, o.threads)?;
        // the display on while a Snapdragon's NPU runs the encoder
        // (Awake::display)
        awake.display(encoder(&mut asr, &model, &path, o)? == "NPU");
        // what makes the transcripts, which the JSON names: the engine, the
        // models and what they are asked
        let made = format::Made::of(&model, &asr).heard_by(diarizer);
        Ok(Loaded {
            path,
            model,
            asr,
            made,
        })
    }
}

/// Each file transcribed and written: on to the next after one that fails,
/// which says why; 1 if any did. With no model named, one that begins in a
/// language another model here transcribes is that one's, as in the app
/// (model::others, transcribe::Opening).
fn transcribe_all(o: &Opts) -> Result<i32, String> {
    // the computer awake until the last file is written (awake.rs)
    let _awake = awake::awake("piquito-cli is transcribing");
    let path = model_path(o.model.as_deref(), o.cpu || o.gpu)?;
    // the diarizer, with --speakers: its own model and working memory
    let diarizer = match o.speakers {
        true => {
            let d = engine::Model::load(&diarizer_path(o.diarizer.as_deref())?)?;
            let mut diar = engine::Diar::new(&d, o.threads)?;
            // a device said is the speakers' model's too: the CPU with
            // --cpu, and with --npu, where it has no encoder; a GPU with
            // --gpu, or nothing
            if o.cpu || o.npu {
                diar.set_gpu(engine::GpuMode::Cpu);
            } else if o.gpu {
                diar.set_gpu(engine::GpuMode::Gpu);
                let (on, g) = diar.gpu_open();
                if !on {
                    return Err(format!(
                        "--gpu: no GPU runs the speakers' model here: {}",
                        g.reason
                    ));
                }
            }
            Some((d, diar))
        }
        false => None,
    };
    let mut diarizer = diarizer;
    // its model's name, which the JSON names
    let heard_by = diarizer.as_ref().map(|(d, _)| d.name());
    let others = match (&o.model, model::data_dir()) {
        (None, Some(data)) => model::others(&data, &model::load_settings(&data), &path),
        _ => Vec::new(),
    };
    let mut first = Loaded::new(path, o, diarizer.as_ref().map(|(d, _)| d), &_awake)?;
    // the last file's, where that was another model's, kept for the next
    let mut other: Option<Loaded> = None;
    let show = !o.quiet && std::io::stderr().is_terminal();
    let mut failed = 0;
    for f in &o.files {
        let file = Path::new(f);
        let label = file
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| f.clone());
        let done = (|| -> Result<Option<PathBuf>, String> {
            if show {
                status(&format!("{label}: reading the audio"));
            }
            let x = decode::decode(file).map_err(|e| e.message())?;
            let told = |done: f64, _: &[transcribe::Segment]| {
                if show {
                    status(&format!("{label}: transcribing {:.0}%", done * 100.0));
                }
            };
            let mut speakers = diarizer
                .as_mut()
                .map(|(d, diar)| transcribe::Speakers::new(d, diar));
            let mut opening = transcribe::Opening::of(others.iter().map(|(l, _)| *l));
            let mut by = &mut first;
            let mut ran = transcribe::run_windows(
                &by.model,
                &mut by.asr,
                &x,
                opening.as_mut(),
                speakers.as_mut(),
                told,
                || false,
            )?;
            let theirs = opening
                .and_then(|p| p.other)
                .and_then(|l| others.iter().find(|(m, _)| *m == l));
            if let Some((_, path)) = theirs {
                let path = match o.cpu || o.gpu {
                    true => whole_beside(path.clone()),
                    false => path.clone(),
                };
                if other.as_ref().is_none_or(|l| l.path != path) {
                    other = None;
                    let d = speakers.as_ref().map(|s| s.model);
                    other = Some(Loaded::new(path, o, d, &_awake)?);
                }
                by = other.as_mut().unwrap();
                ran = transcribe::run_windows(
                    &by.model,
                    &mut by.asr,
                    &x,
                    None,
                    speakers.as_mut(),
                    told,
                    || false,
                )?;
            }
            let (segs, windows, marks, _) = ran;
            let name = by.model.name();
            let t = format::Transcript {
                name: &label,
                duration: x.len() as f64 / decode::RATE as f64,
                model: Some(name.as_str()),
                segments: &segs,
                // the default names, "Speaker 1" and on, a lone voice's
                // too, as piquito-c names them
                names: speakers.as_ref().map(|_| &[][..]),
                called: &[],
                diarizer: heard_by.as_deref(),
                name_lone: true,
                made: Some(&by.made),
                marks: &marks,
            };
            // json with the engine's chunks and their tokens, as piquito-c's
            let text = format::text_windows(&t, &o.ext, o.times, &windows)?;
            let to = destination(o, file);
            if show {
                status("");
            }
            match &to {
                None => {
                    let mut out = std::io::stdout().lock();
                    out.write_all(text.as_bytes())
                        .and_then(|_| out.flush())
                        .map_err(|e| e.to_string())?;
                }
                Some(p) => fs::write(p, &text)
                    .map_err(|e| format!("couldn't write {}: {e}", p.display()))?,
            }
            Ok(to)
        })();
        match done {
            Ok(Some(p)) if !o.quiet => eprintln!("{label}: {}", p.display()),
            Ok(_) => {}
            Err(why) => {
                if show {
                    status("");
                }
                eprintln!("piquito-cli: {label}: {why}");
                failed += 1;
            }
        }
    }
    let stopped = [
        Some(first.asr.gpu()),
        other.as_ref().map(|l| l.asr.gpu()),
        diarizer.as_ref().map(|(_, diar)| diar.gpu()),
    ];
    if gpu_left(o, stopped.into_iter().flatten()) {
        return Ok(1);
    }
    Ok(if failed > 0 { 1 } else { 0 })
}

/// --gpu is that device or nothing, to a run's end as at its start. A GPU
/// that fails partway is dropped and the CPU finishes (pk_asr_drop_gpu),
/// so what the run wrote is whole; what it is not is the run that was asked
/// for, and it ends 1, saying so, as piquito-c's does. `after` is each
/// model's gpu() when its work is done.
fn gpu_left(o: &Opts, after: impl Iterator<Item = (bool, engine::Gpu)>) -> bool {
    if !o.gpu {
        return false;
    }
    match after.into_iter().find(|(on, _)| !on) {
        Some((_, g)) => {
            eprintln!("piquito-cli: --gpu: {}: the CPU ran the rest", g.reason);
            true
        }
        None => false,
    }
}

/// The diarizer's .pkf: the one named, else the app's (model::DIARIZER),
/// downloaded into its models.
fn diarizer_path(named: Option<&Path>) -> Result<PathBuf, String> {
    if let Some(p) = named {
        return Ok(p.to_path_buf());
    }
    let d = model::DIARIZER
        .ok_or("this piquito-cli has no diarizer to offer: name one with --diarizer")?;
    let data = model::data_dir().ok_or("no folder for the app's data")?;
    let p = data.join("models").join(d.model.file);
    if !p.is_file() {
        return Err(format!(
            "the speaker model isn't downloaded: piquito-cli download {} downloads it, or name one with --diarizer",
            speaker_name(&d)
        ));
    }
    Ok(p)
}

/// The speaker model's name on the command line: its file's, as the speech
/// models' are (nemotron-3-diarization).
fn speaker_name(d: &model::Diarizer) -> &'static str {
    d.model.file.strip_suffix(".pkf").unwrap_or(d.model.file)
}

/// The speaker model, if m is its name as piquito-cli models lists it
fn speaker_model(m: &str) -> Option<model::Diarizer> {
    model::DIARIZER.filter(|d| m == speaker_name(d))
}

/// The speaker model downloaded as a speech model is (fetch): into the
/// app's models, where --speakers and the window's switch find it, or into
/// the folder --to names, for --diarizer.
fn fetch_speakers(d: &model::Diarizer, to: Option<PathBuf>) -> Result<i32, String> {
    let data = model::data_dir().ok_or("no data folder for the app on this system")?;
    let dir = to.unwrap_or_else(|| data.join("models"));
    let w = model::Wanted::diarizer(&dir, d);
    if !w.here() {
        fs::create_dir_all(&dir)
            .map_err(|err| format!("couldn't make {}: {err}", dir.display()))?;
        fetch_file(&w)?;
    }
    println!("{}", w.dst.display());
    Ok(0)
}

/// The files bench times: each one named, and a folder's audio and video
/// (decode::MEDIA), by name; not the folders inside it.
fn bench_files(paths: &[String]) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    for p in paths.iter().map(PathBuf::from) {
        if !p.is_dir() {
            files.push(p);
            continue;
        }
        let mut here: Vec<PathBuf> = fs::read_dir(&p)
            .map_err(|e| format!("couldn't read {}: {e}", p.display()))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|f| f.is_file())
            .filter(|f| {
                f.extension().is_some_and(|x| {
                    decode::MEDIA.contains(&x.to_string_lossy().to_lowercase().as_str())
                })
            })
            .collect();
        if here.is_empty() {
            return Err(format!("no audio or video in {}", p.display()));
        }
        here.sort();
        files.extend(here);
    }
    Ok(files)
}

/// How fast this computer transcribes: each file's transcription timed, from
/// its samples to its segments (the chunking, the model and the sentences,
/// as the window runs them), and the whole as the audio's length over the
/// time it took. Reading the file is left out of the time: its decoder is
/// the OS's or ffmpeg's, not the engine, and it is a small part. A file that
/// can't be read is said and left out; 1 if any was.
fn bench_all(o: &Opts) -> Result<i32, String> {
    // awake through the timing too: a sleep in the middle would be timed
    let _awake = awake::awake("piquito-cli is timing a transcription");
    let files = bench_files(&o.files)?;
    let path = model_path(o.model.as_deref(), o.cpu || o.gpu)?;
    let model = engine::Model::load(&path)?;
    let mut asr = engine::Asr::new(&model, o.threads)?;
    let encoder = encoder(&mut asr, &model, &path, o)?;
    _awake.display(encoder == "NPU");
    let json = o.ext == "json";
    let show = !o.quiet && std::io::stderr().is_terminal();
    let (version, name, backend, compiler, threads) = (
        env!("CARGO_PKG_VERSION"),
        model.name(),
        engine::backend(),
        engine::compiler(),
        asr.threads(),
    );
    if !json {
        println!(
            "piquito-cli {version}\nmodel    {name}\nencoder  {encoder}\nbackend  {backend}\ncompiler {compiler}\nthreads  {threads}"
        );
    }
    let (mut audio, mut took, mut failed, mut results) = (0.0, 0.0, 0, Vec::new());
    // the scored files' reference words, word errors, character edits,
    // those identical, and how many
    let mut total = (0usize, 0usize, 0usize, 0usize, 0usize);
    for file in &files {
        let label = file
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let done = (|| -> Result<(f64, f64, String, String), String> {
            if show {
                status(&format!("{label}: reading the audio"));
            }
            let x = decode::decode(file).map_err(|e| e.message())?;
            let start = Instant::now();
            let (segs, _) = transcribe::run(
                &model,
                &mut asr,
                &x,
                None,
                |done, _| {
                    if show {
                        status(&format!("{label}: transcribing {:.0}%", done * 100.0));
                    }
                },
                || false,
            )?;
            let secs = start.elapsed().as_secs_f64();
            let words = serde_json::to_string(&segs).map_err(|e| e.to_string())?;
            let text: Vec<&str> = segs.iter().map(|s| s.text.as_str()).collect();
            Ok((
                x.len() as f64 / decode::RATE as f64,
                secs,
                sha256_hex(words.as_bytes()),
                text.join("\n"),
            ))
        })();
        if show {
            status("");
        }
        match done {
            Ok((a, t, sha, text)) => {
                // against its reference, where there is a folder of them
                let scored = o.reference.as_ref().map(|dir| {
                    let stem = file
                        .file_stem()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    fs::read_to_string(dir.join(format!("{stem}.txt")))
                        .ok()
                        .map(|r| score::score(&text, &r))
                });
                if !json {
                    let said = match &scored {
                        None => String::new(),
                        Some(None) => "  no reference".into(),
                        Some(Some(s)) => format!("  {}", said(s)),
                    };
                    println!(
                        "{:>9}  {:>9.2} s  {:>7.1}x  {label}{said}",
                        clock(a),
                        t,
                        a / t
                    );
                }
                let mut r = serde_json::json!({ "file": label, "audio_s": a, "seconds": t, "x_real_time": a / t, "transcript_sha256": sha });
                if let Some(s) = &scored {
                    r["reference"] = serde_json::to_value(s).map_err(|e| e.to_string())?;
                }
                if let Some(Some(s)) = scored {
                    total.0 += s.words;
                    total.1 += s.word_errors;
                    total.2 += s.char_edits;
                    total.3 += usize::from(s.identical);
                    total.4 += 1;
                }
                results.push(r);
                audio += a;
                took += t;
            }
            Err(why) => {
                eprintln!("piquito-cli: {label}: {why}");
                failed += 1;
            }
        }
    }
    if results.is_empty() {
        return Ok(1);
    }
    if json {
        let mut all = serde_json::json!({
            "piquito_cli": version, "model": name, "encoder": encoder, "backend": backend, "compiler": compiler,
            "threads": threads,
            "files": results, "audio_s": audio, "seconds": took, "x_real_time": audio / took,
        });
        if total.4 > 0 {
            all["reference"] = serde_json::json!({
                "files": total.4, "identical": total.3, "words": total.0,
                "word_errors": total.1, "wer": wer(total.1, total.0), "char_edits": total.2,
            });
        }
        println!(
            "{}",
            serde_json::to_string_pretty(&all).map_err(|e| e.to_string())?
        );
    } else {
        let n = results.len();
        println!(
            "{:>9}  {:>9.2} s  {:>7.1}x  all {n} file{}",
            clock(audio),
            took,
            audio / took,
            if n == 1 { "" } else { "s" }
        );
        if total.4 > 0 {
            let (words, errors, edits, same, scored) = total;
            if same == scored {
                println!("{scored} of {scored} transcripts identical to their references");
            } else {
                println!(
                    "{same} of {scored} transcripts identical to their references; WER {:.3}% ({errors} of {words} words), {edits} character edit{}",
                    wer(errors, words),
                    if edits == 1 { "" } else { "s" }
                );
            }
        }
    }
    if gpu_left(o, std::iter::once(asr.gpu())) {
        return Ok(1);
    }
    Ok(if failed > 0 { 1 } else { 0 })
}

/// A transcript's distance from its reference, in a few words.
fn said(s: &score::Score) -> String {
    if s.identical {
        "identical".into()
    } else {
        format!(
            "WER {:.3}%, {} character edit{}",
            s.wer,
            s.char_edits,
            if s.char_edits == 1 { "" } else { "s" }
        )
    }
}

/// Word errors over words, in percent.
fn wer(errors: usize, words: usize) -> f64 {
    if words == 0 {
        0.0
    } else {
        100.0 * errors as f64 / words as f64
    }
}

/// The encoder a transcription runs: on a Mac, the Neural Engine's where the
/// model is a catalog one whose Core ML encoder is beside it (libpiquito's
/// npu/ane.m) and --cpu doesn't say otherwise, unless the file is whole and
/// the GPU outruns it (Device::gpu_first); else the GPU's through Metal where
/// the engine takes it (an M5's or later), else the CPU's, libpiquito's own. Core ML compiles the encoder for this Mac the first time this
/// program loads it, which takes a while, once (about 10 s for v2 on the
/// M4 Pro). Where the Neural Engine can't run it, Core ML's reason is said
/// and the CPU's runs, if the model file has one: the slim file, the
/// Neural Engine edition's, has none, and says what to download. "Neural
/// Engine", "GPU (Metal)" or "CPU", for bench to say.
#[cfg(target_os = "macos")]
fn encoder(
    asr: &mut engine::Asr,
    model: &engine::Model,
    path: &Path,
    o: &Opts,
) -> Result<&'static str, String> {
    let whole = model.has_encoder();
    if o.gpu {
        if !whole {
            return Err(format!(
                "--gpu: {} is the Neural Engine's edition, with no encoder of its own: piquito-cli download --cpu downloads the whole model",
                path.display()
            ));
        }
        return on_gpu(asr);
    }
    if o.cpu {
        asr.set_gpu(engine::GpuMode::Cpu);
    }
    // the GPU or the CPU where the model has its encoder, unless --npu said
    // the Neural Engine or nothing
    let cpu_or = |asr: &mut engine::Asr, why: String| {
        if o.npu {
            Err(format!("--npu: {why}"))
        } else if whole {
            let (on, g) = asr.gpu_open();
            Ok(if on { gpu_named(&g) } else { "CPU" })
        } else {
            Err(why)
        }
    };
    if whole && !o.cpu && !o.npu && piquito_app::editions::Device::this().gpu_first {
        return cpu_or(asr, String::new());
    }
    // the catalog model's file, whole or slim, in the app's models or any
    // other folder (download --to): its encoder is the one beside it
    let dir = path.parent().unwrap_or(Path::new(".")).to_path_buf();
    let e = every().find(|e| {
        model::same_file(&model::file_in(&dir, e), path)
            || model::same_file(&model::slim_in(&dir, e), path)
    });
    let Some(e) = e else {
        return cpu_or(
            asr,
            format!(
                "{} has no encoder of its own and isn't a catalog model's",
                path.display()
            ),
        );
    };
    let again = format!(
        "piquito-cli download {} --cpu downloads the one for the CPU",
        e.name
    );
    if o.cpu {
        return cpu_or(
            asr,
            format!(
                "{} here is the Neural Engine's edition, with no encoder for the CPU: {again}",
                e.name
            ),
        );
    }
    if !model::neural() {
        return cpu_or(
            asr,
            format!("the Neural Engine's edition needs macOS 15 or later: {again}"),
        );
    }
    if !model::have_encoder(&dir, e) {
        return cpu_or(
            asr,
            format!(
                "{}'s Core ML encoder isn't here: piquito-cli download {}",
                e.name, e.name
            ),
        );
    }
    let show = !o.quiet && std::io::stderr().is_terminal();
    if show {
        status("loading the Neural Engine's encoder (the first time, Core ML compiles it for this Mac)");
    }
    let r = asr.use_ane(Some(&model::encoder_in(&dir, e)));
    if show {
        status("");
    }
    match r {
        Ok(()) => Ok("Neural Engine"),
        Err(why) => {
            // the model's own encoder again
            let _ = asr.use_ane(None);
            if whole && !o.npu {
                eprintln!("piquito-cli: the Neural Engine can't run the encoder here ({why}); not using it");
            }
            cpu_or(
                asr,
                format!("the Neural Engine can't run the encoder here ({why}): {again}"),
            )
        }
    }
}

/// On Windows on Arm, as the app runs a model there: on a Snapdragon's NPU
/// where the graph for this PC's chip is beside the model (the app's Manage
/// models downloads it, with the model's file without an encoder of its
/// own), else as elsewhere. --npu is the NPU or the reason it is not; --cpu
/// and --gpu need a whole model file.
#[cfg(all(windows, target_arch = "aarch64"))]
fn encoder(
    asr: &mut engine::Asr,
    model: &engine::Model,
    path: &Path,
    o: &Opts,
) -> Result<&'static str, String> {
    let whole = model.has_encoder();
    if (o.cpu || o.gpu) && !whole {
        return Err(format!(
            "{}: {} is the NPU's edition, with no encoder of its own: piquito-cli download --cpu downloads the whole model",
            if o.cpu { "--cpu" } else { "--gpu" },
            path.display()
        ));
    }
    if o.cpu {
        asr.set_gpu(engine::GpuMode::Cpu);
        return Ok("CPU");
    }
    if o.gpu {
        return on_gpu(asr);
    }
    // the catalog model the file is, and the graph its edition for this
    // PC's NPU loads it with (model::runs), in the app's models or any
    // other folder
    let dir = path.parent().unwrap_or(Path::new(".")).to_path_buf();
    let graph = model::CATALOG.iter().find_map(|e| {
        model::runs(&dir, e)
            .filter(|r| model::same_file(&r.model, path))
            .and_then(|r| r.encoder)
    });
    let no_npu = |asr: &mut engine::Asr, why: String| {
        if o.npu {
            Err(format!("--npu: {why}"))
        } else if whole {
            let (on, g) = asr.gpu_open();
            Ok(if on { gpu_named(&g) } else { "CPU" })
        } else {
            Err(why)
        }
    };
    let Some(graph) = graph else {
        return no_npu(asr, no_graph(&dir, path));
    };
    // a graph made for another chip of this Hexagon, checked once as the
    // app checks it (npucheck.rs), its record the app's; a check that began
    // and never ended is the app's refusal to make. A graph that fails here
    // is said and not used, and its record cleared, not made a refusal: the
    // window refuses where it fails there, and over ssh a laptop in Modern
    // Standby fails a load that runs when it is awake (QNN's 2000 ms
    // timeout; libpiquito's tools/qnn/CLIMB.md, 2026-12-13)
    use piquito_app::npucheck::{self, Before};
    let found = model::npu_edition(&graph);
    let here = piquito_app::editions::Device::this();
    let before = found.map_or(Before::Run, |(d, e, ed)| npucheck::before(d, e, ed, here));
    if let Before::Refused(why) = &before {
        return no_npu(asr, format!("the NPU's graph doesn't run here: {why}"));
    }
    let cleared = |why: String| {
        if let (Before::Check(_), Some((d, e, ed))) = (&before, found) {
            npucheck::clear(d, e.name, Some(ed.id));
        }
        why
    };
    let tried = asr
        .use_qnn(&graph)
        .map_err(|why| cleared(format!("the NPU can't run the encoder here: {why}")));
    let tried = tried.and_then(|()| match (&before, found) {
        (Before::Check(sha), Some((d, e, ed))) => {
            let show = !o.quiet && std::io::stderr().is_terminal();
            if show {
                status("checking this PC's NPU with the model, once");
            }
            let r = npucheck::run(model, asr, sha);
            if show {
                status("");
            }
            match r {
                Ok(()) => {
                    npucheck::passed(d, e, ed, here);
                    Ok(())
                }
                Err(why) => {
                    asr.stop_qnn();
                    Err(cleared(why))
                }
            }
        }
        _ => Ok(()),
    });
    match tried {
        Ok(()) => Ok("NPU"),
        Err(why) => {
            if whole && !o.npu {
                eprintln!("piquito-cli: {why}; not using the NPU");
            }
            no_npu(asr, why)
        }
    }
}

/// Elsewhere the CPU's, or on Linux and Windows a GPU's through CUDA or Vulkan where
/// the engine's probe of this machine finds it faster (libpiquito's gpu/CLIMB.md)
/// and --cpu doesn't say otherwise. The GPU's encoder is opened here, not at
/// the first audio, so that bench says "GPU" only where it runs, and times
/// the transcription without the model's weights going to the GPU.
#[cfg(not(any(target_os = "macos", all(windows, target_arch = "aarch64"))))]
fn encoder(
    asr: &mut engine::Asr,
    _model: &engine::Model,
    _path: &Path,
    o: &Opts,
) -> Result<&'static str, String> {
    if o.cpu {
        asr.set_gpu(engine::GpuMode::Cpu);
        return Ok("CPU");
    }
    if o.gpu {
        return on_gpu(asr);
    }
    if o.npu {
        return Err("--npu: piquito-cli runs no NPU's encoder on this system".into());
    }
    let (on, g) = asr.gpu_open();
    Ok(if on { gpu_named(&g) } else { "CPU" })
}

/// --gpu: the encoder on a GPU, or the reason there is none to run it.
fn on_gpu(asr: &mut engine::Asr) -> Result<&'static str, String> {
    asr.set_gpu(engine::GpuMode::Gpu);
    let (on, g) = asr.gpu_open();
    if on {
        Ok(gpu_named(&g))
    } else {
        Err(format!("--gpu: no GPU runs the encoder here: {}", g.reason))
    }
}

/// The GPU bench names, with the API the engine runs it through, as About's
/// version line does: on an NVIDIA GPU CUDA's and Vulkan's speeds differ
/// (Ultra's AliceBench on the 5090, 3.83 s through CUDA and 5.70 s through
/// Vulkan, rc.2), so a figure says which it was.
fn gpu_named(g: &engine::Gpu) -> &'static str {
    match g.api.as_str() {
        "cuda" => "GPU (CUDA)",
        "metal" => "GPU (Metal)",
        "vulkan" => "GPU (Vulkan)",
        _ => "GPU",
    }
}

/// Seconds as h:mm:ss, or m:ss under an hour
fn clock(s: f64) -> String {
    let s = s.round() as u64;
    match s / 3600 {
        0 => format!("{}:{:02}", s / 60, s % 60),
        h => format!("{h}:{:02}:{:02}", s / 60 % 60, s % 60),
    }
}

fn sha256_hex(b: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}

/// A line of progress on stderr, written over the last: padded with spaces
/// rather than cleared with an escape, which an older Windows console would
/// print as it is; "" clears it.
fn status(line: &str) {
    if line.is_empty() {
        eprint!("\r{:79}\r", "");
    } else {
        eprint!("\r{line:<79}");
    }
}

/// Where a file's transcript goes: the terminal, for one file and no -o;
/// -o itself for one file, unless it is a folder; else into -o's folder,
/// or beside the file, by its name and never over another (format.rs,
/// free_path, as the window saves)
fn destination(o: &Opts, file: &Path) -> Option<PathBuf> {
    let one = o.files.len() == 1;
    let stem = format::stem_of(file);
    match &o.output {
        None if one => None,
        None => Some(format::free_path(
            file.parent().unwrap_or(Path::new("")),
            &stem,
            &o.ext,
        )),
        Some(p) if one && !p.is_dir() && !p.to_string_lossy().ends_with(['/', '\\']) => {
            Some(p.clone())
        }
        Some(dir) => {
            let _ = fs::create_dir_all(dir);
            Some(format::free_path(dir, &stem, &o.ext))
        }
    }
}

/// The model to transcribe with: a .pkf named, or a catalog model by name,
/// downloaded; else the one the app uses (model::usable). For --cpu and
/// --gpu (whole), where the app's is an NPU's edition and the whole model
/// is still beside it, the whole model: its encoder is the one they run.
fn model_path(arg: Option<&str>, whole: bool) -> Result<PathBuf, String> {
    let data = model::data_dir().ok_or("no data folder for the app on this system")?;
    let dir = data.join("models");
    let Some(m) = arg else {
        let s = model::load_settings(&data);
        return model::usable(&data, &s)
            .or_else(|| {
                // the app's model as its Neural Engine edition, where only that is here
                let e = model::in_use(&dir, s.model.as_deref()?)?;
                neural(&dir, e).then(|| model::slim_in(&dir, e))
            })
            .map(|p| if whole { whole_beside(p) } else { p })
            .ok_or_else(|| {
                "no model yet: choose one in the app, or piquito-cli download cohere-transcribe-2.0-nano"
                    .into()
            });
    };
    if is_file(m) {
        return match Path::new(m).is_file() {
            true => Ok(PathBuf::from(m)),
            false => Err(format!("{m}: no such file")),
        };
    }
    let e = entry(m)?;
    // the file the app runs it with here (model::file_of): an NPU's edition
    // where one is here and not refused, else the whole model; --cpu and
    // --gpu the whole one beside it
    let runs = model::file_of(&dir, e).or_else(|| neural(&dir, e).then(|| model::slim_in(&dir, e)));
    if let Some(p) = runs {
        return Ok(if whole { whole_beside(p) } else { p });
    }
    Err(format!(
        "{} isn't downloaded: piquito-cli download {}",
        e.name, e.name
    ))
}

/// The whole model beside path, where path is a catalog model's file
/// without an encoder of its own (an NPU's edition's) and the whole one is
/// in the same folder; else path. The app keeps both from the NPU edition's
/// download until a transcription has run on the NPU (model::ran_on_npu).
fn whole_beside(path: PathBuf) -> PathBuf {
    let Some(dir) = path.parent() else {
        return path;
    };
    model::CATALOG
        .iter()
        .chain(model::RETIRED.iter().map(|r| &r.entry))
        .filter(|e| e.slim().is_some() && model::same_file(&model::slim_in(dir, e), &path))
        .map(|e| model::file_in(dir, e))
        .find(|w| w.is_file())
        .unwrap_or(path)
}

/// Whether e's NPU edition is in dir and is what runs here: the Neural
/// Engine's on a Mac, unless its GPU outruns that and the whole model is
/// here; this PC's Snapdragon graph on Windows on Arm, where it is not
/// refused (model::runs).
fn neural(dir: &Path, e: &model::Entry) -> bool {
    model::runs(dir, e).is_some_and(|r| r.encoder.is_some())
}

/// What models calls the NPU: Apple's name for it on a Mac.
const NPU: &str = if cfg!(target_os = "macos") {
    "Neural Engine"
} else {
    "NPU"
};

/// Whether a model argument is a file: a .pkf, or a path with a folder in
/// it. Anything else is a model's name.
fn is_file(m: &str) -> bool {
    m.to_ascii_lowercase().ends_with(".pkf") || m.contains('/') || m.contains(MAIN_SEPARATOR)
}

/// A model by its name, as piquito-cli models lists it: a catalog model, or a
/// retired one, which the window no longer offers. A name is the one
/// spelling: it carries the model's version and is never given to another,
/// so a script that names one keeps that model from release to release,
/// where a short form ("nano") would come to mean the next one. It is also
/// the model's file name, its entry in models.json and the recognizer's
/// "name" in piquito/1's "models".
fn entry(m: &str) -> Result<&'static model::Entry, String> {
    if speaker_model(m).is_some() {
        return Err(format!(
            "{m} is the speaker model, which --speakers uses; -m takes a speech model"
        ));
    }
    every().find(|e| e.name == m).ok_or_else(|| unknown(m))
}

/// Why m names no model, with the model it likely means where there is one:
/// the only name that contains it ("nano", "gigaam"), or the model whose label
/// or key it is, as the window and older versions named them ("Cohere 2B",
/// "english"). A suggestion only; the command still ends 2.
fn unknown(m: &str) -> String {
    let low = m.to_lowercase();
    let mut near: Vec<&str> = every()
        .filter(|e| e.name.contains(&low))
        .map(|e| e.name)
        .chain(
            model::DIARIZER
                .iter()
                .map(speaker_name)
                .filter(|n| n.contains(&low)),
        )
        .collect();
    if near.is_empty() {
        near = model::CATALOG
            .iter()
            .filter(|e| e.label.eq_ignore_ascii_case(m) || e.key.eq_ignore_ascii_case(m))
            .map(|e| e.name)
            .collect();
    }
    match near.as_slice() {
        [one] => format!("no model {m}; did you mean {one}? (piquito-cli models lists them)"),
        _ => format!("no model {m} (piquito-cli models lists them)"),
    }
}

/// The catalog's models, then the retired ones
fn every() -> impl Iterator<Item = &'static model::Entry> {
    model::CATALOG
        .iter()
        .chain(model::RETIRED.iter().map(|r| &r.entry))
}

/// The catalog, each model's download here and whether it is here, the one
/// in use, and one that takes a language's recordings from it ("in use for
/// ja": model::others)
fn models() -> Result<i32, String> {
    let data = model::data_dir().ok_or("no data folder for the app on this system")?;
    let s = model::load_settings(&data);
    let using = model::usable(&data, &s);
    let others = using
        .as_deref()
        .map_or(Vec::new(), |u| model::others(&data, &s, u));
    let dir = data.join("models");
    let (here, refused) = (editions::Device::this(), editions::Refusals::read(&dir));
    // each column as wide as its widest entry and two spaces, so that a long
    // name (cohere-transcribe-2.0-nano, 26 letters) runs into no label; NAME
    // is what -m and download take
    let mut rows: Vec<[String; 5]> =
        vec![["NAME", "IN THE APP", "ABOUT", "SIZE", "STATE"].map(String::from)];
    for e in every() {
        let (whole, ne) = (model::have(&dir, e), neural(&dir, e));
        let editions = match (whole, ne) {
            (true, true) => format!(" ({NPU} and CPU)"),
            (false, true) => format!(" ({NPU})"),
            (true, false)
                if cfg!(any(
                    target_os = "macos",
                    all(windows, target_arch = "aarch64")
                )) =>
            {
                // a Mac's whole model runs on its GPU where that is an M5's or later
                format!(" ({})", if here.gpu { "GPU" } else { "CPU" })
            }
            _ => String::new(),
        };
        let in_use = using.as_deref().is_some_and(|u| {
            model::same_file(u, &model::file_in(&dir, e))
                || model::same_file(u, &model::slim_in(&dir, e))
        }) || (using.is_none() && ne && s.model.as_deref() == Some(e.name));
        let state = if !whole && !ne {
            "not downloaded".to_string()
        } else if in_use {
            format!("in use{editions}")
        } else if let Some((l, _)) = others.iter().find(|(_, p)| {
            model::same_file(p, &model::file_in(&dir, e))
                || model::same_file(p, &model::slim_in(&dir, e))
        }) {
            format!("in use for {l}{editions}")
        } else {
            format!("downloaded{editions}")
        };
        rows.push([
            e.name.into(),
            e.label.into(),
            e.about.into(),
            mb(download_here(e, here, &refused)),
            state,
        ]);
    }
    // the speaker model, --speakers': one for every speech model
    if let Some(d) = model::DIARIZER {
        let state = if model::Wanted::diarizer(&dir, &d).here() {
            "downloaded"
        } else {
            "not downloaded"
        };
        rows.push([
            speaker_name(&d).into(),
            "Speakers".into(),
            "for --speakers".into(),
            mb(d.model.bytes),
            state.into(),
        ]);
    }
    let w = |i: usize| rows.iter().map(|r| r[i].chars().count()).max().unwrap_or(0) + 2;
    let (name, label, about, size) = (w(0), w(1), w(2), w(3) - 2);
    for [n, l, a, m, state] in &rows {
        println!("{n:<name$}{l:<label$}{a:<about$}{m:>size$}  {state}");
    }
    if let Some(own) = s.model_file.as_ref().filter(|p| p.is_file()) {
        println!("{:<name$}{}  in use", "your own file", own.display());
    }
    Ok(0)
}

/// The bytes of e's edition this device downloads: editions::choose's, the
/// window's for Manage models and the setup screen, its model file and its
/// encoder. The whole file's size (792 MB for GigaAM) was given on a Mac,
/// whose download is the Core ML edition's 718 MB.
fn download_here(e: &model::Entry, d: &editions::Device, r: &editions::Refusals) -> u64 {
    let ed = editions::choose(e, d, r);
    ed.model.bytes + ed.encoder.as_ref().map_or(0, |p| p.bytes)
}

/// A size in megabytes, as the models list gives it
fn mb(bytes: u64) -> String {
    format!("{} MB", (bytes as f64 / 1e6).round())
}

/// A model downloaded into the app's models folder, as the window does it:
/// resuming what a stopped one kept, trying again, and checked against its
/// size and SHA-256. The app then uses it if it had none.
fn fetch(m: &str, cpu: bool, to: Option<PathBuf>) -> Result<i32, String> {
    if let Some(d) = speaker_model(m) {
        return fetch_speakers(&d, to);
    }
    let e = entry(m)?;
    let data = model::data_dir().ok_or("no data folder for the app on this system")?;
    let dir = to.clone().unwrap_or_else(|| data.join("models"));
    // here and the catalog's, by its record (editions::have): a copy kept
    // for a bench is the one the catalog names, or is downloaded again
    let current = |p: &model::Part| editions::have(&dir, p) == editions::Have::Current;
    // on a Mac, as the iOS app has it: the model file without its encoder
    // and its Core ML encoder, 559 MB for v2 where the whole is 624, the
    // encoder on the Neural Engine (3x the CPU's speed on an M4 Pro,
    // AliceBench); --cpu, or anywhere else, the whole model
    // elsewhere, as the app has it on Windows on Arm: the edition it picks
    // for this PC's NPU (editions::choose, none where the catalog has no
    // graph for its Hexagon generation or the NPU's check failed here), its
    // model file without an encoder and the graph, side by side, so that
    // --npu runs with no step by hand; --cpu, or with none picked, the
    // whole model
    let npu = (!cfg!(target_os = "macos") && !cpu)
        .then(|| editions::choose(e, editions::Device::this(), &editions::Refusals::read(&dir)))
        .filter(|ed| ed.npu());
    // a Snapdragon whose NPU didn't answer (QNN's libraries not beside
    // piquito-cli, or the NPU asleep) gets the whole model, and is told
    #[cfg(all(windows, target_arch = "aarch64"))]
    {
        let npus = e.editions.iter().any(|ed| ed.npu());
        if npu.is_none() && !cpu && npus && model::chip().is_none() {
            let why = no_npu_here();
            eprintln!("piquito-cli: {why}, so this downloads the model for the CPU");
        }
    }
    if let Some(ed) = npu {
        let parts = [Some(&ed.model), ed.encoder.as_ref()];
        let missing: Vec<&model::Part> = parts
            .into_iter()
            .flatten()
            .filter(|p| !current(p))
            .collect();
        if !missing.is_empty() {
            fs::create_dir_all(&dir)
                .map_err(|err| format!("couldn't make {}: {err}", dir.display()))?;
            for p in missing {
                fetch_file(&model::Wanted::part(&dir, e, p))?;
            }
            editions::settle(&dir, e)?;
        }
        if to.is_none() {
            use_if_none(&data, e)?;
        }
        println!("{}", dir.join(ed.model.file).display());
        return Ok(0);
    }
    // the Neural Engine's edition only on a Mac whose chip runs one
    // (model::neural) and whose GPU doesn't outrun it; anywhere else, the
    // whole model
    let cpu = cpu || !model::neural() || editions::Device::this().gpu_first;
    let ne = e.coreml();
    let here = if cpu {
        current(e.whole())
    } else {
        ne.is_some_and(|ne| current(&ne.model) && ne.encoder.as_ref().is_some_and(current))
    };
    let at = if cpu {
        model::file_in(&dir, e)
    } else {
        model::slim_in(&dir, e)
    };
    if !here {
        fs::create_dir_all(&dir)
            .map_err(|err| format!("couldn't make {}: {err}", dir.display()))?;
        if cpu {
            fetch_file(&model::Wanted::part(&dir, e, e.whole()))?;
        } else {
            let ne = ne.ok_or_else(|| format!("{} has no Neural Engine edition", e.name))?;
            if !current(&ne.model) {
                fetch_file(&model::Wanted::part(&dir, e, &ne.model))?;
            }
            let enc = ne
                .encoder
                .as_ref()
                .ok_or("a Neural Engine edition without its encoder")?;
            if !current(enc) {
                let got = fetch_file(&model::Wanted::part(&dir, e, enc))?;
                unpack(&got, &model::encoder_in(&dir, e))?;
            }
        }
        // a file that replaced an older one, put in place: nothing here holds it
        editions::settle(&dir, e)?;
    }
    // here already, from the window or a copy: in use, too, if none is, as
    // one just downloaded is (with no settings, the model there was "no
    // model yet" after a download of it said where it was); not one put
    // elsewhere with --to
    if to.is_none() {
        use_if_none(&data, e)?;
    }
    println!("{}", at.display());
    Ok(0)
}

/// Why no graph for this PC's NPU is beside the model file at path, in
/// dir, in plain words (encoder, on Windows on Arm): no NPU that answered
/// here; not downloaded yet, where the catalog has one that runs here and
/// download fetches it; one whose check failed on this PC
/// (editions::Refusals); or none in the catalog for this NPU.
#[cfg_attr(not(all(windows, target_arch = "aarch64")), allow(dead_code))]
fn no_graph(dir: &Path, path: &Path) -> String {
    let e = model::CATALOG.iter().find(|e| {
        model::same_file(&model::file_in(dir, e), path)
            || (e.slim().is_some() && model::same_file(&model::slim_in(dir, e), path))
    });
    let Some(e) = e else {
        return format!("no graph for this PC's NPU is beside {}", path.display());
    };
    if model::chip().is_none() {
        return no_npu_here();
    }
    let d = editions::Device::this();
    if editions::choose(e, d, &editions::Refusals::read(dir)).npu() {
        format!(
            "the graph for this PC's NPU isn't downloaded: piquito-cli download {} downloads it",
            e.name
        )
    } else if e
        .editions
        .iter()
        .any(|ed| ed.npu() && editions::fit(ed, d) > 0)
    {
        format!(
            "{}'s graph for this PC's NPU failed its check here before, so it runs on the CPU",
            e.name
        )
    } else {
        format!("the catalog has no graph of {} for this PC's NPU", e.name)
    }
}

/// No NPU answered here (model::chip): QNN's libraries aren't beside
/// piquito-cli, or the NPU is asleep (x2elite in Modern Standby,
/// 2026-12-16). Not "no graph in the catalog", which a Snapdragon whose
/// graphs the catalog has would otherwise be told.
#[cfg_attr(not(all(windows, target_arch = "aarch64")), allow(dead_code))]
fn no_npu_here() -> String {
    "no NPU answered on this PC (PIQUITO_QNN_LOG=1 says why)".to_string()
}

/// The Core ML encoder out of its archive (model::unpack_encoder), saying so.
fn unpack(archive: &Path, dst: &Path) -> Result<(), String> {
    let show = std::io::stderr().is_terminal();
    if show {
        status("unpacking the Neural Engine's encoder");
    }
    let r = model::unpack_encoder(archive, dst);
    if show {
        status("");
    }
    r
}

/// One file downloaded and checked, saying how it goes; its path.
fn fetch_file(w: &model::Wanted) -> Result<PathBuf, String> {
    let job = Arc::new(download::Job::for_file(w));
    let (tx, rx) = std::sync::mpsc::channel();
    let show = std::io::stderr().is_terminal();
    // The window tries again for as long as it is open, where a person sees
    // it and can stop it; a command line in a script could wait forever (a
    // sandbox's TLS that failed the same way every try ran it until killed,
    // 2026-10-24). So after TRIES failures in a row with no bytes between
    // them, about a minute of waits (2, 4, 8, 16 s), it stops, keeping what
    // it has for the next `download` to go on from.
    const TRIES: u32 = 5;
    let failed = Arc::new(AtomicU32::new(0));
    let (fails, stop) = (failed.clone(), job.clone());
    job.start_file(
        w.clone(),
        move |s| match s.step {
            // each failure once, not again as its next try starts
            "failed" if !s.trying => {
                let n = if s.retry {
                    fails.fetch_add(1, Ordering::Relaxed) + 1
                } else {
                    0
                };
                let again = s.retry && n < TRIES;
                if s.retry && !again {
                    stop.ctl.pause.store(true, Ordering::Relaxed);
                }
                // the last failure is the error fetch returns, said once
                if again {
                    if show {
                        status("");
                    }
                    eprintln!(
                        "{} (trying again)",
                        s.problem.as_ref().map(|p| p.line()).unwrap_or_default()
                    )
                }
            }
            "failed" => {}
            step => {
                // bytes came: the count starts again
                if step == "downloading" || step == "checking" {
                    fails.store(0, Ordering::Relaxed);
                }
                if show {
                    status(&format!(
                        "{} {}: {} of {} MB",
                        s.step,
                        s.name,
                        s.got / 1_000_000,
                        s.total / 1_000_000
                    ));
                }
            }
        },
        move |p| {
            let _ = tx.send(p);
        },
    );
    while job.alive() {
        std::thread::sleep(Duration::from_millis(100));
    }
    if show {
        status("");
    }
    let path = rx.try_recv().map_err(|_| {
        let line = job.state().problem.map(|p| p.line()).unwrap_or_default();
        if failed.load(Ordering::Relaxed) >= TRIES {
            format!(
                "{line}\n{TRIES} tries in a row failed; `piquito-cli download {}` again \
                 goes on from where this stopped",
                w.name
            )
        } else {
            line
        }
    })?;
    Ok(path)
}

/// e, just downloaded or here already, as the app's model: where it has
/// none, or where the one it has transcribes one language that e covers and
/// takes from e once both are here (editions::beside), as the window has it
/// after Add a model. Haas downloaded first, then nano, left Haas with every
/// recording, English in Japanese letters (1.2.0 rc1).
fn use_if_none(data: &Path, e: &model::Entry) -> Result<(), String> {
    let mut s = model::load_settings(data);
    if s.model_file.is_none() && takes_over(s.model.as_deref(), e) {
        s.model = Some(e.name.to_string());
        s.alone = false;
        model::save_settings(data, &s)?;
    }
    Ok(())
}

/// Whether e is to be the model in use after now (use_if_none)
fn takes_over(now: Option<&str>, e: &model::Entry) -> bool {
    now.is_none_or(|now| {
        editions::beside(model::CATALOG, e)
            .iter()
            .any(|(_, o)| o.name == now)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A download is the model in use where there is none, and where the one
    /// in use is of one language that it covers; never another way round.
    #[test]
    fn a_general_model_takes_over_from_one_of_a_language() {
        let e = |n| entry(n).unwrap();
        let (nano, haas) = (e("cohere-transcribe-2.0-nano"), e("haas-ja-v1.5"));
        assert!(takes_over(None, haas));
        assert!(takes_over(Some(haas.name), nano));
        assert!(!takes_over(Some(nano.name), haas));
        assert!(!takes_over(Some(nano.name), e("parakeet-ultra")));
        // Ultra has no Japanese to give Haas
        assert!(!takes_over(Some(haas.name), e("parakeet-ultra")));
    }

    /// --cpu and --gpu take the whole model where it is beside the NPU
    /// edition's file, and the file as it is where it is not, or is no
    /// catalog model's.
    #[test]
    fn whole_model_beside_a_slim_one() {
        let dir = std::env::temp_dir().join(format!("piquito-cli-whole-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let e = model::CATALOG
            .iter()
            .find(|e| e.slim().is_some())
            .expect("a catalog model with an NPU's edition");
        let (slim, whole) = (model::slim_in(&dir, e), model::file_in(&dir, e));
        fs::write(&slim, b"slim").unwrap();
        assert_eq!(whole_beside(slim.clone()), slim);
        fs::write(&whole, b"whole").unwrap();
        assert_eq!(whole_beside(slim.clone()), whole);
        assert_eq!(whole_beside(whole.clone()), whole);
        let own = dir.join("my-own.pkf");
        fs::write(&own, b"own").unwrap();
        assert_eq!(whole_beside(own.clone()), own);
        let _ = fs::remove_dir_all(&dir);
    }

    /// models gives the download of the edition chosen for the device: on a
    /// Mac a model's Core ML edition, model file and encoder, and the whole
    /// file where that edition is refused there, or on a computer with no
    /// NPU.
    #[test]
    fn models_gives_the_download_here() {
        let mac = editions::Device {
            system: "macos".into(),
            os: (26, 0),
            here: "macos 26.0 test".into(),
            ..Default::default()
        };
        let pc = editions::Device {
            system: "linux".into(),
            cores: 16,
            ..Default::default()
        };
        let none = editions::Refusals::default();
        for e in model::CATALOG.iter() {
            let whole = e.whole().bytes;
            assert_eq!(download_here(e, &pc, &none), whole, "{}", e.name);
            let Some(ne) = e.coreml() else {
                assert_eq!(download_here(e, &mac, &none), whole, "{}", e.name);
                continue;
            };
            let enc = ne.encoder.as_ref().expect("a Core ML edition's encoder");
            assert_eq!(
                download_here(e, &mac, &none),
                ne.model.bytes + enc.bytes,
                "{}",
                e.name
            );
            assert_ne!(download_here(e, &mac, &none), whole, "{}", e.name);
            let refused = editions::Refusals(vec![editions::Refusal {
                model: e.name.into(),
                edition: ne.id.into(),
                encoder: enc.sha256.into(),
                here: mac.here.clone(),
                why: "test".into(),
            }]);
            assert_eq!(download_here(e, &mac, &refused), whole, "{}", e.name);
        }
    }

    /// -m and download take a model's name and nothing else that is not a
    /// file; a short form, a label or a key ends 2 with the model it likely
    /// means, and a word in two names with none.
    #[test]
    fn a_model_by_its_name_alone() {
        for e in every() {
            assert_eq!(entry(e.name).unwrap().name, e.name);
        }
        let nano = "cohere-transcribe-2.0-nano";
        for (m, means) in [
            ("nano", Some(nano)),
            ("NANO", Some(nano)),
            ("Cohere nano", Some(nano)),
            ("cohere-nano", Some(nano)),
            ("ultra", Some("parakeet-ultra")),
            ("0.6b-v2", Some("parakeet-tdt-0.6b-v2")),
            ("gigaam", Some("gigaam-multilingual-v2")),
            // in Parakeet v2's name and GigaAM's
            ("v2", None),
            ("cohere", None),
            ("2.0", None),
        ] {
            let why = entry(m).expect_err(m);
            match means {
                Some(name) => assert!(why.contains(&format!("did you mean {name}?")), "{m}: {why}"),
                None => assert!(!why.contains("did you mean"), "{m}: {why}"),
            }
        }
        assert!(is_file("my.pkf") && is_file("My.PKF") && is_file("models/x"));
        assert!(!is_file(nano) && !is_file("parakeet-tdt-0.6b-v2"));
    }
}
