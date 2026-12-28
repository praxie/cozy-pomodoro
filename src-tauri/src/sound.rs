//! Two soft chimes, made here so there are no audio files to ship.
use std::f32::consts::TAU;

const RATE: u32 = 44_100;

#[derive(Clone, Copy)]
pub enum Chime { FocusDone, BreakDone }

/// (start in seconds, pitch in Hz)
fn notes(chime: Chime) -> &'static [(f32, f32)] {
    match chime {
        Chime::FocusDone => &[(0.0, 523.25), (0.17, 659.25), (0.34, 783.99), (0.55, 1046.5)],
        Chime::BreakDone => &[(0.0, 783.99), (0.22, 659.25)],
    }
}

/// A WAV file in memory. `volume` goes from 0 to 100.
fn wav(chime: Chime, volume: u8) -> Vec<u8> {
    let loudness = (f32::from(volume.min(100)) / 100.0).powi(2) * 0.5;
    let notes = notes(chime);
    let seconds = notes[notes.len() - 1].0 + 1.8;
    let count = (seconds * RATE as f32) as u32;
    let mut out = Vec::with_capacity(44 + count as usize * 2);
    out.extend(b"RIFF");
    out.extend((36 + count * 2).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(RATE.to_le_bytes());
    out.extend((RATE * 2).to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend((count * 2).to_le_bytes());
    for i in 0..count {
        let now = i as f32 / RATE as f32;
        let sample: f32 = notes.iter().filter(|(start, _)| now >= *start).map(|(start, pitch)| {
            let t = now - start;
            let bell = (TAU * pitch * t).sin()
                + 0.28 * (TAU * pitch * 2.0 * t).sin() * (-5.0 * t).exp()
                + 0.10 * (TAU * pitch * 3.01 * t).sin() * (-9.0 * t).exp();
            bell * (t / 0.008).min(1.0) * (-3.6 * t).exp()
        }).sum();
        let fade = ((seconds - now) / 0.1).min(1.0);
        out.extend((((sample * 0.45 * loudness * fade).clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    out
}

/// Plays without blocking. Volume 0 is silence.
pub fn play(chime: Chime, volume: u8) {
    use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_MEMORY, SND_NODEFAULT, SND_SYNC};
    if volume == 0 { return; }
    std::thread::spawn(move || {
        let wav = wav(chime, volume);
        // SAFETY: SND_SYNC returns when the sound is over, so `wav` outlives it.
        if unsafe { PlaySoundW(wav.as_ptr().cast(), std::ptr::null_mut(), SND_MEMORY | SND_SYNC | SND_NODEFAULT) } == 0 {
            eprintln!("could not play the chime");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peak(volume: u8) -> i16 {
        wav(Chime::FocusDone, volume)[44..].chunks(2).map(|b| i16::from_le_bytes([b[0], b[1]]).saturating_abs()).max().unwrap()
    }

    #[test]
    fn volume_changes_loudness_without_clipping() {
        assert_eq!(peak(0), 0);
        assert!(peak(30) > 100 && peak(30) < peak(60) && peak(60) < peak(100));
        assert!(peak(100) < 32_000, "{}", peak(100));
    }

    #[test]
    fn header_matches_the_content() {
        for chime in [Chime::FocusDone, Chime::BreakDone] {
            let w = wav(chime, 50);
            assert_eq!(u32::from_le_bytes(w[40..44].try_into().unwrap()) as usize, w.len() - 44);
            assert_eq!(u32::from_le_bytes(w[4..8].try_into().unwrap()) as usize, w.len() - 8);
        }
    }
}
