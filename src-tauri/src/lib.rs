//! What the window (main.rs) and the command line (bin/piquito-cli.rs)
//! share: reading audio and video, the models and their download, the
//! engine, transcribing, the computer kept awake while it goes, the recent
//! list's transcripts, the voices recognized across them (voices.rs), the formats a transcript is saved in, and the
//! window's words, and what About's bird sings (chirp.rs); and, the window's alone, the server its player gets the
//! audio from on Linux. None of it knows of the window. The Android app
//! (android/) takes it through android.rs, the iOS app (ios/) through
//! ios.rs.

#[cfg(target_os = "android")]
pub mod android;
pub mod audio;
pub mod audiocache;
pub mod awake;
pub mod chirp;
pub mod decode;
pub mod download;
pub mod editions;
pub mod format;
#[cfg(target_os = "ios")]
pub mod ios;
pub mod lsc;
pub mod model;
pub mod mp3;
pub mod mp4;
pub mod npucheck;
pub mod probe;
// build.rs's comparison of libpiquito's versions, here for its tests alone
pub mod engine;
#[cfg(test)]
mod needs;
pub mod recent;
pub mod scoped;
pub mod score;
#[cfg(unix)]
pub mod serve;
pub mod strings;
pub mod transcribe;
pub mod view;
pub mod voices;
