// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The loudness meter of the X700 on its own: 3 s of a 1 kHz tone at −20 dBFS, then M, S and the peak.
//! Run it in the Audio Tap: `cargo run -p wbs-mxl-explorer --example use_it`.
use wbs_mxl_explorer::loudness::Loudness;

fn main() {
    let rate = 48_000.0;
    let tone: Vec<f32> = (0..144_000).map(|n| 0.1 * (std::f32::consts::TAU * 1000.0 * (n % 48) as f32 / 48_000.0).sin()).collect();
    let mut meter = Loudness::new(rate, 2);
    meter.feed(&[tone.clone(), tone]); // one Vec for each channel, all the same length
    println!("M {:.1} LUFS, S {:.1} LUFS", meter.momentary().unwrap(), meter.short_term().unwrap()); // −20.0, −20.0
    println!("peaks {:?}", meter.take_peaks()); // 0.1 on each channel
}
