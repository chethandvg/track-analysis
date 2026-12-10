// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! The mono mix that the peaks, the tempo and the key are computed from.

use crate::{Result, finite_samples, frames};

/// The mono mix of the interleaved buffer `x` of `channels` channels: for each frame, the sum
/// of its samples taken in channel order, divided by `channels`, all in `f32` (so the result
/// is the same on every platform). One channel is returned as it is.
pub fn mono_mix(x: &[f32], channels: usize) -> Result<Vec<f32>> {
    let n = frames(x.len(), channels)?;
    finite_samples(x)?;
    let mut out = Vec::with_capacity(n);
    mix_into(x, channels, &mut out);
    Ok(out)
}

/// Appends the mono mix of `x` (already checked: whole frames, finite samples) to `out`.
pub(crate) fn mix_into(x: &[f32], channels: usize, out: &mut Vec<f32>) {
    if channels == 1 {
        out.extend_from_slice(x);
        return;
    }
    let c = channels as f32;
    out.extend(
        x.chunks_exact(channels)
            .map(|f| f[1..].iter().fold(f[0], |s, &v| s + v) / c),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mean_of_the_channels() {
        assert_eq!(
            mono_mix(&[0.5, -0.25, 1.0, 1.0], 2).unwrap(),
            vec![0.125, 1.0]
        );
        assert_eq!(mono_mix(&[0.1, 0.2, 0.3], 1).unwrap(), vec![0.1, 0.2, 0.3]);
        assert_eq!(
            mono_mix(&[0.3, 0.3, 0.3], 3).unwrap(),
            vec![0.3_f32 * 3.0 / 3.0]
        );
        assert!(mono_mix(&[0.1, 0.2, 0.3], 2).is_err());
        assert!(mono_mix(&[0.1, f32::NAN], 2).is_err());
        assert!(mono_mix(&[], 2).unwrap().is_empty());
    }
}
