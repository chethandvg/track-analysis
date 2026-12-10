// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! A fingerprint of the decoded audio, so that a track is analysed once and its results are
//! kept under this key.

use crate::{Result, finite_samples, frames, sample_rate};
use std::hash::Hasher;
use twox_hash::XxHash64;

/// The first bytes hashed; a new version of the fingerprint changes them.
const HEADER: &[u8] = b"track-analysis fingerprint 1";

/// Samples converted to bytes at a time.
const CHUNK: usize = 2048;

/// A sample as the 16-bit value the engine holds: `round(x · 32768)` (halves away from 0),
/// limited to −32768 … 32767.
#[inline]
fn to_i16(x: f32) -> i16 {
    (x * 32768.0).round().clamp(-32768.0, 32767.0) as i16
}

/// The fingerprint of audio fed in chunks: [`push`](Self::push) the interleaved samples in
/// order, then [`finish`](Self::finish). The result does not depend on how the audio is cut
/// into chunks.
///
/// It is the 64-bit XXH64 hash (seed 0) of these bytes: the ASCII text
/// `track-analysis fingerprint 1`; the sample rate and the channel count, each as a 32-bit
/// little-endian number; every sample as a 16-bit little-endian number (`round(x · 32768)`,
/// halves away from 0, limited to −32768 … 32767: the 16-bit form the engine holds, and the
/// exact samples of a 16-bit file that the decoder divided by 32768); and the number of frames
/// as a 64-bit little-endian number. It is written as 16 lower-case hexadecimal digits.
///
/// The same file decoded at another sample rate, or by a decoder that rounds differently,
/// gives another fingerprint; then the track is analysed again.
#[derive(Clone)]
pub struct Fingerprinter {
    hash: XxHash64,
    channels: usize,
    frames: u64,
}

impl Fingerprinter {
    /// A fingerprint of `channels` interleaved channels at `sr`.
    pub fn new(sr: u32, channels: usize) -> Result<Self> {
        sample_rate(sr)?;
        frames(0, channels)?;
        let mut hash = XxHash64::with_seed(0);
        hash.write(HEADER);
        hash.write(&sr.to_le_bytes());
        hash.write(&(channels as u32).to_le_bytes());
        Ok(Self {
            hash,
            channels,
            frames: 0,
        })
    }

    /// Adds interleaved samples: whole frames, finite values only.
    pub fn push(&mut self, x: &[f32]) -> Result<()> {
        frames(x.len(), self.channels)?;
        finite_samples(x)?;
        self.feed(x);
        Ok(())
    }

    /// Adds samples that are already checked.
    pub(crate) fn feed(&mut self, x: &[f32]) {
        let mut bytes = [0u8; 2 * CHUNK];
        for chunk in x.chunks(CHUNK) {
            for (b, &v) in bytes.chunks_exact_mut(2).zip(chunk) {
                b.copy_from_slice(&to_i16(v).to_le_bytes());
            }
            self.hash.write(&bytes[..2 * chunk.len()]);
        }
        self.frames += (x.len() / self.channels) as u64;
    }

    /// The fingerprint of everything pushed: 16 lower-case hexadecimal digits.
    pub fn finish(mut self) -> String {
        self.hash.write(&self.frames.to_le_bytes());
        format!("{:016x}", self.hash.finish())
    }
}

/// The fingerprint of the whole interleaved buffer `x` (`channels` channels at `sr`); see
/// [`Fingerprinter`].
pub fn fingerprint(x: &[f32], channels: usize, sr: u32) -> Result<String> {
    let mut f = Fingerprinter::new(sr, channels)?;
    f.push(x)?;
    Ok(f.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sixteen_bit_values() {
        let cases = [
            (0.0, 0),
            (1.0, 32767),
            (-1.0, -32768),
            (1.5, 32767),
            (-7.0, -32768),
            (0.5 / 32768.0, 1),
            (-0.5 / 32768.0, -1),
            (0.49 / 32768.0, 0),
            (12_345.0 / 32768.0, 12_345),
            (f32::MAX, 32767),
        ];
        for (x, q) in cases {
            assert_eq!(to_i16(x), q, "{x}");
        }
    }

    #[test]
    fn chunks_samples_rate_and_layout_all_count() {
        let x: Vec<f32> = (0..9000)
            .map(|i| ((i * 7919) % 2001) as f32 / 1000.0 - 1.0)
            .collect();
        let whole = fingerprint(&x, 2, 44_100).unwrap();
        let mut f = Fingerprinter::new(44_100, 2).unwrap();
        for c in x.chunks(1234) {
            f.push(c).unwrap();
        }
        assert_eq!(f.finish(), whole);
        assert_eq!(whole.len(), 16);
        assert!(
            whole
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        );
        let mut y = x.clone();
        y[4321] += 1.0 / 32768.0;
        assert_ne!(fingerprint(&y, 2, 44_100).unwrap(), whole);
        assert_ne!(fingerprint(&x, 2, 48_000).unwrap(), whole);
        assert_ne!(fingerprint(&x, 1, 44_100).unwrap(), whole);
        // Less than half a 16-bit step away from a 16-bit value, a change is not seen.
        assert_eq!(to_i16(0.25 + 0.2 / 32768.0), to_i16(0.25));
        assert!(fingerprint(&x[..3], 2, 44_100).is_err());
        assert!(fingerprint(&[f32::NAN, 0.0], 2, 44_100).is_err());
    }
}
