//! What About's bird sings when it is tapped: a second and a half of
//! 8-bit tune whose first four sounds are its name, ピ・キ・ー・ト (short,
//! short, long, short), and then two chirps. It lasts as long as the bubble
//! the bird draws as it chirps (ui/mascot.js, triggerChirp: 1.55 s).
//!
//! The sound is made here, from the notes below, for all the apps: no file
//! goes with them, and the desktop's, Android's and iOS's are the same tune,
//! to the last digit of a sample (processors round a sine differently). Four
//! voices, as an 8-bit console had: two pulse waves, a triangle for the bass
//! and noise for the beat, in the scale C D E G A.

use std::sync::OnceLock;

/// samples a second, one channel
pub const RATE: u32 = 44_100;
/// drawn at four times that, so that the pulses' edges don't ring back into
/// what is heard as wrong notes, and brought down through a low-pass
const OVER: usize = 4;
/// an eighth note, in seconds, at 176 beats a minute
const EIGHTH: f64 = 30.0 / 176.0;
/// the whole of it, in eighths, and the tenth of a second it dies away in
const LENGTH: f64 = 8.6;
/// the loudest sample: 9 dB under full, beside speech played at full
const PEAK: f64 = 0.354_813_389_233_575_5;

/// a note: when it starts and how long it is, in eighths, and its MIDI number
type Note = (f64, f64, i32);
const LEAD: [Note; 5] = [
    (0.0, 0.9, 76),
    (1.0, 0.9, 79),
    (2.0, 1.9, 84),
    (4.0, 0.9, 81),
    (5.0, 1.4, 84),
];
const SECOND: [Note; 3] = [(2.0, 1.9, 76), (4.0, 0.9, 76), (5.0, 1.4, 79)];
const BASS: [Note; 4] = [
    (0.0, 0.9, 48),
    (2.0, 0.9, 55),
    (4.0, 0.9, 53),
    (5.0, 1.3, 48),
];
const BEAT: [f64; 2] = [1.0, 3.0];
const CHIRPS: [f64; 2] = [6.5, 7.25];

/// The tune, 16-bit, made the first time it is asked for (a few hundredths
/// of a second) and kept.
pub fn samples() -> &'static [i16] {
    static MADE: OnceLock<Vec<i16>> = OnceLock::new();
    MADE.get_or_init(make)
}

/// The same as a WAV file's bytes, for a player that takes a file.
pub fn wav() -> &'static [u8] {
    static MADE: OnceLock<Vec<u8>> = OnceLock::new();
    MADE.get_or_init(|| {
        let s = samples();
        let n = (s.len() * 2) as u32;
        let mut w = Vec::with_capacity(44 + n as usize);
        w.extend_from_slice(b"RIFF");
        w.extend_from_slice(&(36 + n).to_le_bytes());
        w.extend_from_slice(b"WAVEfmt ");
        w.extend_from_slice(&16u32.to_le_bytes());
        w.extend_from_slice(&1u16.to_le_bytes()); // PCM
        w.extend_from_slice(&1u16.to_le_bytes()); // one channel
        w.extend_from_slice(&RATE.to_le_bytes());
        w.extend_from_slice(&(RATE * 2).to_le_bytes());
        w.extend_from_slice(&2u16.to_le_bytes());
        w.extend_from_slice(&16u16.to_le_bytes());
        w.extend_from_slice(b"data");
        w.extend_from_slice(&n.to_le_bytes());
        w.extend(s.iter().flat_map(|x| x.to_le_bytes()));
        w
    })
}

fn hz(midi: i32) -> f64 {
    440.0 * 2f64.powf(f64::from(midi - 69) / 12.0)
}

/// A note's loudness at sample i of n: 3 ms in, down toward floor, 20 ms out.
fn envelope(i: usize, n: usize, rate: f64, floor: f64) -> f64 {
    let (attack, release) = ((0.003 * rate) as usize, (0.02 * rate) as usize);
    let mut e = floor + (1.0 - floor) * (-(i as f64) / rate / 0.35).exp();
    if i < attack {
        e *= i as f64 / (attack - 1) as f64;
    }
    if i >= n - release {
        e *= (n - 1 - i) as f64 / (release - 1) as f64;
    }
    e
}

fn make() -> Vec<i16> {
    let rate = f64::from(RATE) * OVER as f64;
    let mut mix = vec![0.0; (LENGTH * EIGHTH * rate) as usize + rate as usize / 10];
    let mut add = |at: f64, n: usize, sound: &mut dyn FnMut(usize) -> f64| {
        let from = (at * EIGHTH * rate) as usize;
        for (i, m) in mix[from..].iter_mut().take(n).enumerate() {
            *m += sound(i);
        }
    };
    // a pulse wave, high for duty of its time, its middle at 0; the lead's
    // wavers a little once a note has been held for 0.12 s
    for (notes, duty, waver, floor, gain) in [
        (&LEAD[..], 0.25, 0.004, 0.45, 0.30),
        (&SECOND[..], 0.125, 0.0, 0.30, 0.15),
    ] {
        for &(at, long, midi) in notes {
            let n = (long * EIGHTH * rate) as usize;
            let mut phase = 0.0;
            add(at, n, &mut |i| {
                let t = i as f64 / rate;
                let held = ((t - 0.12) / 0.1).clamp(0.0, 1.0);
                let sway = (std::f64::consts::TAU * 6.5 * t).sin() * held * waver;
                phase += hz(midi) * (1.0 + sway) / rate;
                let high = if phase.fract() < duty { 1.0 } else { -1.0 };
                gain * (high - (2.0 * duty - 1.0)) * envelope(i, n, rate, floor)
            });
        }
    }
    // the bass: a triangle in sixteen steps
    for (at, long, midi) in BASS {
        let n = (long * EIGHTH * rate) as usize;
        add(at, n, &mut |i| {
            let p = (i as f64 * hz(midi) / rate).fract();
            let step = ((4.0 * (p - 0.5).abs() - 1.0) * 7.5).round() / 7.5;
            0.30 * step * envelope(i, n, rate, 0.8)
        });
    }
    // the beat: 35 ms of noise, a new value every twelve samples, from a
    // shift register as the console's was
    let mut bits: u16 = 1;
    for at in BEAT {
        add(at, (0.035 * rate) as usize, &mut |i| {
            if i % 12 == 0 {
                bits = bits >> 1 | ((bits ^ bits >> 1) & 1) << 14;
            }
            let x = if bits & 1 == 1 { 1.0 } else { -1.0 };
            0.07 * x * (-(i as f64) / rate / 0.009).exp()
        });
    }
    // the bird: a quick slide up, the second a little higher
    for (k, at) in CHIRPS.into_iter().enumerate() {
        let n = (0.085 * rate) as usize;
        let mut phase = 0.0;
        add(at, n, &mut |i| {
            let t = i as f64 / n as f64;
            phase += (1800.0 + 200.0 * k as f64) * 2f64.powf(0.75 * t) / rate;
            let high = if phase.fract() < 0.5 { 1.0 } else { -1.0 };
            0.15 * high * (std::f64::consts::PI * t).sin().powf(0.7)
        });
    }
    // down to RATE through a low-pass at 8 kHz, which also takes the edge off
    const TAPS: usize = 257;
    let mut low = [0.0; TAPS];
    for (i, l) in low.iter_mut().enumerate() {
        let x = 2.0 * 8000.0 / rate * (i as f64 - (TAPS / 2) as f64);
        let sinc = if x == 0.0 {
            1.0
        } else {
            (std::f64::consts::PI * x).sin() / (std::f64::consts::PI * x)
        };
        *l = sinc * (0.54 - 0.46 * (std::f64::consts::TAU * i as f64 / (TAPS - 1) as f64).cos());
    }
    let sum: f64 = low.iter().sum();
    let mut out: Vec<f64> = (0..mix.len())
        .step_by(OVER)
        .map(|c| {
            low.iter()
                .enumerate()
                .filter_map(|(i, l)| Some(l * mix.get((c + TAPS / 2).checked_sub(i)?)?))
                .sum::<f64>()
                / sum
        })
        .collect();
    let mean = out.iter().sum::<f64>() / out.len() as f64;
    let top = out.iter().map(|x| (x - mean).abs()).fold(0.0, f64::max);
    out.iter_mut().for_each(|x| *x = (*x - mean) * PEAK / top);
    out.iter().map(|x| (x * 32767.0) as i16).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As long as the bubble, never loud, and silent at both ends (no click).
    #[test]
    fn fits_the_bubble_and_starts_and_ends_quietly() {
        let s = samples();
        let seconds = s.len() as f64 / f64::from(RATE);
        assert!((1.5..1.65).contains(&seconds), "{seconds} s");
        let top = s.iter().map(|x| x.unsigned_abs()).max().unwrap();
        assert!((11_600..=11_627).contains(&top), "{top}");
        assert!(s[..8]
            .iter()
            .chain(&s[s.len() - 400..])
            .all(|x| x.unsigned_abs() < 600));
        assert_eq!(wav().len(), 44 + 2 * s.len());
    }

    /// Each of the lead's notes is heard where it should be: its pitch is
    /// stronger there than the two a semitone away (Goertzel's filter).
    #[test]
    fn sings_its_notes() {
        let s = samples();
        let strength = |from: usize, n: usize, f: f64| {
            let k = 2.0 * (std::f64::consts::TAU * f / f64::from(RATE)).cos();
            let (a, b) = s[from..from + n]
                .iter()
                .fold((0.0, 0.0), |(a, b), &x| (f64::from(x) + k * a - b, a));
            a * a + b * b - k * a * b
        };
        for (at, _, midi) in LEAD {
            let from = ((at + 0.15) * EIGHTH * f64::from(RATE)) as usize;
            let n = (0.6 * EIGHTH * f64::from(RATE)) as usize;
            let own = strength(from, n, hz(midi));
            assert!(own > 2.0 * strength(from, n, hz(midi - 1)), "{midi}");
            assert!(own > 2.0 * strength(from, n, hz(midi + 1)), "{midi}");
        }
    }
}
