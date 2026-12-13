// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! True peak (dBTP), ITU-R BS.1770-4 Annex 2: 4× oversampling with the standard's 48-tap polyphase interpolator
//! (4 phases × 12 taps); the true peak of a sample is the largest |y| of the four phases and |x| itself.
//!
//! Why: XTM issue #116 (DSP audit 1.1). Delivery rules limit true peak, not sample peak; the sample peak under-reads
//! inter-sample overs by up to about 3 dB. The twin of the XTM's `assembly/core/truePeak.ts` and
//! `src/audio/engine/true-peak.ts`: the three read alike (the same table, the same test).

/// The 48 coefficients of BS.1770-4 Annex 2: `COEF[p][k]` = phase p, tap k (tap k multiplies the sample k back).
pub const COEF: [[f64; 12]; 4] = [
    [
        0.0017089843750,
        0.0109863281250,
        -0.0196533203125,
        0.0332031250000,
        -0.0594482421875,
        0.1373291015625,
        0.9721679687500,
        -0.1022949218750,
        0.0476074218750,
        -0.0266113281250,
        0.0148925781250,
        -0.0083007812500,
    ],
    [
        -0.0291748046875,
        0.0292968750000,
        -0.0517578125000,
        0.0891113281250,
        -0.1665039062500,
        0.4650878906250,
        0.7797851562500,
        -0.2003173828125,
        0.1015625000000,
        -0.0582275390625,
        0.0330810546875,
        -0.0189208984375,
    ],
    [
        -0.0189208984375,
        0.0330810546875,
        -0.0582275390625,
        0.1015625000000,
        -0.2003173828125,
        0.7797851562500,
        0.4650878906250,
        -0.1665039062500,
        0.0891113281250,
        -0.0517578125000,
        0.0292968750000,
        -0.0291748046875,
    ],
    [
        -0.0083007812500,
        0.0148925781250,
        -0.0266113281250,
        0.0476074218750,
        -0.1022949218750,
        0.9721679687500,
        0.1373291015625,
        -0.0594482421875,
        0.0332031250000,
        -0.0196533203125,
        0.0109863281250,
        0.0017089843750,
    ],
];

/// The interpolator of one channel: the last 12 samples, written twice so a window is always contiguous.
///
/// Why: each channel keeps its history from block to block, so an over across a block edge is found.
#[derive(Clone, Debug, Default)]
pub struct TruePeak {
    h: [f64; 24],
    pos: usize,
}

impl TruePeak {
    /// A cleared interpolator. Why: a new flow starts from silence.
    pub fn new() -> TruePeak {
        TruePeak::default()
    }

    /// Pushes one sample and gives its true peak magnitude (linear). Why: the per-sample step of every meter.
    #[inline]
    pub fn step(&mut self, x: f32) -> f32 {
        let x = x as f64;
        let p = self.pos;
        self.h[p] = x;
        self.h[p + 12] = x;
        let mut m = x.abs();
        for c in &COEF {
            let mut y = 0.0;
            for (k, ck) in c.iter().enumerate() {
                y += ck * self.h[p + 12 - k];
            }
            m = m.max(y.abs());
        }
        self.pos = if p == 11 { 0 } else { p + 1 };
        m as f32
    }

    /// The largest true peak of `x` (linear). Why: a block's one value for the bars.
    pub fn block(&mut self, x: &[f32]) -> f32 {
        x.iter().fold(0f32, |m, &v| m.max(self.step(v)))
    }
}

/// dBTP of a linear true peak; None at silence. Why: JSON has no −∞; the face shows a dash.
pub fn dbtp(p: f32) -> Option<f64> {
    (p > 0.0).then(|| 20.0 * (p as f64).log10())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The done-when of #116: √2 sin(πn/2 + π/4) has samples at ±1.0 (0 dBFS) and its crest between them at +3.01 dB.
    #[test]
    fn quarter_rate_sine_at_45_degrees_reads_plus_3_dbtp() {
        let x: Vec<f32> = (0..4800)
            .map(|n| {
                (2f64.sqrt()
                    * (std::f64::consts::FRAC_PI_2 * n as f64 + std::f64::consts::FRAC_PI_4).sin())
                    as f32
            })
            .collect();
        let sample = x.iter().fold(0f32, |m, v| m.max(v.abs()));
        let mut tp = TruePeak::new();
        tp.block(&x[..1024]);
        let t = dbtp(tp.block(&x[1024..])).unwrap();
        assert!(
            (20.0 * (sample as f64).log10()).abs() <= 0.1,
            "sample peak {sample}"
        );
        assert!((t - 3.0).abs() <= 0.1, "true peak {t}");
    }

    /// In band the true peak is the sample peak: 997 Hz at −6 dBFS reads −6 dBTP.
    #[test]
    fn in_band_sine_reads_its_peak() {
        let a = 10f64.powf(-6.0 / 20.0);
        let x: Vec<f32> = (0..4800)
            .map(|n| (a * (2.0 * std::f64::consts::PI * 997.0 * n as f64 / 48_000.0).sin()) as f32)
            .collect();
        let t = dbtp(TruePeak::new().block(&x)).unwrap();
        assert!((t + 6.0).abs() <= 0.1, "{t}");
    }

    /// Phases 0 and 3, 1 and 2 mirror each other (a linear-phase interpolator).
    #[test]
    fn the_table_mirrors() {
        for k in 0..12 {
            assert_eq!(COEF[0][k], COEF[3][11 - k]);
            assert_eq!(COEF[1][k], COEF[2][11 - k]);
        }
    }

    /// An over across a block edge is found: the history carries over.
    #[test]
    fn blocks_of_one_read_as_one_block() {
        let x: Vec<f32> = (0..999).map(|n| ((n as f32) * 1.7).sin() * 0.9).collect();
        let whole = TruePeak::new().block(&x);
        let mut tp = TruePeak::new();
        let pieces = x.chunks(7).fold(0f32, |m, c| m.max(tp.block(c)));
        assert_eq!(whole, pieces);
    }
}
