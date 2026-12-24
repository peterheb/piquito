//! Compiles libpiquito (vendor/piquito, scripts/vendor-piquito.sh) the way its
//! Makefile does: the core, ref and the dispatcher at the family's baseline,
//! and each SIMD backend of the target's family with its own instruction
//! set, so one binary runs on every CPU of the family and picks the fastest
//! backend it can (libpiquito's backend/kernels.c). Then the platform's decoder
//! (AVFoundation on macOS and iOS, Media Foundation on Windows) and the mix
//! that every decoder hands its samples to (native/mix.h). On the Mac and
//! iOS the encoder can also run on the Neural Engine through Core ML
//! (libpiquito's npu/ane.m, as its Makefile's ANE=1 builds it). On Android and
//! Windows on Arm it can run on a Snapdragon's NPU through QNN (npu/qnn.c,
//! QNN=1), in a build with QNN_SDK set. Either reads the slim model file,
//! whose only encoder is the NPU's; elsewhere, and without QNN_SDK, the engine
//! runs on the CPU alone.
//!
//! It also writes the catalog from libpiquito's models.json, the models the app
//! offers with their editions, which model.rs includes (catalog, below).
//!
//! Everything goes into one archive, and the system's libraries come after
//! it. GNU ld reads each archive once, left to right, taking only what
//! resolves a reference it has already seen; within one archive it keeps
//! resolving until nothing new turns up.

use std::env;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

const CORE: &[&str] = &[
    "model.c",
    "env.c",
    "os.c",
    "pool.c",
    "mel.c",
    "encoder.c",
    "decoder.c",
    "tokens.c",
    "asr.c",
    "transcribe.c",
    "vad.c",
    "segment.c",
    "wav.c",
    "resample.c",
    "captions.c",
    "language.c",
    "sentences.c",
    // where the model likely failed: speech with no words, too few, a loop
    "marks.c",
    // the encoder's passes, which the diarizer's encoder runs too
    "passes.c",
    // who speaks when (Nemotron 3 Diarization), and which speaker said each
    // word
    "diar.c",
    "speakers.c",
    // a recording's short speakers held out of the diarizer's numbers
    // (pk_diar_run_held)
    "hold.c",
    // the speaker embedder (ReDimNet2), and which saved person a speaker
    // is (pk_voice_name)
    "embed.c",
    "voices.c",
    // Cohere Transcribe 2, a recognizer pk_asr hosts beside Parakeet
    // (core/cohere.h): its encoder, its decoder and its word times
    "cohere.c",
    "cohere_encoder.c",
    "cohere_decoder.c",
    "cohere_align.c",
    // Qwen3-ASR and its forced aligner, a third recognizer pk_asr hosts
    // (core/qwen.h); no catalog entry offers its files, but asr.c and
    // gpu.c reach it, so it is in every build
    "qwen.c",
    "qwen_encoder.c",
    "qwen_decoder.c",
    "qwen_text.c",
    // GigaAM Multilingual v2 (core/gigaam.h)
    "gigaam.c",
    // each transcriber's speed here, estimated before any model is
    // downloaded (core/probe.h; probe.rs)
    "probe.c",
];

/// A function in the instructions a backend's assembly names for itself,
/// which its flags say nothing of, as libpiquito's Makefile probes its compiler
/// for them (PROBE_<id>): neon-sve's SVE and I8MM, neon-i8mm's I8MM, and
/// neon-sme's SMOPA in a function that makes ZA its own in streaming mode,
/// which a compiler older than SME's keywords cannot take.
fn probe(name: &str) -> Option<String> {
    let asm = |a: &str| format!("void pk_probe(void) {{ __asm__(\"{a}\"); }}\n");
    match name {
        "neon-sve" => Some(asm(
            r".arch_extension sve\n.arch_extension i8mm\nmovprfx z0, z1\nsmmla z0.s, z1.b, z2.b",
        )),
        "neon-i8mm" => Some(asm(r".arch_extension i8mm\nsmmla v0.4s, v1.16b, v2.16b")),
        "neon-sme" => Some(
            r#"__arm_new("za") __arm_locally_streaming void pk_probe(void) { __asm__("smopa za0.s, p0/m, p0/m, z0.b, z1.b"); }
"#
            .to_string(),
        ),
        _ => None,
    }
}

/// Whether this compiler takes a backend's probe, under the backend's
/// flags; a backend it doesn't is left out.
fn assembles(os: &str, root: &Path, name: &str, flags: &[&str], src: &str) -> bool {
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join(format!("probe-{name}"));
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join("probe.c");
    let mut b = base(os, root);
    for f in flags {
        b.flag(f);
    }
    std::fs::write(&file, src).is_ok()
        && b.out_dir(&dir)
            .file(&file)
            .cargo_warnings(false)
            .try_compile_intermediates()
            .is_ok()
}

// libpiquito's versions, which build.rs compares and the app's tests hold to
// their cases
#[path = "src/needs.rs"]
mod needs;

/// The version of the libpiquito vendored, core/piquito.h's PIQUITO_VERSION, which
/// a model's or an edition's `needs` in models.json is held to
fn engine_version(root: &Path) -> [u64; 3] {
    let h =
        std::fs::read_to_string(root.join("core/piquito.h")).expect("libpiquito's core/piquito.h");
    h.lines()
        .find_map(|l| {
            let mut w = l.split_whitespace();
            (w.next() == Some("#define") && w.next() == Some("PIQUITO_VERSION"))
                .then(|| w.next())
                .flatten()
        })
        .and_then(|v| needs::version(v.trim_matches('"')))
        .expect(
            "core/piquito.h: PIQUITO_VERSION, major.minor.patch, a pre-release's suffix after it",
        )
}

/// compiler-rt's builtins for the Mac, libclang_rt.osx.a, from the runtime
/// folder of the clang that cc compiles with (main says why). Not bundled
/// into the library crate: the binaries' link takes only the member that
/// resolves something, here __isPlatformVersionAtLeast's.
fn link_clang_runtime() {
    let dir = cc::Build::new()
        .get_compiler()
        .to_command()
        .arg("--print-runtime-dir")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| PathBuf::from(s.trim()))
        .filter(|d| d.join("libclang_rt.osx.a").is_file());
    match dir {
        Some(d) => {
            println!("cargo:rustc-link-search=native={}", d.display());
            println!("cargo:rustc-link-lib=static:-bundle=clang_rt.osx");
        }
        None => println!(
            "cargo:warning=libpiquito: no libclang_rt.osx.a in this compiler's runtime folder; a build for macOS under 15 will not link"
        ),
    }
}

/// A model's consts' name: its name in capitals, parakeet-tdt-0.6b-v2's
/// PARAKEET_TDT_0_6B_V2
fn ident(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect()
}

/// The models of a catalog in models.json's form that the app offers, as
/// consts: for each, its editions in the file's order (PARAKEET_TDT_0_6B_V2,
/// ident) and its languages (PARAKEET_TDT_0_6B_V2_LANGUAGES), none for a
/// catalog that names none. Returns their names.
///
/// It offers what piquito-c picks unasked (core/editions.c's may, unnamed):
/// a model that transcribes, stable, that this engine loads, and of its
/// editions the stable ones this engine loads. An edition's status is its
/// own, absent meaning stable; its needs are its own, else its model's. The
/// rest, a preview or a diarizer or a model for a later libpiquito, `piquito-c
/// models --all` lists and the app never sees. A runtime this doesn't know
/// stops the build, since the app would offer an edition it can't run; so
/// does a model offered without its CPU edition, which every model falls
/// back to.
fn offered(src: &str, v: &serde_json::Value, engine: [u64; 3], rs: &mut String) -> Vec<String> {
    use serde_json::Value;
    let s = |v: &Value, what: &str| -> String {
        v.as_str()
            .unwrap_or_else(|| panic!("{src}: {what} isn't a string"))
            .to_string()
    };
    let part = |p: &Value| {
        let bytes = p["bytes"]
            .as_u64()
            .unwrap_or_else(|| panic!("{src}: a file's bytes"));
        let (file, sha) = (s(&p["file"], "a file"), s(&p["sha256"], "a sha256"));
        format!("Part {{ file: {file:?}, bytes: {bytes}, sha256: {sha:?} }}")
    };
    let system = |v: &Value| {
        let n: Vec<u64> = v
            .as_array()
            .unwrap_or_else(|| panic!("{src}: a system's version"))
            .iter()
            .map(|n| {
                n.as_u64()
                    .unwrap_or_else(|| panic!("{src}: a version's number"))
            })
            .collect();
        format!("({}, {})", n[0], n[1])
    };
    // what this engine loads: needs, where given, no later than it
    let loads = |needs: Option<&Value>, what: &str| {
        needs.is_none_or(|n| {
            needs::version(&s(n, what)).unwrap_or_else(|| panic!("{src}: {what} isn't a version"))
                <= engine
        })
    };
    let mut names = Vec::new();
    for m in v["models"]
        .as_array()
        .unwrap_or_else(|| panic!("{src}: models"))
    {
        let name = s(&m["name"], "a model's name");
        let needs = m.get("needs");
        if m["task"].as_str() != Some("transcribe")
            || m["status"].as_str() != Some("stable")
            || !loads(needs, &format!("{name}'s needs"))
        {
            continue;
        }
        let upper = ident(&name);
        let _ = writeln!(rs, "pub const {upper}: &[Edition] = &[");
        let mut cpu = false;
        for ed in m["editions"]
            .as_array()
            .unwrap_or_else(|| panic!("{src}: {name}'s editions"))
        {
            let id = s(&ed["id"], "an edition's id");
            let stable = ed
                .get("status")
                .is_none_or(|t| t.as_str() == Some("stable"));
            if !stable || !loads(ed.get("needs").or(needs), &format!("{name}'s {id}'s needs")) {
                continue;
            }
            let r = &ed["runtime"];
            let runtime = match r["kind"].as_str() {
                Some("cpu") => {
                    cpu = true;
                    "Runtime::Cpu".to_string()
                }
                Some("coreml") => format!(
                    "Runtime::CoreMl {{ macos: {}, ios: {} }}",
                    system(&r["macos"]),
                    system(&r["ios"])
                ),
                Some("qnn") => {
                    let systems: Vec<String> = r["systems"]
                        .as_array()
                        .unwrap_or_else(|| panic!("{src}: a QNN edition's systems"))
                        .iter()
                        .map(|x| s(x, "a system"))
                        .collect();
                    // the SHA-256 another chip of its Hexagon is held to
                    // before its first run there (npucheck.rs)
                    let check = r["check"].as_str().map(str::to_string);
                    format!(
                        "Runtime::Qnn {{ chip: {:?}, systems: &{systems:?}, check: {check:?} }}",
                        s(&r["chip"], "a chip")
                    )
                }
                k => panic!("{src}: {name}'s {id} runs on {k:?}, which the app doesn't know"),
            };
            let encoder = ed
                .get("encoder")
                .map_or("None".to_string(), |p| format!("Some({})", part(p)));
            // the GiB a device must report for editions::recommend to count
            // the edition fast; 0 for any
            let fast_memory = ed.get("fast_memory").and_then(Value::as_u64).unwrap_or(0);
            let _ = writeln!(
                rs,
                "    // {}\n    Edition {{ id: {id:?}, runtime: {runtime}, model: {}, encoder: {encoder}, fast_memory: {fast_memory} }},",
                s(&ed["about"], "an edition's about"),
                part(&ed["model"]),
            );
        }
        assert!(
            cpu,
            "{src}: {name} would be offered without its CPU edition"
        );
        let languages: Vec<String> = m
            .get("languages")
            .map(|l| {
                l.as_array()
                    .unwrap_or_else(|| panic!("{src}: {name}'s languages"))
                    .iter()
                    .map(|c| s(c, "a language"))
                    .collect()
            })
            .unwrap_or_default();
        // the languages it is offered for: its file's, less those models.json
        // withholds (each with the measurement that says why, which
        // libpiquito's tools/catalog.py checks), as libpiquito's core/editions.c
        // passes over them
        let withheld = m.get("withheld").and_then(Value::as_object);
        let languages: Vec<String> = languages
            .into_iter()
            .filter(|l| withheld.is_none_or(|w| !w.contains_key(l)))
            .collect();
        // its rows, a language's error rate as a fraction on a public set
        let measured: Vec<String> = m
            .get("measured")
            .and_then(Value::as_object)
            .map(|rows| {
                rows.iter()
                    .map(|(lang, row)| {
                        let rate = row
                            .get("wer")
                            .or(row.get("cer"))
                            .and_then(Value::as_f64)
                            .unwrap_or_else(|| panic!("{src}: {name}'s rate for {lang}"));
                        format!("({lang:?}, {rate:?})")
                    })
                    .collect()
            })
            .unwrap_or_default();
        // and on everyday recordings, a language's error rate as a fraction,
        // and its accuracy units there (meter, which libpiquito's
        // tools/catalog.py writes from them and checks): what
        // editions::recommend and the list's meter go by
        let everyday: Vec<String> = m
            .get("everyday")
            .and_then(Value::as_object)
            .map(|rates| {
                rates
                    .iter()
                    .map(|(lang, rate)| {
                        let rate = rate
                            .as_f64()
                            .unwrap_or_else(|| panic!("{src}: {name}'s everyday rate for {lang}"));
                        format!("({lang:?}, {rate:?})")
                    })
                    .collect()
            })
            .unwrap_or_default();
        let units: Vec<String> = m
            .get("meter")
            .and_then(Value::as_object)
            .map(|meter| {
                meter
                    .iter()
                    .map(|(lang, row)| {
                        let units = row
                            .get("units")
                            .and_then(Value::as_u64)
                            .filter(|&u| u <= 5)
                            .unwrap_or_else(|| panic!("{src}: {name}'s units for {lang}"));
                        format!("({lang:?}, {units})")
                    })
                    .collect()
            })
            .unwrap_or_default();
        // its real-time factor on each class of device (editions::Class's
        // order), 0 for a class with none
        let speed: Vec<String> = [
            "npu-coreml",
            "npu-qnn",
            "gpu",
            "cpu-computer",
            "cpu-small",
            "cpu-phone",
        ]
        .iter()
        .map(|class| {
            let x = m
                .get("speed")
                .and_then(|s| s.get(class))
                .map_or(0.0, |row| {
                    row.get("x")
                        .and_then(Value::as_f64)
                        .unwrap_or_else(|| panic!("{src}: {name}'s speed on {class}"))
                });
            format!("{x:?}")
        })
        .collect();
        let released = m
            .get("released")
            .map_or(String::new(), |r| s(r, "a release"));
        // its family, which Manage models finds its other size by, and its
        // vendor, which the window names beside its release
        let family = m.get("family").map_or(String::new(), |f| s(f, "a family"));
        let by = m.get("by").map_or(String::new(), |b| s(b, "a vendor"));
        // the version a new model came in and the languages the start screen
        // names it to (announce, which libpiquito's tools/catalog.py holds to
        // the languages it is offered for); "" and none for a model without
        let announce = m.get("announce");
        let since = announce
            .and_then(|a| a.get("since"))
            .map_or(String::new(), |v| s(v, "a version"));
        let announced: Vec<String> = announce
            .and_then(|a| a.get("languages"))
            .and_then(Value::as_array)
            .map(|l| l.iter().map(|c| s(c, "a language")).collect())
            .unwrap_or_default();
        let _ = writeln!(
            rs,
            "];\npub const {upper}_LANGUAGES: &[&str] = &{languages:?};\n\
             pub const {upper}_ANNOUNCE_SINCE: &str = {since:?};\n\
             pub const {upper}_ANNOUNCE: &[&str] = &{announced:?};\n\
             pub const {upper}_MEASURED: &[(&str, f64)] = &[{}];\n\
             pub const {upper}_RELEASED: &str = {released:?};\n\
             pub const {upper}_FAMILY: &str = {family:?};\n\
             pub const {upper}_BY: &str = {by:?};\n\
             pub const {upper}_EVERYDAY: &[(&str, f64)] = &[{}];\n\
             pub const {upper}_UNITS: &[(&str, u8)] = &[{}];\n\
             pub const {upper}_SPEED: [f64; 6] = [{}];\n",
            measured.join(", "),
            everyday.join(", "),
            units.join(", "),
            speed.join(", "),
        );
        names.push(name);
    }
    names
}

/// The catalog's models and editions, from libpiquito's models.json, which
/// `piquito-c models` reads too, so the library and the app offer the same
/// files: offered's consts, which model.rs's CATALOG gives with what the
/// window says of each model; MODELS, their names, which a test holds
/// CATALOG to; and DEFAULT_BASE, where the files are.
fn catalog(json: &Path, engine: [u64; 3], out: &Path) {
    let text = std::fs::read_to_string(json).expect("libpiquito's models.json");
    let v: serde_json::Value = serde_json::from_str(&text).expect("models.json isn't JSON");
    let mut rs = String::new();
    let _ = writeln!(
        rs,
        "// build.rs's, from libpiquito's models.json: change that, not this\n"
    );
    let _ = writeln!(
        rs,
        "pub const DEFAULT_BASE: &str = {:?};\n",
        v["base"]
            .as_str()
            .expect("models.json: base isn't a string")
    );
    let names = offered("models.json", &v, engine, &mut rs);
    let _ = writeln!(rs, "#[cfg(test)]\npub const MODELS: &[&str] = &{names:?};");
    diarizer(
        "models.json",
        &v,
        engine,
        &mut rs,
        "diarize",
        "DIARIZER",
        "PIQUITO_DIARIZER_PREVIEW",
    );
    // the speaker embedder, fetched with the diarizer, for speakers
    // recognized across recordings (voices.rs)
    diarizer(
        "models.json",
        &v,
        engine,
        &mut rs,
        "embed",
        "EMBEDDER",
        "PIQUITO_EMBEDDER_PREVIEW",
    );
    credits("models.json", &v, &mut rs);
    std::fs::write(out, rs).expect("OUT_DIR/catalog.rs");
}

/// The catalog's stable models and the models their files include, each
/// once, with its credit, as CREDITS: the JSON About's Models lists (name,
/// task, by, license, license_url, source; changes and notice where it has
/// them). A model without one of the first six stops the build, so none is
/// offered that About doesn't credit.
fn credits(src: &str, v: &serde_json::Value, rs: &mut String) {
    let mut out: Vec<serde_json::Value> = Vec::new();
    let mut add = |m: &serde_json::Value, of: &str| {
        let mut c = serde_json::Map::new();
        for key in ["name", "task", "by", "license", "license_url", "source"] {
            let s = m[key]
                .as_str()
                .unwrap_or_else(|| panic!("{src}: {of}: no {key}, which About shows"));
            c.insert(key.into(), s.into());
        }
        for key in ["changes", "notice"] {
            if let Some(s) = m[key].as_str() {
                c.insert(key.into(), s.into());
            }
        }
        if !out.iter().any(|o| o["name"] == c["name"]) {
            out.push(c.into());
        }
    };
    for m in v["models"].as_array().expect("models.json: models") {
        if m["status"] != "stable" {
            continue;
        }
        let name = m["name"].as_str().unwrap_or("a model");
        add(m, name);
        for inc in m["includes"].as_array().into_iter().flatten() {
            add(inc, name);
        }
    }
    let json = serde_json::Value::from(out).to_string();
    let _ = writeln!(rs, "pub const CREDITS: &str = {json:?};");
}

/// The diarizer the app offers, as DIARIZER: the first diarize entry of a
/// catalog in models.json's form that is stable and that this engine loads
/// (the approved design's default diarizer), with its licence and its CPU
/// edition's file; None where there is none. With PIQUITO_DIARIZER_PREVIEW
/// set, the first one whatever its status and needs: for building speakers
/// into the app (PKT-27) before the entry goes stable with the engine that
/// loads it. A release is built without it. The same for the speaker
/// embedder, its task "embed", as EMBEDDER, with PIQUITO_EMBEDDER_PREVIEW.
fn diarizer(
    src: &str,
    v: &serde_json::Value,
    engine: [u64; 3],
    rs: &mut String,
    task: &str,
    konst: &str,
    preview: &str,
) {
    let any = env::var_os(preview).is_some();
    let s = |v: &serde_json::Value, what: &str| -> String {
        v.as_str()
            .unwrap_or_else(|| panic!("{src}: {what} isn't a string"))
            .to_string()
    };
    let found = v["models"]
        .as_array()
        .unwrap_or_else(|| panic!("{src}: models"))
        .iter()
        .find(|m| {
            m["task"].as_str() == Some(task)
                && (any
                    || (m["status"].as_str() == Some("stable")
                        && m.get("needs").is_none_or(|n| {
                            needs::version(&s(n, "a diarizer's needs"))
                                .unwrap_or_else(|| panic!("{src}: a diarizer's needs"))
                                <= engine
                        })))
        });
    let Some(m) = found else {
        let _ = writeln!(rs, "pub const {konst}: Option<Diarizer> = None;");
        return;
    };
    let name = s(&m["name"], "a diarizer's name");
    let cpu = m["editions"]
        .as_array()
        .unwrap_or_else(|| panic!("{src}: {name}'s editions"))
        .iter()
        .find(|ed| ed["runtime"]["kind"].as_str() == Some("cpu"))
        .unwrap_or_else(|| panic!("{src}: {name} has no CPU edition"));
    let p = &cpu["model"];
    let _ = writeln!(
        rs,
        "pub const {konst}: Option<Diarizer> = Some(Diarizer {{ name: {name:?}, license: {:?}, \
         model: Part {{ file: {:?}, bytes: {}, sha256: {:?} }} }});",
        s(&m["license"], "a diarizer's license"),
        s(&p["file"], "a file"),
        p["bytes"]
            .as_u64()
            .unwrap_or_else(|| panic!("{src}: a file's bytes")),
        s(&p["sha256"], "a sha256"),
    );
}

/// libpiquito's made-up catalog for the rules (tests/editions-rules.json),
/// through offered as models.json goes: what the app offers of it, for the
/// test that holds the app to tests/editions-rules.tsv (editions.rs),
/// RULES, each model it offers with its editions, languages, rows,
/// release, everyday rates, units and speeds
fn rules(json: &Path, engine: [u64; 3], out: &Path) {
    let text = std::fs::read_to_string(json).expect("libpiquito's tests/editions-rules.json");
    let v: serde_json::Value =
        serde_json::from_str(&text).expect("tests/editions-rules.json isn't JSON");
    let mut rs = String::new();
    let _ = writeln!(
        rs,
        "// build.rs's, from libpiquito's tests/editions-rules.json: change that, not this\n"
    );
    let names = offered("tests/editions-rules.json", &v, engine, &mut rs);
    let _ = writeln!(
        rs,
        "/// a model: name, editions, languages, rows, release, everyday rates,\n\
         /// units and speeds\n\
         pub type Rule = (\n    &'static str,\n    &'static [Edition],\n    &'static [&'static str],\n    \
         &'static [(&'static str, f64)],\n    &'static str,\n    &'static [(&'static str, f64)],\n    \
         &'static [(&'static str, u8)],\n    [f64; 6],\n);\n\n\
         pub const RULES: &[Rule] = &["
    );
    for n in &names {
        let u = ident(n);
        let _ = writeln!(
            rs,
            "    ({n:?}, {u}, {u}_LANGUAGES, {u}_MEASURED, {u}_RELEASED, {u}_EVERYDAY, {u}_UNITS, {u}_SPEED),"
        );
    }
    let _ = writeln!(rs, "];");
    std::fs::write(out, rs).expect("OUT_DIR/rules.rs");
}

fn base(os: &str, root: &Path) -> cc::Build {
    let mut b = cc::Build::new();
    // libpiquito's numbers are the same bits on every backend only without
    // contraction, and it is slow without optimization, debug build or not.
    // Without errno, sqrtf is the CPU's square root instruction (the same
    // correctly rounded bits) and not a call into libm, whose sqrtf alone
    // held a build on Ubuntu 26.04 to GLIBC_2.43
    b.std("c11")
        .opt_level(3)
        .debug(false)
        .flag("-ffp-contract=off")
        .flag("-fno-math-errno")
        .warnings(false)
        .include(root.join("core"))
        .include(root.join("backend"))
        // the NPU encoders' headers, which core/asr.c and core/encoder.c
        // include in every build, as the Makefile's -Inpu
        .include(root.join("npu"))
        // and the GPU encoders' (gpu/gpu.h), which core/ calls in every build
        .include(root.join("gpu"));
    match os {
        "macos" | "ios" => {
            b.define("_DARWIN_C_SOURCE", None).define("PK_ANE", None);
        }
        "windows" => {
            b.define("_WIN32_WINNT", "0x0A00")
                .define("__USE_MINGW_ANSI_STDIO", "1");
        }
        _ => {
            b.define("_DEFAULT_SOURCE", None)
                .define("_POSIX_C_SOURCE", "200809L");
        }
    }
    b
}

/// The window's translations, which strings.rs chooses among by the system's
/// language: every ui/locales/*.json but English, which the binary has
/// whole, and the pseudo-language, which only a debug build has. None on
/// Android and iOS, whose words are their own (strings.xml, Localizable.xcstrings).
fn locales(dir: &Path, os: &str, out: &Path) {
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut found = vec![];
    if os != "android" && os != "ios" {
        for e in std::fs::read_dir(dir).expect("ui/locales").flatten() {
            let path = e.path();
            let Some(tag) = path
                .file_name()
                .and_then(|n| n.to_str())
                .and_then(|n| n.strip_suffix(".json"))
            else {
                continue;
            };
            if tag != "en" && tag != "en-XA" {
                found.push((tag.to_string(), path.canonicalize().unwrap()));
            }
        }
    }
    found.sort();
    let mut rs = String::from("const LOCALES: &[(&str, &str)] = &[\n");
    for (tag, path) in &found {
        writeln!(
            rs,
            "    ({tag:?}, include_str!({:?})),",
            path.display().to_string()
        )
        .unwrap();
    }
    rs.push_str("];\n");
    std::fs::write(out, rs).expect("OUT_DIR/locales.rs");
}

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let os = env::var("CARGO_CFG_TARGET_OS").unwrap();
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let root = manifest.join("../vendor/piquito");
    println!("cargo:rerun-if-changed=../vendor/piquito");
    println!("cargo:rerun-if-changed=native");
    println!("cargo:rerun-if-env-changed=QNN_SDK");
    println!("cargo:rerun-if-env-changed=PIQUITO_DIARIZER_PREVIEW");
    println!("cargo:rerun-if-env-changed=PIQUITO_EMBEDDER_PREVIEW");
    // the catalog's models the app offers, and those of the made-up one
    // that holds it to the rules (catalog, rules)
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let engine = engine_version(&root);
    catalog(&root.join("models.json"), engine, &out.join("catalog.rs"));
    rules(
        &root.join("tests/editions-rules.json"),
        engine,
        &out.join("rules.rs"),
    );
    locales(
        &manifest.join("../ui/locales"),
        &os,
        &out.join("locales.rs"),
    );
    // Qualcomm's AI Runtime SDK, where QNN_SDK names it: the encoder on a
    // Snapdragon's NPU too (npu/qnn.c), on Android's Arm64 and Windows's.
    // Only its headers are read here; its libraries are loaded at run time
    // (dlopen; LoadLibraryEx on Windows) from the app's own native ones, or
    // the DLLs beside the exe
    let qnn = env::var_os("QNN_SDK")
        .filter(|_| (os == "android" || os == "windows") && arch == "aarch64")
        .map(PathBuf::from);

    let family: Vec<(&str, Vec<&str>)> = match arch.as_str() {
        // neon-dp's three variants, each its C with another int8 product,
        // on its flags as libpiquito's Makefile builds them (libpiquito's
        // backend/neon-dp/CLIMB.md, by date):
        // - neon-sve, a loop of SVE and I8MM assembly (SMMLA): 15 to 16%
        //   over neon-dp on the GB10's ten X925s, 24% on one (2026-11-02);
        //   run only where the system says the CPU has both (core/os.c,
        //   cpu_has).
        // - neon-i8mm, that loop without SVE: test.wav 12.4% the quicker on
        //   the S24 and 21.5% on the S25 (2026-11-07).
        // - neon-dp-a76, SDOT in the Cortex-A76's tile: 8.9% on the Pi 5,
        //   7.0% on Graviton2 (2026-11-08).
        // The last two run only where a probe of the product, on all of
        // the fastest cores at once, finds them 3% the faster, once, by the
        // first model load (backend/kernels.c). Apple's chips get none of
        // the three: they have no SVE, and the probe keeps neon-dp there,
        // the M4's neon-i8mm at 1.119 of its time and neon-dp-a76 at 0.976
        // to 0.977 (2026-11-08), the M5 Ultra's neon-i8mm at 1.173 to 1.190
        // (2026-11-07).
        "aarch64" if os != "macos" && os != "ios" => vec![
            ("neon-sve", vec!["-march=armv8.2-a+dotprod"]),
            ("neon-i8mm", vec!["-march=armv8.2-a+dotprod"]),
            ("neon-dp-a76", vec!["-march=armv8.2-a+dotprod"]),
            ("neon-dp", vec!["-march=armv8.2-a+dotprod"]),
            ("neon", vec!["-march=armv8-a"]),
        ],
        // neon-sme first on the Mac, as libpiquito's Makefile builds it there
        // alone: neon-dp with SME2's SMOPA and FMOPA for its int8 and float
        // products, run where the system says SME2 with a 64-byte streaming
        // vector (core/os.c). The M5 Ultra's test.wav went from 0.183 to
        // 0.173 s, the base M4's from 0.58 to 0.376 s, and the M4 Pro's ten
        // minutes of the diarizer from 2.278 to 1.716 s (libpiquito's
        // backend/neon-dp/CLIMB.md, 2026-11-24).
        "aarch64" if os == "macos" => vec![
            ("neon-sme", vec!["-mcpu=apple-m1+sme2"]),
            ("neon-dp", vec!["-mcpu=apple-m1"]),
            ("neon", vec!["-march=armv8-a"]),
        ],
        // The same on iOS: the A18 has SME2 with a 64-byte streaming
        // vector. On the iPhone 16e, Cohere nano on the Neural Engine took
        // AliceBench's first chapter (640.5 s) from 2.32 s with neon-dp to
        // 2.02-2.20 s, and Parakeet v2 from 2.07 to 1.92 s (libpiquito's
        // backend/neon-dp/CLIMB.md, 2026-12-10). Phones without SME2 keep
        // neon-dp.
        "aarch64" if os == "ios" => vec![
            ("neon-sme", vec!["-mcpu=apple-m1+sme2"]),
            ("neon-dp", vec!["-march=armv8.2-a+dotprod"]),
            ("neon", vec!["-march=armv8-a"]),
        ],
        "aarch64" => vec![
            ("neon-dp", vec!["-march=armv8.2-a+dotprod"]),
            ("neon", vec!["-march=armv8-a"]),
        ],
        "x86_64" => vec![
            (
                "amx-int8",
                vec![
                    "-mavx2",
                    "-mfma",
                    "-mavx512f",
                    "-mavx512vnni",
                    "-mavx512vl",
                    "-mamx-tile",
                    "-mamx-int8",
                ],
            ),
            (
                "avx512-vnni",
                vec!["-mavx2", "-mfma", "-mavx512f", "-mavx512vnni", "-mavx512vl"],
            ),
            ("avx2-vnni", vec!["-mavx2", "-mfma", "-mavxvnni"]),
            ("avx2", vec!["-mavx2", "-mfma"]),
        ],
        _ => vec![],
    };

    // the backends this compiler can build, as libpiquito's Makefile asks
    let mut objects = Vec::new();
    let mut built = Vec::new();
    for (name, flags) in &family {
        let mut b = base(&os, &root);
        if flags
            .iter()
            .all(|f| b.is_flag_supported(f).unwrap_or(false))
            && probe(name).is_none_or(|src| assembles(&os, &root, name, flags, &src))
        {
            for f in flags {
                b.flag(f);
            }
            b.file(root.join("backend").join(name).join("kernels.c"));
            objects.extend(b.compile_intermediates());
            built.push(*name);
        } else {
            println!("cargo:warning=libpiquito: this compiler cannot build {name}; left out");
        }
    }

    // the mix every decoder's samples go through, ffmpeg's too
    objects.extend(
        base(&os, &root)
            .file(manifest.join("native/mix.c"))
            .compile_intermediates(),
    );
    match os.as_str() {
        // the Mac's decoder, which iOS's AVFoundation runs as it is, and the
        // encoder on the Neural Engine
        "macos" | "ios" => {
            objects.extend(
                cc::Build::new()
                    .file(manifest.join("native/decode_macos.m"))
                    .flag("-fobjc-arc")
                    .opt_level(2)
                    .compile_intermediates(),
            );
            objects.extend(
                base(&os, &root)
                    .file(root.join("npu/ane.m"))
                    .flag("-fobjc-arc")
                    .compile_intermediates(),
            );
            // The encoders on the Mac's GPU through Metal 4 (libpiquito's
            // METAL=1), for GPUs with Neural Accelerators (M5 and later) on
            // macOS 26: their shaders are compiled in as source
            // (gpu/kernels_mtl.h), which the system compiles when the GPU is
            // first opened, and keeps. Every other Mac's GPU is declined
            // before that. Not iOS: a GPU stops for an app in the background.
            if os == "macos" {
                let mut metal = base(&os, &root);
                for f in [
                    "mtl_device.m",
                    "mtl_parakeet.m",
                    "mtl_diar.m",
                    "mtl_cohere.m",
                    "mtl_qwen.m",
                    "mtl_gigaam.m",
                ] {
                    metal.file(root.join("gpu").join(f));
                }
                objects.extend(
                    metal
                        .define("PK_METAL", None)
                        .flag("-fobjc-arc")
                        .compile_intermediates(),
                );
            }
            // the Mac App Store copy's bookmarks; an iPhone has no such scope
            if os == "macos" {
                objects.extend(
                    cc::Build::new()
                        .file(manifest.join("native/scoped_macos.m"))
                        .flag("-fobjc-arc")
                        .opt_level(2)
                        .compile_intermediates(),
                );
            }
        }
        "windows" => objects.extend(
            base(&os, &root)
                .file(manifest.join("native/decode_windows.c"))
                .compile_intermediates(),
        ),
        "android" => objects.extend(
            base(&os, &root)
                .file(manifest.join("native/decode_android.c"))
                .compile_intermediates(),
        ),
        _ => {}
    }

    let mut core = base(&os, &root);
    for f in CORE {
        core.file(root.join("core").join(f));
    }
    core.file(root.join("backend/ref/kernels.c"))
        .file(root.join("backend/kernels.c"))
        // what core/ calls for a GPU: the CUDA and Vulkan encoders, or
        // Metal's, where they are built, "no GPU" elsewhere
        .file(root.join("gpu/gpu.c"));
    if os == "macos" {
        core.define("PK_METAL", None);
    }
    // The encoders on a GPU, where libpiquito's Makefile builds them (CUDA=1,
    // VULKAN=1): Linux and Windows, not the Mac (Metal's, above), iOS or Android. gpu.c tries
    // CUDA first, on an NVIDIA GPU from Ampere on, and Vulkan for any GPU
    // CUDA does not take. Neither needs an SDK to build with (gpu/cu_min.h,
    // gpu/vk_min.h) or anything installed to run: the driver's library is
    // opened when a model first asks (dlopen of libcuda.so.1 and
    // libvulkan.so.1; on Windows nvcuda.dll and vulkan-1.dll from System32
    // alone), and a machine without one, or with a GPU its probe finds no
    // faster than the CPU, runs on the CPU. CUDA's kernels are compiled in
    // as PTX (gpu/kernels_ptx.h), Vulkan's shaders as SPIR-V
    // (gpu/shaders_spv.h).
    if os == "linux" || os == "windows" {
        for f in [
            "cu_device.c",
            "cu_parakeet.c",
            "cu_diar.c",
            "cu_cohere.c",
            "cu_qwen.c",
            "cu_gigaam.c",
        ] {
            core.file(root.join("gpu").join(f));
        }
        core.define("PK_CUDA", None);
        for f in [
            "vk_device.c",
            "vk_parakeet.c",
            "vk_diar.c",
            "vk_cohere.c",
            "vk_qwen.c",
            "vk_gigaam.c",
        ] {
            core.file(root.join("gpu").join(f));
        }
        core.define("PK_VULKAN", None);
    }
    if let Some(sdk) = &qnn {
        core.file(root.join("npu/qnn.c"))
            .define("PK_QNN", None)
            .include(sdk.join("include/QNN"));
    }
    for name in &built {
        core.define(&format!("PK_HAVE_{}", name.replace('-', "_")), None);
    }
    for o in &objects {
        core.object(o);
    }
    core.compile("piquito");

    // lsc, the lossless snippet codec: the audio the app heard, kept in its
    // LSC1 files (audiocache.rs). C11 and libm, nothing of libpiquito's; its
    // decoder is integer arithmetic, so a file reads the same everywhere.
    // Its fast build (vendor/lsc/fast), which lsc's check-diff holds to its
    // reference's bytes: 4.2x the decode, 4.5x the fast encode on an M4 Pro
    let lsc = manifest.join("../vendor/lsc");
    println!("cargo:rerun-if-changed=../vendor/lsc");
    cc::Build::new()
        .std("c11")
        .opt_level(3)
        .debug(false)
        .flag("-ffp-contract=off")
        .warnings(false)
        .include(&lsc)
        .files(["fast/lsc_decode.c", "fast/lsc_encode.c", "lsc_file.c"].map(|f| lsc.join(f)))
        .compile("lsc");

    // after the archive, for the same reason
    let system: &[&str] = match os.as_str() {
        "macos" | "ios" => &[
            "framework=AVFoundation",
            "framework=AudioToolbox",
            "framework=CoreMedia",
            "framework=CoreML",
            "framework=Foundation",
        ],
        // Media Foundation's DLLs are loaded when a file needs them
        // (native/decode_windows.c), so the exe starts on a Windows without
        // them; mfuuid is its GUIDs, a static library
        "windows" => &["mfuuid", "ole32", "uuid"],
        // bionic holds pthreads itself, and has no libpthread to link;
        // mediandk is the NDK's media framework (native/decode_android.c)
        "android" => &["m", "mediandk"],
        _ => &["pthread", "m"],
    };
    for lib in system {
        println!("cargo:rustc-link-lib={lib}");
    }
    // which formats AVFoundation opens (native/decode_macos.m), the Mac's alone
    if os == "macos" {
        println!("cargo:rustc-link-lib=framework=UniformTypeIdentifiers");
        // the GPU's encoders (libpiquito's gpu/mtl_*.m)
        println!("cargo:rustc-link-lib=framework=Metal");
    }
    // clang's runtime on the Mac, for npu/ane.m's @available(macOS 15.0):
    // under a deployment target of 15 it is a call to compiler-rt's
    // __isPlatformVersionAtLeast, which clang links into a program of its
    // own and rustc's link (-nodefaultlibs) leaves out. `cargo tauri build`
    // sets tauri.conf.json's 12.0, and its link failed with that symbol
    // undefined (2026-11-09); a plain `cargo build` compiles for this Mac's
    // macOS, where @available is decided when compiling, so it linked. iOS's
    // 18.0 (ios/native.sh) decides it when compiling too, and Xcode's link
    // brings the runtime anyway.
    if os == "macos" {
        link_clang_runtime();
    }
    // dlopen, for QNN's libraries on Android and Vulkan's loader on Linux
    // (in libc itself from glibc 2.34, the oldest the app runs on, where
    // libdl is an empty library kept for this)
    if (qnn.is_some() && os == "android") || os == "linux" {
        println!("cargo:rustc-link-lib=dl");
    }
    // the engine's pool runs on pthreads, which Rust's std brings along on
    // the GNU targets and not on the LLVM ones (the Arm64 build's
    // aarch64-pc-windows-gnullvm): winpthreads, linked in, since a plain -l
    // took libwinpthread-1.dll, which Windows does not have. Not bundled into
    // the library crate (src/lib.rs): rustc would have to find libpthread.a
    // itself, and only the linker knows llvm-mingw's lib folder
    if os == "windows" && env::var("CARGO_CFG_TARGET_ABI").as_deref() == Ok("llvm") {
        println!("cargo:rustc-link-lib=static:-bundle=pthread");
    }

    // Tauri's own manifest, and the process's code page UTF-8 (Windows 10
    // 1903 and later): the engine opens the model, and its reader a WAV,
    // with CreateFileA and fopen on the UTF-8 path Rust hands it, which in
    // the old code page names another file, or none, past ASCII - a
    // %APPDATA% under C:\Users\José. And longPathAware, which lets Win32 take
    // a path past MAX_PATH where the system's LongPathsEnabled is set; where
    // it is not, decode.rs gets the C readers past it (past_max_path).
    // Android and iOS have no Tauri (Cargo.toml)
    if os == "android" || os == "ios" {
        return;
    }
    let windows =
        tauri_build::WindowsAttributes::new().app_manifest(include_str!("windows/app.manifest"));
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows))
        .expect("tauri-build");
}
