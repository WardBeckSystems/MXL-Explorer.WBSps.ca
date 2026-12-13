// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! Loudness to ITU-R BS.1770: the K-weighting filter, momentary (400 ms) and short-term (3 s) loudness, in LUFS.
//!
//! * The K-weighting is two biquads: a high shelf (+4 dB above approx. 1.5 kHz) and a high pass (approx. 38 Hz). The
//!   coefficients come from the analogue prototypes, so the filter is correct at each sample rate (the values in
//!   BS.1770 are for 48 kHz only).
//! * The weighted mean square goes into 100 ms blocks. Momentary loudness is the mean of the last 4 blocks, short-term
//!   loudness the mean of the last 30 blocks. M and S have no gate.
//! * Channel weights: 1.0 for each channel. For a 6-channel flow (L R C LFE Ls Rs), the LFE (index 3) has weight 0
//!   and Ls, Rs (index 4, 5) have weight 1.41 (BS.1770 table 3).
//!
//! Why a separate file: the meters (meter.rs) feed it from the WBS ring and from GStreamer alike, and its tests need
//! no flow.

use std::collections::VecDeque;

/// Short-term window in 100 ms blocks. Why: BS.1770 / EBU R 128 short-term loudness is 3 s.
pub const SHORT_BLOCKS: usize = 30;
/// Momentary window in 100 ms blocks. Why: momentary loudness is 400 ms.
pub const MOMENTARY_BLOCKS: usize = 4;

/// One biquad, direct form II transposed, in f64.
///
/// Why: the K-weighting is two of them in series; f64 keeps the 38 Hz high pass stable at high sample rates.
#[derive(Clone, Copy, Debug, Default)]
pub struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    /// Filters one sample. Why: the meter filters each sample of each channel.
    #[inline]
    pub fn run(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// The two K-weighting stages for sample rate `fs` (Hz).
///
/// Why: BS.1770 gives the coefficients at 48 kHz only. These come from the same analogue shelf and high pass
/// (f0, Q and gain as fitted to the 48 kHz values), so 44.1 kHz and 96 kHz flows read the same as 48 kHz flows.
pub fn k_weighting(fs: f64) -> [Biquad; 2] {
    // stage 1: the head's high shelf
    let (f0, gain_db, q) = (1_681.974_450_955_533, 3.999_843_853_973_347, 0.707_175_236_955_419_6);
    let k = (std::f64::consts::PI * f0 / fs).tan();
    let vh = 10f64.powf(gain_db / 20.0);
    let vb = vh.powf(0.499_666_774_154_541_6);
    let a0 = 1.0 + k / q + k * k;
    let shelf = Biquad {
        b0: (vh + vb * k / q + k * k) / a0,
        b1: 2.0 * (k * k - vh) / a0,
        b2: (vh - vb * k / q + k * k) / a0,
        a1: 2.0 * (k * k - 1.0) / a0,
        a2: (1.0 - k / q + k * k) / a0,
        ..Default::default()
    };
    // stage 2: the RLB high pass
    let (f0, q) = (38.135_470_876_024_44, 0.500_327_037_323_877_3);
    let k = (std::f64::consts::PI * f0 / fs).tan();
    let a0 = 1.0 + k / q + k * k;
    let hp = Biquad {
        b0: 1.0,
        b1: -2.0,
        b2: 1.0,
        a1: 2.0 * (k * k - 1.0) / a0,
        a2: (1.0 - k / q + k * k) / a0,
        ..Default::default()
    };
    [shelf, hp]
}

/// The weight of each channel of a flow `channels` wide.
///
/// Why: BS.1770 leaves out the LFE and gives the surround channels +1.5 dB. Only a 6-channel flow is taken as 5.1
/// (L R C LFE Ls Rs); every other width is weighted 1.0.
pub fn weights(channels: usize) -> Vec<f64> {
    if channels == 6 {
        vec![1.0, 1.0, 1.0, 0.0, 1.41, 1.41]
    } else {
        vec![1.0; channels]
    }
}

/// Loudness in LUFS of a weighted mean square. Why: BS.1770 eq. 2 (−0.691 dB puts 997 Hz at 0 dB).
pub fn lufs(ms: f64) -> f64 {
    if ms > 0.0 {
        -0.691 + 10.0 * ms.log10()
    } else {
        f64::NEG_INFINITY
    }
}

/// A BS.1770 loudness meter for one flow.
///
/// Why: the FLOW module shows the flow's momentary and short-term loudness and five minutes of both.
pub struct Loudness {
    filters: Vec<[Biquad; 2]>,
    weights: Vec<f64>,
    block_len: usize,
    acc: f64,
    acc_n: usize,
    /// weighted mean square of each 100 ms block, newest last (max. SHORT_BLOCKS)
    blocks: VecDeque<f64>,
    /// sample peak of each channel since the last `take_peaks`
    peaks: Vec<f32>,
    /// true peak interpolator and true peak of each channel since the last `take_true_peaks` (XTM#116)
    tp: Vec<crate::truepeak::TruePeak>,
    tps: Vec<f32>,
}

impl Loudness {
    /// Makes a meter for `channels` channels at `rate` Hz.
    ///
    /// Why: each flow has its own width and rate, and the filters hold state for each channel.
    pub fn new(rate: f64, channels: usize) -> Loudness {
        let rate = if rate > 0.0 { rate } else { 48000.0 };
        Loudness {
            filters: vec![k_weighting(rate); channels],
            weights: weights(channels),
            block_len: ((rate / 10.0).round() as usize).max(1),
            acc: 0.0,
            acc_n: 0,
            blocks: VecDeque::with_capacity(SHORT_BLOCKS + 1),
            peaks: vec![0.0; channels],
            tp: vec![crate::truepeak::TruePeak::new(); channels],
            tps: vec![0.0; channels],
        }
    }

    /// Feeds planar samples (one slice for each channel, all the same length).
    ///
    /// Why: the ring reader gives planar samples; the GStreamer reader de-interleaves into planar first.
    pub fn feed(&mut self, planar: &[Vec<f32>]) {
        let n = planar.iter().map(Vec::len).min().unwrap_or(0);
        let chans = planar.len().min(self.filters.len());
        for i in 0..n {
            let mut sum = 0.0;
            for c in 0..chans {
                let x = planar[c][i];
                let a = x.abs();
                if a > self.peaks[c] {
                    self.peaks[c] = a;
                }
                let t = self.tp[c].step(x);
                if t > self.tps[c] {
                    self.tps[c] = t;
                }
                let w = self.weights[c];
                if w == 0.0 {
                    continue;
                }
                let [s, h] = &mut self.filters[c];
                let y = h.run(s.run(x as f64));
                sum += w * y * y;
            }
            self.acc += sum;
            self.acc_n += 1;
            if self.acc_n == self.block_len {
                self.blocks.push_back(self.acc / self.block_len as f64);
                if self.blocks.len() > SHORT_BLOCKS {
                    self.blocks.pop_front();
                }
                self.acc = 0.0;
                self.acc_n = 0;
            }
        }
    }

    /// Loudness of the mean of the last `n` blocks; None until `n` blocks are full.
    ///
    /// Why: a window that is not yet full would read low; the face shows a dash instead.
    fn window(&self, n: usize) -> Option<f64> {
        (self.blocks.len() >= n).then(|| lufs(self.blocks.iter().rev().take(n).sum::<f64>() / n as f64))
    }

    /// Momentary loudness (400 ms) in LUFS. Why: the FLOW module's M.
    pub fn momentary(&self) -> Option<f64> {
        self.window(MOMENTARY_BLOCKS)
    }

    /// Short-term loudness (3 s) in LUFS. Why: the FLOW module's S.
    pub fn short_term(&self) -> Option<f64> {
        self.window(SHORT_BLOCKS)
    }

    /// The sample peak of each channel since the last call, and a new start.
    ///
    /// Why: the FLOW module's peak bars show each 200 ms interval's highest sample.
    pub fn take_peaks(&mut self) -> Vec<f32> {
        let p = self.peaks.clone();
        self.peaks.iter_mut().for_each(|v| *v = 0.0);
        p
    }

    /// The true peak (BS.1770-4 Annex 2, 4× oversampled) of each channel since the last call, and a new start.
    ///
    /// Why: XTM#116: the FLOW module's bars can show dBTP beside the sample peak.
    pub fn take_true_peaks(&mut self) -> Vec<f32> {
        let p = self.tps.clone();
        self.tps.iter_mut().for_each(|v| *v = 0.0);
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `secs` seconds of a sine of `hz` and `amp` on channel `on` of `chans` channels at `fs`.
    fn sine(fs: f64, hz: f64, amp: f64, secs: f64, chans: usize, on: usize) -> Vec<Vec<f32>> {
        let n = (fs * secs) as usize;
        (0..chans)
            .map(|c| {
                (0..n)
                    .map(|i| if c == on { (amp * (2.0 * std::f64::consts::PI * hz * i as f64 / fs).sin()) as f32 } else { 0.0 })
                    .collect()
            })
            .collect()
    }

    // A sine of peak A has a mean square of A²/2. The K-weighting adds approx. +0.69 dB at 997 Hz, and the −0.691 dB
    // of eq. 2 takes it away. So a 0 dBFS 997 Hz sine on one channel reads −3.01 LUFS (BS.1770's own check), and a
    // −20 dBFS sine (peak 0.1) reads −20 − 3.01 = −23.01 LUFS.
    #[test]
    fn full_scale_997_hz_reads_minus_3_01() {
        for fs in [44100.0, 48000.0, 96000.0] {
            let mut l = Loudness::new(fs, 1);
            l.feed(&sine(fs, 997.0, 1.0, 4.0, 1, 0));
            let m = l.momentary().unwrap();
            let s = l.short_term().unwrap();
            assert!((m + 3.01).abs() < 0.05, "{fs}: M {m}");
            assert!((s + 3.01).abs() < 0.05, "{fs}: S {s}");
        }
    }

    #[test]
    fn minus_20_dbfs_1_khz_reads_minus_23() {
        let mut l = Loudness::new(48000.0, 2);
        l.feed(&sine(48000.0, 1000.0, 0.1, 3.5, 2, 0));
        let m = l.momentary().unwrap();
        assert!((m + 23.01).abs() < 0.05, "M {m}");
        let p = l.take_peaks();
        assert!((p[0] - 0.1).abs() < 1e-4 && p[1] == 0.0);
        assert_eq!(l.take_peaks(), vec![0.0, 0.0]);
    }

    #[test]
    fn windows_fill_before_they_read() {
        let mut l = Loudness::new(48000.0, 1);
        l.feed(&sine(48000.0, 1000.0, 0.1, 0.3, 1, 0));
        assert!(l.momentary().is_none());
        l.feed(&sine(48000.0, 1000.0, 0.1, 0.2, 1, 0));
        assert!(l.momentary().is_some());
        assert!(l.short_term().is_none());
    }

    #[test]
    fn lfe_is_left_out_and_surrounds_weigh_more() {
        let mut l = Loudness::new(48000.0, 6);
        l.feed(&sine(48000.0, 1000.0, 0.5, 1.0, 6, 3));
        assert_eq!(l.momentary(), Some(f64::NEG_INFINITY));
        let mut front = Loudness::new(48000.0, 6);
        front.feed(&sine(48000.0, 1000.0, 0.1, 1.0, 6, 0));
        let mut rear = Loudness::new(48000.0, 6);
        rear.feed(&sine(48000.0, 1000.0, 0.1, 1.0, 6, 4));
        let d = rear.momentary().unwrap() - front.momentary().unwrap();
        assert!((d - 10.0 * 1.41f64.log10()).abs() < 0.01, "{d}");
    }
}
