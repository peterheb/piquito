//! lsc, the lossless snippet codec (vendor/lsc): a recording kept as an LSC1
//! file, mono 16-bit in records of 4 s with a table of where each ends, about
//! a third of 16 kHz f32's bytes on speech (PKT-46, PKT-50). Its decoder is
//! integer arithmetic, so a file gives the same samples on every machine.

use std::ffi::{c_int, c_void};
use std::fs::File;
use std::io::{self, Write};

#[repr(C)]
#[derive(Default)]
struct Options {
    level: c_int,
    sample_rate: u32,
    no_verify: c_int,
}

#[repr(C)]
#[derive(Default)]
struct WriterConfig {
    sample_rate: u32,
    chunk_samples: u32,
    max_chunks: u32,
    kind: c_int,
    codec: Options,
}

#[repr(C)]
#[derive(Default)]
struct FileInfo {
    sample_rate: u32,
    chunk_samples: u32,
    chunks: u32,
    kind: c_int,
    samples: u64,
}

#[repr(C)]
struct RawWriter {
    _p: [u8; 0],
}
#[repr(C)]
struct RawReader {
    _p: [u8; 0],
}

type WriteFn = unsafe extern "C" fn(*mut c_void, *const c_void, usize) -> c_int;
type ReadFn = unsafe extern "C" fn(*mut c_void, u64, *mut c_void, usize) -> c_int;

unsafe extern "C" {
    fn lsc_writer_size(cfg: *const WriterConfig) -> usize;
    fn lsc_writer_init(
        w: *mut *mut RawWriter,
        mem: *mut c_void,
        size: usize,
        cfg: *const WriterConfig,
        write: WriteFn,
        ctx: *mut c_void,
    ) -> c_int;
    fn lsc_writer_push_s16(w: *mut RawWriter, x: *const i16, n: usize) -> c_int;
    fn lsc_writer_push_f32(w: *mut RawWriter, x: *const f32, n: usize) -> c_int;
    fn lsc_writer_finish(w: *mut RawWriter) -> c_int;
    fn lsc_file_probe(
        read: ReadFn,
        ctx: *mut c_void,
        file_size: u64,
        info: *mut FileInfo,
        reader_size: *mut usize,
    ) -> c_int;
    fn lsc_reader_open(
        r: *mut *mut RawReader,
        mem: *mut c_void,
        size: usize,
        read: ReadFn,
        ctx: *mut c_void,
        file_size: u64,
    ) -> c_int;
    fn lsc_reader_read_f32(r: *mut RawReader, first: u64, n: usize, out: *mut f32) -> c_int;
}

/// LSC_FAST: blocks of 1,024. Peter's pick for the cache (11-24): an hour of
/// 16 kHz in 7 s on a Pi 5 core against the default's 31 s, for 0.5 to 1.1%
/// more bytes (pktito-lsc docs/REVIEW.md), written while the transcription
/// wants the cores.
const LSC_FAST: c_int = 1;
const KIND_S16: c_int = 0;
const KIND_F32: c_int = 1;
/// 4 s at 16 kHz, lsc's default: reading a second from anywhere decodes at
/// most two records.
const CHUNK: u32 = 64_000;

/// Whether every sample is a 16-bit sample over 32768, as a 16-bit source
/// decodes: those the file gives back bit for bit (lsc's f32 kind). Not -0.0,
/// which no 16-bit sample is.
fn sixteen_bit(x: &[f32]) -> bool {
    x.iter().all(|&v| {
        let k = v * 32768.0;
        (-32768.0..=32767.0).contains(&k) && k == k.trunc() && v.to_bits() != (-0.0f32).to_bits()
    })
}

/// The nearest 16-bit sample, full scale at 1; past it, the end of the
/// scale; NaN, 0.
fn round(v: f32) -> i16 {
    (v * 32768.0).round().clamp(-32768.0, 32767.0) as i16
}

/// Writes x, mono at rate Hz, to out as an LSC1 file. Samples that are all
/// 16-bit over 32768 come back with the same bits; others come back rounded
/// to 16 bits (about -96 dB; the resampled audio of a recording not already
/// at 16 kHz).
pub fn write(out: &mut impl Write, rate: u32, x: &[f32]) -> io::Result<()> {
    let exact = sixteen_bit(x);
    let cfg = WriterConfig {
        sample_rate: rate,
        chunk_samples: CHUNK,
        max_chunks: u32::try_from(x.len().div_ceil(CHUNK as usize))
            .map_err(|_| io::Error::other("lsc: too long"))?,
        kind: if exact { KIND_F32 } else { KIND_S16 },
        codec: Options {
            level: LSC_FAST,
            ..Default::default()
        },
    };
    struct Sink<'a> {
        out: &'a mut dyn Write,
        err: Option<io::Error>,
    }
    unsafe extern "C" fn put(ctx: *mut c_void, buf: *const c_void, len: usize) -> c_int {
        let s = unsafe { &mut *(ctx as *mut Sink) };
        let b = unsafe { std::slice::from_raw_parts(buf as *const u8, len) };
        match s.out.write_all(b) {
            Ok(()) => 0,
            Err(e) => {
                s.err = Some(e);
                1
            }
        }
    }
    let size = unsafe { lsc_writer_size(&cfg) };
    if size == 0 {
        return Err(io::Error::other("lsc: no such file"));
    }
    let mut mem = vec![0u8; size];
    let mut sink = Sink { out, err: None };
    let mut w = std::ptr::null_mut();
    let fail = |sink: &mut Sink, what: &str, r: c_int| {
        sink.err
            .take()
            .unwrap_or_else(|| io::Error::other(format!("lsc: {what} {r}")))
    };
    let r = unsafe {
        lsc_writer_init(
            &mut w,
            mem.as_mut_ptr() as *mut c_void,
            size,
            &cfg,
            put,
            &mut sink as *mut Sink as *mut c_void,
        )
    };
    if r != 0 {
        return Err(fail(&mut sink, "init", r));
    }
    let mut s16 = Vec::new();
    for c in x.chunks(CHUNK as usize) {
        let r = match exact {
            true => unsafe { lsc_writer_push_f32(w, c.as_ptr(), c.len()) },
            false => {
                s16.clear();
                s16.extend(c.iter().map(|&v| round(v)));
                unsafe { lsc_writer_push_s16(w, s16.as_ptr(), s16.len()) }
            }
        };
        if r != 0 {
            return Err(fail(&mut sink, "push", r));
        }
    }
    let r = unsafe { lsc_writer_finish(w) };
    if r != 0 {
        return Err(fail(&mut sink, "finish", r));
    }
    Ok(())
}

/// Reads `len` bytes at `at` of f, all of them or an error.
fn read_at(f: &File, at: u64, buf: &mut [u8]) -> io::Result<()> {
    #[cfg(unix)]
    {
        std::os::unix::fs::FileExt::read_exact_at(f, buf, at)
    }
    #[cfg(windows)]
    {
        let mut done = 0;
        while done < buf.len() {
            match std::os::windows::fs::FileExt::seek_read(f, &mut buf[done..], at + done as u64)? {
                0 => return Err(io::ErrorKind::UnexpectedEof.into()),
                n => done += n,
            }
        }
        Ok(())
    }
}

unsafe extern "C" fn get(ctx: *mut c_void, at: u64, buf: *mut c_void, len: usize) -> c_int {
    let f = unsafe { &*(ctx as *const File) };
    let b = unsafe { std::slice::from_raw_parts_mut(buf as *mut u8, len) };
    read_at(f, at, b).is_err() as c_int
}

/// The samples of the LSC1 file f, `len` bytes long, as f32 (a 16-bit sample
/// over 32768), and its rate; None for a file that is not a whole LSC1 file
/// or does not decode, every CRC checked.
pub fn read(f: &File, len: u64) -> Option<(u32, Vec<f32>)> {
    samples(get, f as *const File as *mut c_void, len)
}

unsafe extern "C" fn get_held(ctx: *mut c_void, at: u64, buf: *mut c_void, len: usize) -> c_int {
    let b = unsafe { *(ctx as *const &[u8]) };
    let out = unsafe { std::slice::from_raw_parts_mut(buf as *mut u8, len) };
    let from = usize::try_from(at).ok();
    match from.and_then(|a| b.get(a..a.checked_add(len)?)) {
        Some(src) => {
            out.copy_from_slice(src);
            0
        }
        None => 1,
    }
}

/// An LSC1 file held in memory, b, read as read() reads one on disk: the
/// NPU's check clip, built into the app (npucheck.rs).
pub fn read_held(b: &[u8]) -> Option<(u32, Vec<f32>)> {
    samples(get_held, &b as *const &[u8] as *mut c_void, b.len() as u64)
}

/// The samples and rate of an LSC1 file of len bytes that get reads from
/// ctx.
fn samples(get: ReadFn, ctx: *mut c_void, len: u64) -> Option<(u32, Vec<f32>)> {
    let mut info = FileInfo::default();
    let mut size = 0usize;
    if unsafe { lsc_file_probe(get, ctx, len, &mut info, &mut size) } != 0 {
        return None;
    }
    let mut mem = vec![0u8; size];
    let mut r = std::ptr::null_mut();
    if unsafe { lsc_reader_open(&mut r, mem.as_mut_ptr() as *mut c_void, size, get, ctx, len) } != 0
    {
        return None;
    }
    // the reader has checked the count against the table, every record's
    // place in it and their CRCs; a file is the app's own, in its cache
    let n = usize::try_from(info.samples).ok()?;
    let mut x = vec![0f32; n];
    for (i, c) in x.chunks_mut(CHUNK as usize).enumerate() {
        let first = (i * CHUNK as usize) as u64;
        if unsafe { lsc_reader_read_f32(r, first, c.len(), c.as_mut_ptr()) } != 0 {
            return None;
        }
    }
    Some((info.sample_rate, x))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, x: &[f32]) -> (std::path::PathBuf, File, u64) {
        let p = std::env::temp_dir().join(format!("pkapp-lsc-{name}-{}", std::process::id()));
        let mut b = Vec::new();
        write(&mut b, 16_000, x).unwrap();
        std::fs::write(&p, &b).unwrap();
        assert_eq!(&b[..4], b"LSC1");
        (p.clone(), File::open(&p).unwrap(), b.len() as u64)
    }

    #[test]
    fn sixteen_bit_comes_back_exact() {
        let x: Vec<f32> = (0..200_001)
            // + 0.0: a sine rounded to 0 from below is -0.0, which no
            // 16-bit sample decodes to
            .map(|i| (((i as f32) * 0.003).sin() * 20_000.0).round() / 32768.0 + 0.0)
            .chain([-1.0, 32767.0 / 32768.0, 0.0])
            .collect();
        assert!(sixteen_bit(&x));
        let (p, f, len) = file("exact", &x);
        let (rate, y) = read(&f, len).unwrap();
        assert_eq!(rate, 16_000);
        assert!(x.iter().zip(&y).all(|(a, b)| a.to_bits() == b.to_bits()) && x.len() == y.len());
        // speech-like audio in well under f32's 4 bytes a sample
        assert!(len < x.len() as u64 * 2);
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn other_floats_come_back_rounded() {
        let x: Vec<f32> = (0..70_000)
            .map(|i| ((i as f32) * 0.001).sin() * 0.7)
            .chain([-0.0, 1.5, -1.5, f32::NAN, f32::MIN_POSITIVE])
            .collect();
        assert!(!sixteen_bit(&x));
        let (p, f, len) = file("round", &x);
        let (_, y) = read(&f, len).unwrap();
        assert_eq!(x.len(), y.len());
        assert!(x
            .iter()
            .zip(&y)
            .all(|(&a, &b)| b == round(a) as f32 / 32768.0));
        assert_eq!(y[y.len() - 4..y.len() - 2], [32767.0 / 32768.0, -1.0]);
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn a_cut_or_changed_file_does_not_read() {
        let x: Vec<f32> = (0..100_000)
            .map(|i| ((i % 200) as f32 - 100.0) / 32768.0)
            .collect();
        let (p, f, len) = file("cut", &x);
        assert!(read(&f, len - 1).is_none());
        let mut b = std::fs::read(&p).unwrap();
        b[100] ^= 1;
        std::fs::write(&p, &b).unwrap();
        assert!(read(&File::open(&p).unwrap(), len).is_none());
        let _ = std::fs::remove_file(p);
    }

    /// LSC_FILE=path: read a file, as from a device's cache, and say what it
    /// holds (cargo test --release lsc::tests::a_named_file -- --ignored
    /// --nocapture).
    #[test]
    #[ignore]
    fn a_named_file() {
        let p = std::env::var("LSC_FILE").expect("LSC_FILE");
        let f = File::open(&p).unwrap();
        let len = f.metadata().unwrap().len();
        let (rate, x) = read(&f, len).expect("a whole LSC1 file");
        let rms =
            (x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len().max(1) as f64).sqrt();
        println!(
            "{p}: {rate} Hz, {} samples ({:.1} s), {:.2} bits a sample, rms {:.4}, 16-bit {}",
            x.len(),
            x.len() as f64 / rate as f64,
            len as f64 * 8.0 / x.len().max(1) as f64,
            rms,
            sixteen_bit(&x)
        );
    }

    #[test]
    fn nothing_is_a_file_too() {
        let (p, f, len) = file("empty", &[]);
        assert_eq!(len, 48);
        assert_eq!(read(&f, len).unwrap().1.len(), 0);
        let _ = std::fs::remove_file(p);
    }
}
