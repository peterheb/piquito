//! The files a sandboxed Mac app may read on a later day. The Mac App
//! Store's copy runs in macOS's App Sandbox, which lets it read a file the
//! user chose until it quits and not after: so each transcript on the
//! recent list keeps a security-scoped bookmark of its recording
//! (recent/<id>.bookmark, beside its <id>.json), made while the file can
//! still be read, and the list opens them when it is read; a model file
//! of the user's own has one too. With that, Transcribe again, speakers
//! found again and the audio read again for playback work on a recent
//! transcript as they do in the copy from piquito.net, which has no
//! sandbox and needs none of this.
//!
//! Nothing in the sandbox may write beside a recording, which its bookmark
//! lets the app read and no more: the window saves where the user says
//! (ui/app.js, sandboxed).

use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Whether macOS runs this process in its App Sandbox, as it tells every
/// sandboxed process in its environment: the Mac App Store's copy, the
/// same program as the other, signed with the sandbox's entitlement
/// (scripts/mas.sh).
pub fn sandboxed() -> bool {
    cfg!(target_os = "macos") && std::env::var_os("APP_SANDBOX_CONTAINER_ID").is_some()
}

/// Where the bookmark of transcript `id`'s recording is kept.
pub fn recording(data: &Path, id: &str) -> PathBuf {
    data.join("recent").join(format!("{id}.bookmark"))
}

/// Where the bookmark of the user's own model file is kept: a .pkf opened
/// from Finder is used where it lies (model::choose_file), outside the
/// container.
pub fn model(data: &Path) -> PathBuf {
    data.join("model.bookmark")
}

/// Keep a bookmark of the file at `path` in `at`. Called while the file
/// can be read: when a recording's transcript joins the recent list, when
/// a model file becomes the one in use.
pub fn keep(at: &Path, path: &Path) {
    if !sandboxed() {
        return;
    }
    if let Some(b) = mac::bookmark(path) {
        let _ = std::fs::write(at, b);
    }
}

/// Let the file bookmarked in `at` be read until the app quits, if there
/// is a bookmark there and it has not been opened already.
pub fn open(at: &Path) {
    if !sandboxed() {
        return;
    }
    static OPEN: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
    let mut open = OPEN.lock().unwrap();
    if open.iter().any(|o| o == at) {
        return;
    }
    let Ok(b) = std::fs::read(at) else {
        return;
    };
    if let Some((path, stale)) = mac::open(&b) {
        open.push(at.to_path_buf());
        if stale {
            if let Some(b) = mac::bookmark(&path) {
                let _ = std::fs::write(at, b);
            }
        }
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use std::ffi::{CStr, CString};
    use std::os::raw::{c_char, c_int};
    use std::os::unix::ffi::OsStrExt;
    use std::path::{Path, PathBuf};

    // native/scoped_macos.m
    extern "C" {
        fn pkapp_bookmark(path: *const c_char, n: *mut usize) -> *mut u8;
        fn pkapp_bookmark_open(b: *const u8, n: usize, out: *mut c_char, outlen: usize) -> c_int;
        fn free(p: *mut std::ffi::c_void);
    }

    pub fn bookmark(path: &Path) -> Option<Vec<u8>> {
        let path = CString::new(path.as_os_str().as_bytes()).ok()?;
        let mut n = 0usize;
        // the bytes are malloc'd for the caller, n of them
        unsafe {
            let b = pkapp_bookmark(path.as_ptr(), &mut n);
            if b.is_null() {
                return None;
            }
            let v = std::slice::from_raw_parts(b, n).to_vec();
            free(b.cast());
            Some(v)
        }
    }

    /// The file's path now, and whether macOS wants the bookmark made anew.
    pub fn open(b: &[u8]) -> Option<(PathBuf, bool)> {
        // PATH_MAX on macOS is 1024; a longer path is refused, not cut
        let mut out = [0 as c_char; 4096];
        let r = unsafe { pkapp_bookmark_open(b.as_ptr(), b.len(), out.as_mut_ptr(), out.len()) };
        if r < 0 {
            return None;
        }
        let path = unsafe { CStr::from_ptr(out.as_ptr()) };
        Some((
            PathBuf::from(std::ffi::OsStr::from_bytes(path.to_bytes())),
            r == 1,
        ))
    }
}

#[cfg(not(target_os = "macos"))]
mod mac {
    use std::path::{Path, PathBuf};
    pub fn bookmark(_: &Path) -> Option<Vec<u8>> {
        None
    }
    pub fn open(_: &[u8]) -> Option<(PathBuf, bool)> {
        None
    }
}
