# Piquito

Piquito is a free, open-source app that turns speech into text on your own
computer or phone. Drop in a recording or a video and read its transcript as
it fills in, then play it back with each word marked as it is spoken, search
it, and save it as text or subtitles. Everything runs on your device with
open speech models, so your recordings are never uploaded anywhere.

![Piquito on a Mac, showing a transcript of the first chapter of Alice's Adventures in Wonderland beside its audio](design/screenshots/mac-light.png)

## Download

| System                                      | Download                                                                                                                                                                                                  |
| ------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **macOS** 12 or later, Apple silicon        | [Disk image (.dmg)](https://piquito.net/download/macos)                                                                                                                                                   |
| **Windows** 10 or later                     | [Installer for Intel and AMD](https://piquito.net/download/windows) · [Installer for Arm](https://piquito.net/download/windows-arm64) · [Microsoft Store](https://apps.microsoft.com/detail/9MW58B2T1ZVW) |
| **Linux**: Ubuntu 22.04, Debian 12 or later | [.deb for x86-64](https://piquito.net/download/linux-deb) · [.deb for Arm64](https://piquito.net/download/linux-deb-arm64)                                                                                |
| **iPhone and iPad**, iOS 18 or later        | [App Store](https://apps.apple.com/app/id6829990587)                                                                                                                                                      |
| **Android** 10 or later                     | [Google Play](https://play.google.com/store/apps/details?id=net.pktito.app)                                                                                                                               |

The desktop apps come with a command-line tool, `piquito-cli`, which is also
available on its own:
[macOS](https://piquito.net/download/cli-macos) ·
[Windows](https://piquito.net/download/cli-windows) ·
[Windows on Arm](https://piquito.net/download/cli-windows-arm64) ·
[Linux x86-64](https://piquito.net/download/cli-linux) ·
[Linux Arm64](https://piquito.net/download/cli-linux-arm64). Every file's
SHA-256 is in [SHA256SUMS](https://piquito.net/download/sha256sums).

The links always point to the newest version, built from this repository.

## What it does

- Transcribes audio and video files: MP3, M4A, WAV, MP4, MOV and most other
  formats your system can play. On Linux it uses ffmpeg.
- Shows the transcript as sentences or as captions, and plays the recording
  with the word being spoken underlined.
- Saves plain text, Markdown, SRT or WebVTT subtitles, or JSON with each
  word's timing.
- Tells speakers apart and labels who said what. Name a speaker once and
  Piquito recognizes that voice in later recordings.
- Covers 41 languages with its recommended models, and asks for your
  languages on first run to suggest the right one.
- Can keep a model made for Japanese beside the one for your other languages,
  and chooses between them for each recording.
- Is in English and Japanese, following your system's language.
- Works offline once a model is downloaded. The app downloads a model only
  when you ask it to.

## Models

| Model (as the app names it) | Size   | Languages                                                                                                                                                                                   | Made by                           |
| --------------------------- | ------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------- |
| Cohere nano                 | 479 MB | 14: English, Spanish, French, German, Italian, Portuguese, Dutch, Polish, Greek, Arabic, Chinese, Japanese, Korean and Vietnamese                                                           | Cohere                            |
| Cohere 2B                   | 2.2 GB | The same 14, more accurate and slower                                                                                                                                                       | Cohere                            |
| Parakeet Ultra              | 648 MB | 24 European languages                                                                                                                                                                       | Moondream, from NVIDIA's Parakeet |
| GigaAM                      | 792 MB | 20: Russian, Kazakh, Uzbek, Kyrgyz, Belarusian, Bashkir, Georgian, Armenian, Azerbaijani, Tajik, Turkmen, Tatar, Romanian, English, French, Spanish, German, Italian, Polish and Portuguese | ai-sage                           |
| Haas                        | 626 MB | Japanese, the most accurate in it                                                                                                                                                           | Third Intelligence                |
| Parakeet v2                 | 624 MB | English                                                                                                                                                                                     | NVIDIA                            |

Telling speakers apart adds two small models, 109 MB together: NVIDIA's
Nemotron 3 diarizer and the ReDimNet2 voice model.

## Privacy

Piquito never sends your recordings or transcripts anywhere. The only thing
it downloads is the models, from models.piquito.net, when you ask for one.
The [privacy policy](https://piquito.net/privacy) says what that server
records.

## Building it yourself

The desktop app is a [Tauri](https://tauri.app) app with a Rust core, and
the phone apps use the same core with Kotlin on Android and Swift on iOS.
The speech engine is [libpiquito](https://github.com/peterheb/libpiquito), a
C11 library included in `vendor/piquito`. To run the desktop app from source:

```sh
cargo install tauri-cli --version "^2" --locked
cargo tauri dev
```

[AGENT_NOTES.md](AGENT_NOTES.md) covers each platform's build, the tests,
releases, and how the app works inside, with the measurements behind its
choices. It is written for contributors and coding agents.

## Contributing

Much of Piquito's code is written with AI coding tools, but the product is
designed and curated by people. We welcome careful contributions in the
spirit of the product: please read the
[contributor guidelines](CONTRIBUTING.md) first.

For questions, ideas and news, join Piquito's
[Discord server](https://discord.gg/FuusfrrDSW).

## License

Piquito is MIT-licensed (see [LICENSE](LICENSE)). The models have their own
licenses: Apache 2.0 for Cohere's, CC-BY-4.0 for Parakeet's, OpenMDW for the
diarizer and MIT for the voice model. The app's About screen lists every
part it is built from, with its license.
