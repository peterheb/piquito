# Piquito's apps: notes for agents and contributors

How the apps work and why, with the measurements behind the choices. The
page for people is [README.md](README.md). The engine is
[libpiquito](https://github.com/peterheb/libpiquito), vendored in
`vendor/piquito` (`scripts/vendor-piquito.sh`; `vendor/piquito/VENDORED` names
the commit), and its own AGENT_NOTES.md holds the engine's measurements.

Three apps share one Rust core, `src-tauri`'s library, with the engine
compiled in:

- **desktop:** macOS 12+ on Apple silicon, Windows 10+, Linux with glibc
  2.34+. Tauri: the window is `ui/` (HTML, CSS, `ui/app.js`), the Rust side
  `src-tauri/src`.
- **Android 10+** (minSdk 29): `android/`, Kotlin and Compose, with the core
  through JNI (`src-tauri/src/android.rs`).
- **iOS and iPadOS 18+:** `ios/`, SwiftUI, with the core through a C bridge
  (`src-tauri/src/ios.rs`).

The phones match each other in design and differ only where a platform's
guidelines say so. Each app follows its platform's conventions, such as
dialog button order: the action then Cancel on Windows, Cancel first on
macOS, GNOME and Android.

## Reading audio

On every system the core's own reader takes WAV and AIFF (PCM, float,
A-law and mu-law; RF64 and AIFF-C's uncompressed kinds; up to two channels,
and more where no other reader knows the speakers). Everything else goes to
the system's media library:

- **macOS and iOS:** AVFoundation.
- **Windows:** Media Foundation. Windows Server and the N editions have none
  without the Media Feature Pack; the app still starts and reads WAV there.
- **Android:** MediaExtractor and MediaCodec.
- **Linux:** ffmpeg, which the .deb depends on.

On macOS and Windows a file the OS cannot read is handed to ffmpeg when
ffmpeg is installed: on the PATH, or where a package manager puts it, since an
app opened from Finder or the Start menu may not have a terminal's PATH. On
Windows that is the PATH as the registry has it now, and WinGet's, Scoop's and
Chocolatey's folders; on a Mac `/opt/homebrew/bin`, `/usr/local/bin`,
`/opt/local/bin` and `~/.local/bin`. The Mac App Store's copy is sandboxed:
macOS refuses to start a program the user installed (EPERM, macOS 27.0). The
Microsoft Store's copy has full trust and runs ffmpeg as the setup program's
does (Windows 11 on Arm, 2026-12-17).

A file that can't be opened says which of these it was (`decode.rs`,
`no_ffmpeg` and `cant_start`; the window's words and remedies, `app.js`,
`remedyFor`): no ffmpeg, where the OS has no reader for the format, which it is
asked (AVFoundation's list of types, Media Foundation's registered readers) and
named by; a format the OS reads, so the file may be damaged; ffmpeg found but
unable to start; ffmpeg run and failed.
`PIQUITO_DECODER=ffmpeg` uses ffmpeg for everything, `PIQUITO_DECODER=os` the
OS alone.

One minute of speech in each format below, made by
`scripts/media-matrix.sh` and transcribed by `scripts/media-check.sh`, on
macOS 27.0.1 (M4 Pro), Windows 11 Pro 26200 (Core 3 304) and Ubuntu 26.04
(ffmpeg 8.0.1; 9.0 on the other two), 2026-10-21:

| File                                                                      | macOS |  Windows   |   ffmpeg   |
| ------------------------------------------------------------------------- | :---: | :--------: | :--------: |
| MP4, MOV, M4A, 3GP: AAC, HE-AAC v1 and v2, ALAC, PCM; H.264, HEVC, ProRes |   ✓   |     ✓      |     ✓      |
| MP3, constant and variable rate                                           |   ✓   |     ✓      |     ✓      |
| WAV: 16 and 24-bit, float, µ-law, IMA ADPCM                               |   ✓   |     ✓      |     ✓      |
| FLAC, 16-bit 44.1 kHz and 24-bit 96 kHz                                   |   ✓   |     ✓      |     ✓      |
| MPEG-TS (H.264, AAC), MPEG-PS (MPEG-2, MP2)                               |   ✓   |     ✓      |     ✓      |
| AVI: MJPEG with PCM                                                       |   ✓   |     ✓      |     ✓      |
| AC-3 5.1, alone or in M2TS                                                |   ✓   |     –      |     ✓      |
| AIFF                                                                      |   ✓   |     ✓      |     ✓      |
| CAF with ALAC                                                             |   ✓   |     –      |     ✓      |
| Ogg Opus and Vorbis, .opus voice messages                                 |   ✓   |     –      |     ✓      |
| WebM: Opus or Vorbis, with VP8, VP9 or AV1                                |   –   |     ✓      |     ✓      |
| Matroska with AAC                                                         |   –   |     ✓      |     ✓      |
| Matroska with AC-3, E-AC-3 or DTS 5.1                                     |   –   |     –      |     ✓      |
| WMA, WMV                                                                  |   –   |     ✓      |     ✓      |
| AVI: MPEG-4 with MP3                                                      |   –   |     ✓      |     ✓      |
| FLV; Ogg Theora                                                           |   –   |     –      |     ✓      |
| An MP3 named .m4a                                                         |   –   |     ✓      |     ✓      |
| An M4A cut off halfway                                                    |   –   | first half | first half |

AIFF on Windows is the core's own reader's. With ffmpeg installed, every
file reads on every system. A file with several audio tracks gives its
first, as all three decoders take it.

Every decoder hands over its samples as they are, at their own rate and in
all their channels, and one mix (`src-tauri/native/mix.h`) brings them to
one channel at 16 kHz with the engine's resampler. A lossless file
therefore gives the same transcript, byte for byte, through every decoder
on every system and on every run; AVFoundation's own resampler did
neither, its output changing from run to run. Lossy formats differ only as
far as their decoders do, HE-AAC most, by a word or two a minute.

## Models

The catalog is libpiquito's `models.json`, compiled into each build
(`src-tauri/build.rs`); the app never fetches a model list, so it works
offline with the files it has and asks nothing of the network until a
download is asked for. Each model has editions, one per runtime (the CPU's,
the Neural Engine's, a Snapdragon chip's QNN graph), and the core picks the
one this device runs best (`src-tauri/src/editions.rs`, a port of the
engine's `core/editions.c`, held to the same tables by `cargo test`:
`vendor/piquito/tests/editions.tsv` and `best.tsv`).

- **First run** asks for the person's languages and recommends one model:
  the one `models.json`'s `picks` give that language on a computer or a
  phone, from our measurements (Cohere nano for most of its 14 languages;
  the 2B on a computer for Greek, Arabic, Portuguese, Polish and Chinese;
  Parakeet Ultra for the European languages Cohere lacks). "Choose a
  different model" lists every model; the 2B is chosen by hand on phones.
- **Nothing downloads unasked.** No model: the setup screen asks. A model
  out of date: it stays in use, and one notice leads to Manage models,
  where the newer one is offered. A new model is one more such notice
  where models.json announces it to the person's first language (its
  announce: the version it came in and the languages, chosen by hand a
  release at a time; GigaAM, since 1.1.0, to Russian and Romanian), an
  earlier version ran here last (each app records the version at launch:
  the desktop's settings' ran, the phones' last_run; a first run is told
  nothing), and it is the recommended model, not here, with more accuracy
  units in that language than the model in use (GigaAM over Ultra in
  Russian, 5 to 4). It leads to Add a model with it chosen; its Not now
  holds for that model and those languages (app.js, moreAccurate,
  model.rs, announced, and each phone's Models). Like the other notices it
  stays until the person acts on it: the launch that first makes it keeps
  its key (pending_offer: the desktop's prefs, the phones' defaults and
  preferences), and later launches offer it from there until Not now, a
  download of the model begun (let go as it starts, so one cancelled
  before any of it is kept does not bring it back, and not made again
  that run), or a refresh at which it would not be made now: the
  languages changed, by the person or, where they set none, by the
  system's, or the recommendation or the model in use did. Let go then, it
  is gone for good, not back when they change back; a ranking that failed
  or a catalog not read lets nothing go. Opening Manage models without
  downloading keeps it. The two speaker models are
  one set, and Manage models offers whichever is missing.
- **Lists** show the recommended models first (Cohere nano, the 2B,
  Parakeet Ultra) and Parakeet v2 last; v3 is retired, its place Ultra's.
- **Speed** in the lists and the recommendation is libpiquito's speed probe
  (`src-tauri/src/probe.rs`, core/probe.h) for a model run from its CPU
  edition (the GPU's estimate where a transcriber is given one): models.json's
  class figure is the class's slowest device's, a Surface Pro 8's for every
  computer, so an M4 Pro or a 5090 showed every model at its floor. The
  probe measures once a launch, on the thread that ran the launch's adopt
  and right after it (desktop start-up, the phones' Engine.adopt and
  pkapp_adopt, never a window's thread), about 0.05 s on an M4 Pro's CPU, so
  that it times a CPU nothing else of the app's is using; a list ranked
  before then only reads the kept answer back (`probe::load`), never starts
  a measurement and never asks the GPU, whose driver's first call opens
  CUDA and Vulkan (0.35 to 0.39 s on a GB10): it checks the engine's
  version, CPU backend and logical CPUs alone, so its answer is
  provisional. The answer is kept in `models/speeds.json` under those and
  the GPU the probe measures on (libpiquito's pk_probe_gpu_info, CUDA's or
  Vulkan's: its API, device, tier and driver), which the post-adopt call
  checks; it measures again where any of them changed, and where the probe
  then fails it withdraws the provisional answer. Not the GPU's free memory, which
  decides which models fit it but moves from launch to launch (a GB10's
  vLLM worker leaves about 9.2 GB, and that moves): the file keeps the
  measurement from before that fit too, and after adopt each launch fits
  it again against the bytes free then, by the library's rule, the
  runtime's (pk_probe_apply_gpu), publishing anew only where a model moves
  between GPU and CPU. It is published once, whole (the
  GPU's where one is measured), and every open list ranks again: the
  desktop's on main.rs's "speeds" event, the phones' when the count
  (Engine.speeds, pkapp_speeds) has moved, which they look at after the
  launch's refresh, as a model list opens and as the app comes back. Until
  then, or where it fails, the lists keep models.json's figures. NPU editions keep models.json's, one reference
  device's per NPU. Where it has run, the bolts a list shows weigh each
  model's speed against the fastest model offered for the person's
  languages (`editions::hybrid_bolts`, libpiquito's pk_probe_bolts and its
  tests/hybrid.tsv); "runs well", which the recommendation asks, stays
  20x on that speed, and so does a row's "slow". Between models as
  accurate, the recommendation takes the one with more of the bolts the
  list shows, and its reason's "faster" counts them too, so the reason
  agrees with the bolts beside it.

A download can be paused. One that stops keeps what it has and asks only
for the rest (an HTTP range request); after a lost connection it tries again
by itself, 2 s later and then twice as long each time, 30 s at most. On the
phones a download held for a network says "Waiting for a connection". Each
file is checked against the size and SHA-256 the catalog holds before it is
used: the hash is taken as the bytes come (a resumed download's kept bytes
read once first), so the check is a comparison at the last byte, not a step
the window shows; iOS, whose transfers are URLSession's, checks each file
while the next one's transfer goes on. Several files, and setup's model with
the speaker models after it, show as one download, one figure from their
bytes together, Pause and Cancel there throughout. A `.pkf` already on the device can be used instead (Manage models, or
double-clicked on the desktop); model files are a type of their own with an
icon on every desktop system (`src-tauri/windows/hooks.nsh`, the app's
Info.plist, `src-tauri/linux`).

Each file lives under the first twelve digits of its SHA-256, as
`https://models.piquito.net/8bfa6750b83c/parakeet-tdt-0.6b-v2.pkf`, so an
address never serves two different files and a CDN can keep each one
forever. The server is a bunny.net storage zone behind a pull zone with
two hostnames, models.piquito.net and 0.9's models.pktito.net (each a CNAME in
Cloudflare's DNS, not proxied, so that bunny can issue its certificate);
0.9's apps fetch from the old one, so it keeps serving.
`scripts/models-upload.sh` puts converted models in the storage zone
through the zone's own endpoint (`ny.storage.bunnycdn.com`; the plain
`storage.bunnycdn.com` refuses its password), the password read from a
file; bunny checks each file against its SHA-256, and the script checks
what the zone then holds. `scripts/models-tree.sh` lays files out the same
way for a local server, and `PIQUITO_MODEL_BASE` points downloads at another
server:

```sh
scripts/models-tree.sh ../libpiquito/models/*.pkf /tmp/models
(cd /tmp/models && python3 -m http.server 8765) &
PIQUITO_MODEL_BASE=http://127.0.0.1:8765/ cargo tauri dev
```

Python's server ignores ranges, so a download from it that stops starts
over.

## Transcripts

Text appears as each part of a recording finishes, and Stop ends it after
the part it is on, keeping the text so far. The recording is cut into parts
and put back together by the engine's `pk_asr_transcribe`, which also
transcribes again a stretch where the voice activity detector heard speech
and the model wrote nothing (libpiquito's AGENT_NOTES.md, "Transcribing a
recording"). Sentences come from the engine's `pk_sentences`, captions from
`pk_captions`.

Each finished transcript stays on the recent list, the 50 newest, in the
app's data folder, with its audio as the engine heard it, a 16 kHz 16-bit
WAV in the cache, so that playback lines up with the timestamps whatever
the original's format. The cache keeps 2 GB of these, the oldest going
first; a transcript whose audio is gone reads its original again to play.
Uninstalling the desktop app leaves its data folder (settings, models,
recent transcripts) for the person to delete. The phones delete theirs with
the app, and so does the Microsoft Store's package, unless the setup
program's copy made the folder first
(`src-tauri/windows/msix/AppxManifest.xml`). System backups take the
transcripts, not the models or the recordings' copies.

A finished transcript reads as its sentences or as Captions: cues of one or
two lines of 42 characters, each with when it starts and ends and a mark
where it reads faster than 20 characters a second. Saving writes `.txt`,
`.srt`, `.vtt`, `.md` or `.json` (piquito/1, the document piquito-c's
`--json` writes), and never writes over a file: a second save is "name 2.txt" ("name (2).txt" on
Windows, as Explorer numbers copies).

**Verbatim or clean.** Cohere's models write either way: verbatim, every
"uh", "um" and repeated word, or clean, without them (libpiquito's
`PK_STYLE_CLEAN`, piquito-c's `--clean`). The model menu's Transcript choice
appears for a model that writes both, which the catalog tells by its family
without loading it (`model::writes_clean`), and is one preference for every
such model, verbatim to begin with (`Prefs::clean`; the phones keep their
own). Verbatim is asked as the model's own style, as piquito-c asks it
unless told `--clean`, so the two write the same JSON, and a clean
transcript is the one with `"style": "clean"` (`engine::style_for`,
`the_apps_json_is_piquito_cs` with `PKAPP_CLEAN`). Transcribe again offers
the other way for the whole recording, the same model among the choices; a
passage is heard in its transcript's way. On Cohere's 58-minute "Release
Recap" talk, clean left out about 400 fillers and some repeats, 6.5% fewer
words, at the same speed.

**Speakers** (who said what) uses NVIDIA's Nemotron 3 diarizer and a voice
embedder (ReDimNet2-B4). A speaker named in one transcript is recognized in
later ones by up to five saved voices a person, kept on the device; Saved
speakers turns this off or forgets them.

**The desktop window** shows no shortcuts; tooltips name them. Only macOS
has a menu bar. On Windows and Linux the page takes the shortcuts itself:
Ctrl+O adds files, Ctrl+S and Ctrl+Shift+S save as text and as subtitles,
Ctrl+F finds. Space plays and pauses; < and > change the speed from 0.75x
to 2x. About opens from the wordmark, or the app menu on macOS. Its
"Everything else" lists each other part the app is built from, with its
copyright and license: `scripts/notices.py` writes that list
(`ui/notices.js`) from what Cargo says each system links. About's scene is
a hand-drawn garden in the site's line style, where the budgie visits its
birdhouse, a tree and a daisy: a 2D canvas on the desktop (`ui/mascot.js`,
which piquito.net's About copies byte for byte), in light and dark, still
under Reduce Motion. Each phone draws the same garden natively, ported
function by function with the same seeded draws (`Mascot.kt` with Canvas,
`Mascot.swift` with Core Graphics); `GardenTest` holds Android's states to
`ui/mascot.js`'s through `android/garden.js`.

While it transcribes, the desktop app keeps the computer awake and, on
Windows, opts out of power throttling (`src-tauri/src/awake.rs`).

## The words on screen

Every word the desktop window shows is in `ui/locales/en.json`, under a key,
with `{name}` placeholders. A key of plural forms is several, `key_one`,
`key_other` and whichever others a language has (`key_few`, `key_many`), as
i18next names them, so that Weblate asks each language for its own forms;
`t(key, {n})` picks one by `Intl.PluralRules`. The Rust side embeds the file
and every translation beside it (`ui/locales/<tag>.json`, listed by
`build.rs`), takes the one for the first of the system's languages that
has one (NSLocale's list on a Mac, the display languages on Windows,
LANGUAGE and the locale on Linux; `PIQUITO_LANG` before them, to try one),
lays it over English, so that a key it lacks stays English, and hands the
page both the words and the language (`src-tauri/src/strings.rs`). The page
words its HTML by `data-t` attributes and the rest with `t(key, values)`,
and names languages in its own language (`langName` in a sentence,
`langLabel` on its own, capitalized). Android's words are
`android/app/src/main/res/values/strings.xml`, and a translation is a
`values-<language>` folder beside it, which the build lists for the
screen's language (`BuildConfig.LANGUAGES`, `Redo.screen`) and for
Android 13's per-app language (`generateLocaleConfig`). iOS's catalog,
`ios/App/Localizable.xcstrings`, is generated from Android's and
`ios/values/strings.xml`, with each translation of either beside its
English, by `scripts/strings-ios.py`. A Mac bundle declares the languages
it has (`Info.plist`, `CFBundleLocalizations`), which a test holds to
`ui/locales`. `scripts/pseudo.py` writes the en-XA pseudo-language for
debug builds (longer words, accents, brackets) to show text that is cut
short or hard-coded. `cargo test` holds en.json to the code: every key
named is in it, and nothing in it is named nowhere. piquito-cli and the
engine stay English.

To look at a translation without a change to the system's language, each
app has Select language, which nothing on screen names: Ctrl+Alt+Shift+L
(Control-Option-Shift-L on a Mac, an iPad's keyboard or a Simulator), and on
a phone with no keyboard an L drawn on About's garden, from the top of the
tree down to the ground and along it to the flowers (`drewL` in both
Mascots). It lists the languages the build has words in, the pseudo-language
too in a debug build, and System, and the choice is kept. The desktop keeps
it in settings.json and loads its page again (`chooseLanguage`,
`strings::choose`); Android sets its per-app language, or before Android 13
keeps its own (`Languages.kt`); iOS writes the app's `AppleLanguages`, which
its Settings page shows too, and looks its words up in that language until
the next start (`AppLanguage.swift`). Its own few words are English in every
language, so that whoever is lost in one can find the way back.

Translations come from Weblate, which reads the three English files and
writes each language's beside them in a pull request: Android's first, whose
comments tell a translator where each string appears, then iOS's own, then
the desktop's, most of whose sentences are Android's and are filled from
them. A new language needs nothing else but its tag in `Info.plist` and in
`windows/msix/AppxManifest.xml`, which a test holds to `ui/locales`.

The name is Piquito with a capital P in sentences and in the UI, lowercase
in identifiers (design/README.md). The store ids (`net.pktito.app`, the
Play package, the MSIX identity), the engine's `pk_` prefix and `.pkf`
files keep the old name. The desktop data folder no longer follows the
bundle id: it is `Piquito` in the system's data folder (`piquito` on
Linux), and the window and piquito-cli each rename a 0.9 install's
`net.pktito.app` to it as they start, where only that one is there, so its
models, settings and transcripts carry over; a rename that fails leaves
the folder where it is for that run (`model.rs`, `data_dir`). The cache,
with the transcripts' audio, stays in Tauri's folder for the bundle id,
beside the webview's own storage.
The programs are `piquito` (the window) and `piquito-cli`, in `Piquito.app`
on a Mac, `%LOCALAPPDATA%\Piquito` on Windows and the `piquito` package on
Linux. The Windows installer first uninstalls a pktito 0.9 install with
its own uninstaller, which leaves the data folder (`hooks.nsh`), so
Installed apps lists one Piquito, published by Piquito
(`bundle.publisher`), whose uninstall key is the product's name,
`Uninstall\Piquito` (0.9's was `Uninstall\pktito`); the .deb conflicts
with and replaces the `pktito` package; on a Mac a downloaded Piquito.app
sits beside an old pktito.app until the user deletes it.

## Command line

`piquito-cli` is the app's transcription from a terminal, and comes with it:
the same decoders, the model the app is set to, and Save's five formats,
written by the same code as the window's (`src-tauri/src/format.rs`).

```sh
piquito-cli talk.mp4                      # the transcript, on the terminal
piquito-cli --srt *.mp4                   # subtitles beside each file
piquito-cli -m parakeet-ultra --json -o out interview.m4a
piquito-cli models                        # which are here, which is in use
piquito-cli download cohere-transcribe-2.0
piquito-cli download nemotron-3-diarization   # the speaker model, for --speakers
```

`-m` takes a model's name as `piquito-cli models` lists it
(`cohere-transcribe-2.0-nano`) or a `.pkf` file, and `download` the same
names. The name is the one spelling: it carries the model's version and is
never given to another model, so a script keeps its model from release to
release, and it is also the file's name, its entry in models.json and the
recognizer's `"name"` in piquito/1's `"models"`. An argument ending in
`.pkf` or holding a folder is a file. A name the catalog lacks ends 2 with
the likely one (`no model nano;
did you mean cohere-transcribe-2.0-nano?`). `--txt`, `--md`, `--srt`,
`--vtt` and `--json` are the formats; `--cpu`, `--gpu` and `--npu` say where
the encoder runs (that device, or it says why and stops). On Windows on Arm
it keeps the display on while the NPU runs, as the window does, so that the
screen's timeout does not take the laptop into Modern Standby, where the
X Elite's NPU runs about 4 times slower and the 2B's chunks pass the 2 s
Windows allows a call (libpiquito's tools/qnn/CLIMB.md, 2026-12-12). Over
ssh Windows keeps no display on for a program, so a long `--npu` run there
wants the laptop awake by other means; `--times` puts
each sentence's time before it in `.txt` and `.md`; `-o` names the file, or
for several files the folder, and nothing is written over. It ends 0, 1
where a run failed, or 2 where the command line cannot be acted on. The
Linux package puts it in `/usr/bin`; the Windows installer adds its folder
to the user's PATH (`src-tauri/windows/path.ps1`); on macOS the app menu's
Install Command Line Tool links it into `/usr/local/bin`.

### AliceBench

`piquito-cli bench PATH...` times each file's transcription, from its
samples to its sentences, and gives times real time; `--json` adds each
transcript's SHA-256. `scripts/alicebench.sh` (`alicebench.ps1` on Windows)
downloads LibriVox's _Alice's Adventures in Wonderland_, twelve chapters,
2:58:51, as 16 kHz FLAC (200 MB, once; on Linux 330 MB of WAV, which needs
no ffmpeg), benches it with the model English starts on, and checks each
chapter's transcript against the one the CPU gives on every machine. FLAC,
because each OS decodes an MP3 to other samples. The M4 Pro, in use, nano
on its CPU: 319.2x real time (2026-12-11). The full table, every model on
every machine, is libpiquito's README.

## Building

The desktop: Rust, the Tauri CLI (`cargo install tauri-cli --version "^2"
--locked`) and a C compiler (Xcode's command line tools on macOS,
[llvm-mingw](https://github.com/mstorsjo/llvm-mingw)'s clang on Windows,
gcc or clang on Linux).

```sh
cargo tauri dev             # run it
cargo tauri build           # the installer: .dmg, .msi/.exe, .deb/.AppImage
```

`cargo tauri build` compiles for tauri.conf.json's macOS 12, where a plain
`cargo build` compiles for the Mac it runs on, so check a Mac change with
it. The engine compiles every SIMD backend of the target's family and the
CPU picks the fastest it can run, so one build runs on any CPU of its kind.

**Windows** builds on Windows, never cross-built: rustup's
`stable-x86_64-pc-windows-gnullvm` with llvm-mingw's `bin` on the PATH
(`src-tauri/.cargo/config.toml` names its clang and links statically),
`x86_64-pc-windows-gnullvm` for x64 and `aarch64-pc-windows-gnullvm` for
Arm. Each exe needs only Windows' DLLs and its architecture's
`WebView2Loader.dll`. `scripts/build-windows.ps1` makes the setup programs
from a fresh clone: tauri-bundler adds `WebView2Loader.dll` only for
targets ending in `-gnu`, so the script copies it in from webview2-com-sys
first. With `-QnnSdk` (or `QNN_SDK`) an Arm64 build carries the NPU's QNN
files (`scripts/qnn-windows.ps1`); `-Config` adds a signing command's
config; `scripts/msix.ps1` makes the Microsoft Store's package.

```powershell
scripts\build-windows.ps1 -Arch x64
scripts\build-windows.ps1 -Arch arm64 -QnnSdk C:\qairt\2.51.0
```

**Android:** `android/native.sh` cross-builds the core and engine,
`libpiquito_app.so`, with the NDK's clang for each ABI into
`app/src/main/jniLibs`, then Gradle (JDK 21). The debug build is
`net.pktito.app.dev` ("Piquito dev"), beside the store's app.

```sh
android/native.sh
cd android && ./gradlew :app:assembleDebug :app:testDebugUnitTest
```

`app/src/test` runs under Robolectric; `Shots` draws every screen at its
sizes, themes, text scales and en-XA into `app/build/shots` without a
device. Release builds and Play uploads are signed on the machine that
holds the upload key.

**iOS:** the Xcode project `ios/Piquito.xcodeproj` (target and scheme
Piquito) runs `ios/native.sh`, which builds the core and engine as
`ios/build/PiquitoCore.xcframework`.
TestFlight builds are signed by the team that distributes the app.

**Checking without a window:** `--json` prints the segments and their words
as the window gets them; `--download` resumes and retries as the window
does.

```sh
src-tauri/target/debug/piquito --transcribe talk.mp4 --model cohere-transcribe-2.0-nano.pkf [--clean] [--json]
PIQUITO_MODEL_BASE=http://127.0.0.1:8765/ src-tauri/target/debug/piquito --download cohere-transcribe-2.0-nano /tmp/m
scripts/media-matrix.sh speech.wav /tmp/matrix
PIQUITO_DECODER=os scripts/media-check.sh src-tauri/target/debug/piquito cohere-transcribe-2.0-nano.pkf speech.wav /tmp/matrix
```

**Formatting:** `scripts/fmt.sh` runs prettier, cargo fmt, swift-format,
ruff and ktfmt over the whole project at their defaults; run it with
`--check` right before each commit. `--check` also runs `scripts/names.sh`,
TypeScript's checker over `ui/*.js` failing only on a name nothing defines:
1.0.0 shipped two calls to a removed function that threw while Core ML
prepared a model.

## Releasing

The version is `a.b.c-beta.N`, then `a.b.c-rc.N`, then `a.b.c`, in
`src-tauri/Cargo.toml` and `tauri.conf.json` and Android's `versionName`;
Apple's `MARKETING_VERSION` and the MSIX version take the numbers alone
(`scripts/msix.ps1` drops the pre-release tag), and Android's
`versionCode` and iOS's build number count up.

Before a version is tagged and built:

```sh
python3 scripts/notices.py --check
```

It fails naming each crate added, removed or changed since `ui/notices.js`
was written; run it without `--check` and commit the file. Cargo knows only
crates: a typeface, an icon set or a file shipped beside the app added
since the last release goes into the script's `EXTRAS` by hand, its license
text into `scripts/licenses`. piquito-site's README (Installers) posts the
builds.

## Design

The interface follows the design system in `design/` (design/README.md:
voice, color, type, layout; `design/tokens.json`, which
`scripts/tokens.py` turns into `ui/tokens.css` and the phones' token
files), with Archivo and Commit Mono in `ui/fonts` under the SIL Open Font
License. The icon set in `src-tauri/icons` comes from
`cargo tauri icon design/app-icon.svg`. The site is
[piquito-site](https://github.com/peterheb/piquito-site), built from the same
design system; `npm run sync` there copies its files and the screenshots
(`design/screenshots`) from a checkout of this repository beside it.
