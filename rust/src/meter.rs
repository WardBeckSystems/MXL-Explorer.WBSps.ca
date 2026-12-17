// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The flow meters: peak and loudness of the flows that someone looks at.
//!
//! * A meter starts on the first GET of its flow and stops 5 s after the last GET ("lazy off screen").
//! * Max. `MAX_METERS` flows are metered at the same time, and of them max. `MAX_GST` official ones.
//! * A WBS flow is read from its ring (`ring.data`, planar Float32) each 50 ms.
//! * An official flow is read through GStreamer (gst.rs): a child process gives F32LE interleaved on its stdout.
//! * Each 200 ms the meter keeps the peaks and M / S; the history holds 5 minutes (1500 points).
//!
//! Why a separate file: the samples, the threads and the child processes are here; lib.rs only answers the GETs.

use crate::loudness::Loudness;
use crate::scan::{self, FlowDef, Format};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Most flows metered at the same time. Why: each meter is a thread. The IN and OUT meters of a module's circuit board
/// are two, and one board after the other on two pages found the four of before taken (XTM.WBSps.ca#165).
pub const MAX_METERS: usize = 16;
/// Most official flows metered at the same time. Why: each of these is a child process too.
pub const MAX_GST: usize = 4;
/// A meter stops this long after its last GET. Why: a flow that nobody looks at is not read.
pub const IDLE: Duration = Duration::from_secs(5);
/// Interval of the history and of the peaks, in ms. Why: the face polls at 250 ms; 200 ms keeps each poll new.
pub const EVERY_MS: u64 = 200;
/// History length: 5 minutes of points. Why: the analyzers keep 5 minutes, never more.
pub const HISTORY: usize = (300_000 / EVERY_MS) as usize;
/// The ring reader's tick. Why: 50 ms keeps the reads small and the M window current.
const TICK: Duration = Duration::from_millis(50);

/// What a meter shows. Why: the meter thread writes it, the GETs read it.
struct Level {
    loud: Loudness,
    peaks: Vec<f32>,
    /// true peaks of the last interval (XTM#116)
    tps: Vec<f32>,
    momentary: Option<f64>,
    short_term: Option<f64>,
    history: VecDeque<[Option<f32>; 2]>,
    /// points pushed since the start (the GET's `since` counts from it)
    pushed: u64,
    frames: u64,
    error: String,
}

/// One meter: its flow, the time of its last GET, its level.
///
/// Why: the registry finds a meter by its flow, and the thread stops when `asked` is old.
pub struct Meter {
    def: FlowDef,
    domain_dir: PathBuf,
    started: Instant,
    asked: Mutex<Instant>,
    stop: AtomicBool,
    level: Mutex<Level>,
}

/// Locks a mutex; a panic in another holder does not stop the meter. Why: the meters must not poison each other.
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The meters that run, by `<domain>/<flow>`. Why: one meter for each flow, however many faces look at it.
fn registry() -> &'static Mutex<HashMap<String, Arc<Meter>>> {
    static R: OnceLock<Mutex<HashMap<String, Arc<Meter>>>> = OnceLock::new();
    R.get_or_init(Default::default)
}

/// Gives the meter of `def` (in `domain_dir`), and starts it on the first call.
///
/// Why: GET /api/mxl/explorer/flow calls it each poll; the call also keeps the meter running.
/// Errors: the flow is not audio, or `MAX_METERS` meters (`MAX_GST` for an official flow) run already.
pub fn ask(key: &str, def: &FlowDef, domain_dir: &Path) -> Result<Arc<Meter>, String> {
    let mut r = lock(registry());
    if let Some(m) = r.get(key) {
        if m.def == *def {
            *lock(&m.asked) = Instant::now();
            return Ok(m.clone());
        }
        // The writer made the flow again with another format (a mixer whose input became wider): the old meter ends.
        m.stop.store(true, Ordering::Relaxed);
        r.remove(key);
    }
    if !def.is_audio() {
        return Err(format!("{} is not audio: it is listed only", def.media_type));
    }
    let gst = r.values().filter(|m| matches!(m.def.format, Format::Mxl)).count();
    for (full, max) in [(r.len() >= MAX_METERS, MAX_METERS), (matches!(def.format, Format::Mxl) && gst >= MAX_GST, MAX_GST)] {
        if full {
            return Err(format!("{max} flows are metered already: close one, or wait 5 s"));
        }
    }
    let m = Arc::new(Meter {
        def: def.clone(),
        domain_dir: domain_dir.to_path_buf(),
        started: Instant::now(),
        asked: Mutex::new(Instant::now()),
        stop: AtomicBool::new(false),
        level: Mutex::new(Level {
            loud: Loudness::new(def.rate.unwrap_or(48000.0), def.channels.max(1)),
            peaks: vec![0.0; def.channels.max(1)],
            tps: vec![0.0; def.channels.max(1)],
            momentary: None,
            short_term: None,
            history: VecDeque::with_capacity(HISTORY),
            pushed: 0,
            frames: 0,
            error: String::new(),
        }),
    });
    r.insert(key.to_string(), m.clone());
    let (m2, k2) = (m.clone(), key.to_string());
    let spawned = std::thread::Builder::new().name("mxl-explorer-meter".into()).spawn(move || {
        run(&m2);
        let mut r = lock(registry());
        // (not the meter that came after this one, see `ask`)
        if r.get(&k2).is_some_and(|m| Arc::ptr_eq(m, &m2)) {
            r.remove(&k2);
        }
    });
    if let Err(e) = spawned {
        r.remove(key);
        return Err(format!("meter thread: {e}"));
    }
    Ok(m)
}

/// The flow ids that are metered now. Why: the plugin's device lists what it reads (BCP-008 status).
pub fn metered() -> Vec<String> {
    lock(registry()).values().map(|m| m.def.id.clone()).collect()
}

/// The dBFS value of a linear peak, rounded to 0.1 dB; None for silence. Why: the face draws bars in dBFS.
fn dbfs(p: f32) -> Option<f64> {
    (p > 0.0).then(|| ((20.0 * (p as f64).log10()) * 10.0).round() / 10.0)
}

/// A LUFS value rounded to 0.1, None when it is not a number (silence or a window not yet full).
///
/// Why: JSON has no −∞; the face shows a dash.
fn round1(v: Option<f64>) -> Option<f32> {
    v.filter(|x| x.is_finite()).map(|x| ((x * 10.0).round() / 10.0) as f32)
}

impl Meter {
    /// The meter's readout: peaks (sample peak dBFS and true peak dBTP), M, S, and the history after point `since` (all of it when `since` is None).
    ///
    /// Why: the face asks only for the points it does not have, so a 250 ms poll stays small.
    pub fn readout(&self, since: Option<u64>) -> Value {
        let l = lock(&self.level);
        let have = l.history.len() as u64;
        let first = l.pushed - have; // the number of the oldest point kept
        let from = match since {
            Some(s) if s >= first && s <= l.pushed => (s - first) as usize,
            _ => 0,
        };
        let points: Vec<Value> = l.history.iter().skip(from).map(|p| json!([p[0], p[1]])).collect();
        json!({
            "metering": {
                "source": match self.def.format { Format::Wbs => "ring", Format::Mxl => "gstreamer" },
                "running_s": (self.started.elapsed().as_secs_f64() * 10.0).round() / 10.0,
                "frames": l.frames,
                "error": l.error,
            },
            "peak_dbfs": l.peaks.iter().map(|p| dbfs(*p)).collect::<Vec<_>>(),
            "tp_dbtp": l.tps.iter().map(|p| dbfs(*p)).collect::<Vec<_>>(),
            "momentary_lufs": round1(l.momentary),
            "short_term_lufs": round1(l.short_term),
            "history": {"every_ms": EVERY_MS, "max": HISTORY, "next": l.pushed, "from": first + from as u64, "points": points},
        })
    }

    /// Feeds samples into the loudness meter. Why: both readers end here.
    fn feed(&self, planar: &[Vec<f32>]) {
        let mut l = lock(&self.level);
        l.frames += planar.first().map_or(0, |c| c.len() as u64);
        l.loud.feed(planar);
    }

    /// Keeps one point: the peaks of the last 200 ms, M and S, into the history.
    ///
    /// Why: the face draws 5 minutes of M and S, and its peak bars read the last interval.
    fn publish(&self) {
        let mut l = lock(&self.level);
        l.peaks = l.loud.take_peaks();
        l.tps = l.loud.take_true_peaks();
        l.momentary = l.loud.momentary();
        l.short_term = l.loud.short_term();
        let p = [round1(l.momentary), round1(l.short_term)];
        if l.history.len() >= HISTORY {
            l.history.pop_front();
        }
        l.history.push_back(p);
        l.pushed += 1;
    }

    /// Writes the meter's fault (empty = none). Why: the FLOW module shows it as a dot alarm.
    fn set_error(&self, e: &str) {
        lock(&self.level).error = e.to_string();
    }

    /// True while a GET came in the last `IDLE`. Why: the thread stops when nobody looks.
    fn wanted(&self) -> bool {
        lock(&self.asked).elapsed() < IDLE && !self.stop.load(Ordering::Relaxed)
    }
}

/// The meter's thread: reads its flow until nobody asks for 5 s.
///
/// Why: one thread for each metered flow; it ends by itself.
fn run(m: &Arc<Meter>) {
    match m.def.format {
        Format::Wbs => run_ring(m),
        Format::Mxl => run_gst(m),
    }
}

/// Reads `count` frames of each channel from ring position `start` of a WBS `ring.data` (planar, wrapping).
///
/// Why: the WBS ring holds channel c at `c × buffer_length` floats; a read can wrap at the end of the ring.
pub fn read_ring(f: &mut std::fs::File, len: usize, channels: usize, start: usize, count: usize) -> Vec<Vec<f32>> {
    (0..channels)
        .map(|c| {
            let mut out = Vec::with_capacity(count);
            let (mut pos, mut left) = (start % len, count.min(len));
            while left > 0 {
                let take = left.min(len - pos);
                let mut raw = vec![0u8; take * 4];
                let ok = f.seek(SeekFrom::Start(((c * len + pos) * 4) as u64)).is_ok() && f.read_exact(&mut raw).is_ok();
                if !ok {
                    raw.fill(0);
                }
                out.extend(raw.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])));
                left -= take;
                pos = 0;
            }
            out
        })
        .collect()
}

/// The WBS reader: each 50 ms, the frames between the last head and the new head.
///
/// Why: a WBS flow's ring is a file in shared memory; reading it costs no copy of the writer's work. The first read
/// takes the last 3 s, so S is full at once.
fn run_ring(m: &Arc<Meter>) {
    let d = &m.def;
    let len = d.buffer_length;
    let rate = d.rate.unwrap_or(48000.0) as usize;
    if len == 0 {
        return m.set_error("the flow has no ring length");
    }
    let open = || std::fs::File::open(d.dir.join("ring.data"));
    let mut file = match open() {
        Ok(f) => f,
        Err(e) => return m.set_error(&format!("ring.data: {e}")),
    };
    let mut last: Option<usize> = None;
    let mut next_pub = Instant::now();
    while m.wanted() {
        if let Some(rt) = scan::runtime(d) {
            let head = rt.head as usize % len;
            let (start, n) = match last {
                None => ((head + len - (3 * rate).min(len - 1)) % len, (3 * rate).min(len - 1)),
                Some(l) => (l, (head + len - l) % len),
            };
            // a reader more than half a ring behind skips to the live edge
            let n = if n > len / 2 { 0 } else { n };
            if n > 0 {
                let planar = read_ring(&mut file, len, d.channels.max(1), start, n);
                m.feed(&planar);
            }
            last = Some(head);
            m.set_error("");
        } else {
            m.set_error("ring.header: not readable");
        }
        if Instant::now() >= next_pub {
            m.publish();
            next_pub = next_tick(next_pub);
            // The writer made the flow again: its ring is a new file, and the open one is deleted.
            if let (Ok(new), Ok(old)) = (open(), file.metadata()) {
                if !new.metadata().is_ok_and(|n| same_file(&n, &old)) {
                    (file, last) = (new, None);
                }
            }
        }
        std::thread::sleep(TICK);
    }
}

/// Gives true when both are the same file. Why: a flow that its writer made again has a new `ring.data`.
#[cfg(unix)]
fn same_file(a: &std::fs::Metadata, b: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    (a.dev(), a.ino()) == (b.dev(), b.ino())
}
/// Gives true when both are the same file, as well as the file times tell it. Why: see the Unix one.
#[cfg(not(unix))]
fn same_file(a: &std::fs::Metadata, b: &std::fs::Metadata) -> bool {
    a.created().ok() == b.created().ok()
}

/// The time of the next history point: 200 ms on, or now when the thread fell behind by more than 1 s.
///
/// Why: the points stay 200 ms apart on average, and a stalled thread does not push a burst of copies.
fn next_tick(t: Instant) -> Instant {
    let n = t + Duration::from_millis(EVERY_MS);
    let now = Instant::now();
    if n + Duration::from_secs(1) < now { now } else { n }
}

/// De-interleaves F32LE frames into planar channels. Why: GStreamer gives interleaved samples, the meter planar.
pub fn deinterleave(bytes: &[u8], channels: usize) -> Vec<Vec<f32>> {
    let frames = bytes.len() / 4 / channels.max(1);
    let mut out = vec![Vec::with_capacity(frames); channels];
    for (i, b) in bytes.chunks_exact(4).take(frames * channels).enumerate() {
        out[i % channels].push(f32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    }
    out
}

/// The GStreamer reader: a gst-launch-1.0 child, its stdout read on a second thread. A child that ends starts again
/// after 2 s while the flow is wanted.
///
/// Why: official MXL flows are read through GStreamer mxlsrc (user, 2026-12-12: "this requires the G-streamer
/// input").
fn run_gst(m: &Arc<Meter>) {
    let ch = m.def.channels.max(1);
    let mut next_pub = Instant::now();
    while m.wanted() {
        let mut child = match crate::gst::spawn(&m.domain_dir, &m.def.id) {
            Ok(c) => c,
            Err(e) => {
                m.set_error(&e);
                m.publish();
                std::thread::sleep(Duration::from_secs(2));
                continue;
            }
        };
        m.set_error("");
        let tail = Arc::new(Mutex::new(String::new()));
        if let Some(err) = child.stderr.take() {
            let tail = tail.clone();
            let _ = std::thread::Builder::new().name("mxl-explorer-gst-err".into()).spawn(move || {
                for line in BufReader::new(err).lines().map_while(Result::ok) {
                    let line = line.trim().to_string();
                    if !line.is_empty() {
                        *lock(&tail) = line;
                    }
                }
            });
        }
        let done = Arc::new(AtomicBool::new(false));
        if let Some(mut out) = child.stdout.take() {
            let (m2, done2) = (m.clone(), done.clone());
            let _ = std::thread::Builder::new().name("mxl-explorer-gst-rd".into()).spawn(move || {
                let frame = 4 * ch;
                let mut buf = vec![0u8; 1024 * frame];
                let mut keep: Vec<u8> = Vec::new();
                while let Ok(n) = out.read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    keep.extend_from_slice(&buf[..n]);
                    let whole = keep.len() / frame * frame;
                    if whole > 0 {
                        m2.feed(&deinterleave(&keep[..whole], ch));
                        keep.drain(..whole);
                    }
                }
                done2.store(true, Ordering::Release);
            });
        }
        while m.wanted() && !done.load(Ordering::Acquire) {
            if Instant::now() >= next_pub {
                m.publish();
                next_pub += Duration::from_millis(EVERY_MS);
            }
            std::thread::sleep(TICK);
        }
        let _ = child.kill();
        let _ = child.wait();
        if m.wanted() {
            let t = lock(&tail).clone();
            m.set_error(&format!("GStreamer stopped{}", if t.is_empty() { String::new() } else { format!(": {t}") }));
            m.publish();
            std::thread::sleep(Duration::from_secs(2));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deinterleave_splits_frames() {
        let v: Vec<u8> = [1.0f32, 2.0, 3.0, 4.0, 5.0].iter().flat_map(|f| f.to_le_bytes()).collect();
        assert_eq!(deinterleave(&v, 2), vec![vec![1.0, 3.0], vec![2.0, 4.0]]);
    }

    #[test]
    fn ring_reads_wrap() {
        let p = std::env::temp_dir().join(format!("wbs-mxl-explorer-ring-{}", std::process::id()));
        // 2 channels × 4 frames: ch0 = 0 1 2 3, ch1 = 10 11 12 13
        let v: Vec<u8> = [0.0f32, 1.0, 2.0, 3.0, 10.0, 11.0, 12.0, 13.0].iter().flat_map(|f| f.to_le_bytes()).collect();
        std::fs::write(&p, v).unwrap();
        let mut f = std::fs::File::open(&p).unwrap();
        assert_eq!(read_ring(&mut f, 4, 2, 3, 3), vec![vec![3.0, 0.0, 1.0], vec![13.0, 10.0, 11.0]]);
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn decibels() {
        assert_eq!(dbfs(0.1), Some(-20.0));
        assert_eq!(dbfs(0.0), None);
        assert_eq!(round1(Some(f64::NEG_INFINITY)), None);
        assert_eq!(round1(Some(-23.04)), Some(-23.0));
    }
}
