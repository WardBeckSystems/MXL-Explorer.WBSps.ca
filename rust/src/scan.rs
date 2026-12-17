// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The domain scan: each MXL domain under the shared-memory base and each flow in it, with its state.
//!
//! Two flow formats share the base:
//!
//! * **WBS** (`<domain>/<flow>/`): `flow_def.json`, `ring.header` (the 64-byte "MXL1" header: write head, write
//!   sequence, TAI time of the last write) and `ring.data` (planar Float32).
//! * **MXL** (the official SDK, `<domain>/<uuid>.mxl-flow/`): `flow_def.json` (NMOS style), `data` (the SDK's
//!   2048-byte `mxlFlowInfo`: `headIndex` at 0xC8, `lastWriteTime` at 0xD0, `lastReadTime` at 0xD8, TAI ns; the head index
//!   counts samples or grains since the TAI epoch, so it gives the time of the last write) and
//!   `channels` or `grains`.
//!
//! Why a separate file: the scan reads only headers and definitions. The meters (meter.rs) read samples. lib.rs
//! calls `Scanner::domains` and `Scanner::state` at most once a second, and only while a GET comes.

use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};

/// A flow is active while its last write is younger than this, in ms.
///
/// Why: writers commit a grain each 5 … 20 ms. A flow that has not written for 2 s has stopped.
pub const ACTIVE_MS: u64 = 2000;

/// "MXL1", the first 4 bytes of a WBS `ring.header`.
///
/// Why: the header is `<IIIIQQIIIIII8s>` (utils/mxl): magic, version, write head (u32 at 8), write sequence (u64 at 16),
/// TAI ns of the last write (u64 at 24). The scan reads only these, so it needs no ring library.
pub const WBS_MAGIC: u32 = 0x4D58_4C31;

/// Offset of `headIndex` in the official `data` file (`mxlFlowInfo.runtime`). Why: the SDK's flowinfo.h layout.
const MXL_RUNTIME_AT: u64 = 0xC8;

/// The format of a flow or a domain.
///
/// Why: the two formats have different files and are read in different ways (ring or GStreamer).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Wbs,
    Mxl,
}

impl Format {
    /// Gives the name the API uses. Why: the face shows it and picks the reader by it.
    pub fn name(self) -> &'static str {
        match self {
            Format::Wbs => "wbs",
            Format::Mxl => "mxl",
        }
    }
}

/// What `flow_def.json` says about a flow. Fields mirror the definition file.
#[derive(Clone, Debug, PartialEq)]
pub struct FlowDef {
    /// the flow's id (its folder's name when the file gives none)
    pub id: String,
    /// the name that a person reads (the id when the file gives none)
    pub label: String,
    /// the description (empty when the file gives none)
    pub description: String,
    /// for example `audio/float32` or `video/v210`
    pub media_type: String,
    /// samples a second (audio) or grains a second (video)
    pub rate: Option<f64>,
    /// audio channels (0 for video)
    pub channels: usize,
    /// WBS only: frames in each channel's ring
    pub buffer_length: usize,
    /// official only: the domain's label as the flow gives it
    pub domain_label: String,
    /// who wrote it: WBS or the official SDK
    pub format: Format,
    /// the flow's own folder
    pub dir: PathBuf,
}

impl FlowDef {
    /// True for an audio flow. Why: only audio flows have loudness; video flows are listed only.
    pub fn is_audio(&self) -> bool {
        self.media_type.starts_with("audio/")
    }
}

/// A rational `{numerator, denominator}` or a plain number as f64.
///
/// Why: the official definition gives rates as NMOS rationals, the WBS definition as numbers.
fn rate_of(v: &Value) -> Option<f64> {
    if let Some(n) = v.as_f64() {
        return (n > 0.0).then_some(n);
    }
    let n = v.get("numerator")?.as_f64()?;
    let d = v.get("denominator").and_then(Value::as_f64).unwrap_or(1.0);
    (n > 0.0 && d > 0.0).then_some(n / d)
}

/// Reads a flow's `flow_def.json` in the given format.
///
/// Why: the scan and the meters need the flow's id, label, rate and width. Errors give None, and the flow is not
/// listed.
pub fn parse_def(text: &str, format: Format, dir: &Path) -> Option<FlowDef> {
    let v: Value = serde_json::from_str(text).ok()?;
    let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let id = match format {
        Format::Wbs => s("flow_id"),
        Format::Mxl => s("id"),
    };
    let id = if id.is_empty() { dir.file_name()?.to_string_lossy().trim_end_matches(".mxl-flow").to_string() } else { id };
    let rate = v.get("sample_rate").and_then(rate_of).or_else(|| v.get("grain_rate").and_then(rate_of));
    Some(FlowDef {
        label: if s("label").is_empty() { id.clone() } else { s("label") },
        id,
        description: s("description"),
        media_type: s("media_type"),
        rate,
        channels: v.get("channel_count").and_then(Value::as_u64).unwrap_or(0) as usize,
        buffer_length: v.get("buffer_length").and_then(Value::as_u64).unwrap_or(0) as usize,
        domain_label: s("domain_label"),
        format,
        dir: dir.to_path_buf(),
    })
}

/// What the flow's header says now.
///
/// Why: the activity of a flow comes from its writer's own counters, not from the file times (an mmap write does
/// not always change them).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Runtime {
    /// WBS: ring position of the write head. MXL: the absolute `headIndex`.
    pub head: u64,
    /// WBS: the write sequence (one a write). MXL: the absolute `headIndex` again (samples).
    pub mark: u64,
    /// TAI ns of the last write (0 = not known)
    pub last_write_tai: u64,
    /// MXL only: TAI ns of the last read by a consumer (0 = never)
    pub last_read_tai: u64,
}

/// Reads `len` bytes at `at` of `path`. Why: the headers are small; one read each scan is cheap.
fn read_at(path: &Path, at: u64, len: usize) -> Option<Vec<u8>> {
    let mut f = std::fs::File::open(path).ok()?;
    f.seek(SeekFrom::Start(at)).ok()?;
    let mut b = vec![0u8; len];
    f.read_exact(&mut b).ok()?;
    Some(b)
}

/// u64 little endian at `o` of `b`. Why: both headers are little endian.
fn u64_at(b: &[u8], o: usize) -> u64 {
    let mut a = [0u8; 8];
    a.copy_from_slice(&b[o..o + 8]);
    u64::from_le_bytes(a)
}

/// Reads the runtime counters of a flow.
///
/// Why: the scan and the WBS ring reader use them. None when the header is missing or not valid.
pub fn runtime(def: &FlowDef) -> Option<Runtime> {
    match def.format {
        Format::Wbs => {
            let b = read_at(&def.dir.join("ring.header"), 0, 32)?;
            (b[0..4] == WBS_MAGIC.to_le_bytes()).then(|| Runtime {
                head: u32::from_le_bytes([b[8], b[9], b[10], b[11]]) as u64,
                mark: u64_at(&b, 16),
                last_write_tai: u64_at(&b, 24),
                last_read_tai: 0,
            })
        }
        Format::Mxl => {
            let b = read_at(&def.dir.join("data"), MXL_RUNTIME_AT, 24)?;
            let head = u64_at(&b, 0);
            // libmxl does not set lastWriteTime on each commit of a continuous flow. The head index counts samples
            // (grains for video) since the TAI epoch, so the head's own time is the time of the last write.
            let head_tai = def.rate.filter(|r| *r > 0.0 && head > 0).map_or(0, |r| (head as f64 * 1e9 / r) as u64);
            Some(Runtime { head, mark: head, last_write_tai: u64_at(&b, 8).max(head_tai), last_read_tai: u64_at(&b, 16) })
        }
    }
}

/// What the scan remembers of a flow between two scans.
///
/// Why: the write rate is the change of the counters between two scans, divided by the time between them.
#[derive(Clone, Copy, Debug)]
struct Track {
    at: Instant,
    rt: Runtime,
    write_rate_hz: Option<f64>,
    samples_s: Option<f64>,
}

/// One domain as found.
#[derive(Clone, Debug)]
pub struct Domain {
    /// the domain's id (its folder's name)
    pub id: String,
    /// the name that a person reads
    pub label: String,
    /// the description (empty when no file gives one)
    pub description: String,
    /// the domain's folder
    pub path: PathBuf,
    /// other names (symbolic links in the base) of this domain
    pub aliases: Vec<String>,
    pub flows: Vec<FlowDef>,
}

impl Domain {
    /// Gives the domain's format: "wbs", "mxl", "mixed" or "empty".
    ///
    /// Why: the face shows it, and an official domain needs GStreamer for its meters.
    pub fn format(&self) -> &'static str {
        let wbs = self.flows.iter().any(|f| f.format == Format::Wbs);
        let mxl = self.flows.iter().any(|f| f.format == Format::Mxl);
        match (wbs, mxl) {
            (true, true) => "mixed",
            (true, false) => "wbs",
            (false, true) => "mxl",
            _ => "empty",
        }
    }
}

/// The scanner: the definitions read so far (by file time) and the counters of the last scan.
///
/// Why: 400 flows a second must not re-read 400 definitions; the counters give the write rates.
#[derive(Default)]
pub struct Scanner {
    defs: HashMap<PathBuf, (SystemTime, Option<FlowDef>)>,
    tracks: HashMap<PathBuf, Track>,
}

/// The format of a directory in a domain: a flow of one of the two formats, or None (not a flow).
///
/// Why: a domain can hold other folders (a nested domain, `access`), which are not flows.
fn flow_format(dir: &Path) -> Option<Format> {
    let name = dir.file_name()?.to_string_lossy().to_string();
    if !dir.join("flow_def.json").is_file() {
        return None;
    }
    if name.ends_with(".mxl-flow") {
        Some(Format::Mxl)
    } else if dir.join("ring.header").is_file() {
        Some(Format::Wbs)
    } else {
        None
    }
}

impl Scanner {
    /// Gives the definition of the flow in `dir`, read again only when its file time changes.
    ///
    /// Why: definitions change seldom, and a scan reads a few hundred of them.
    fn def(&mut self, dir: &Path, format: Format) -> Option<FlowDef> {
        let p = dir.join("flow_def.json");
        let mtime = std::fs::metadata(&p).and_then(|m| m.modified()).ok()?;
        if let Some((t, d)) = self.defs.get(dir) {
            if *t == mtime {
                return d.clone();
            }
        }
        let d = std::fs::read_to_string(&p).ok().and_then(|t| parse_def(&t, format, dir));
        self.defs.insert(dir.to_path_buf(), (mtime, d.clone()));
        d
    }

    /// Lists each domain under `base` and each flow in it.
    ///
    /// Why: GET /api/mxl/explorer shows them. A symbolic link to a domain in the same base is an alias of that
    /// domain, not a second domain.
    pub fn domains(&mut self, base: &Path) -> Vec<Domain> {
        let mut out: Vec<Domain> = Vec::new();
        let mut links: Vec<(String, PathBuf)> = Vec::new();
        let Ok(rd) = std::fs::read_dir(base) else { return out };
        let mut entries: Vec<_> = rd.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let path = e.path();
            let id = e.file_name().to_string_lossy().to_string();
            if !path.is_dir() {
                continue;
            }
            if e.file_type().map(|t| t.is_symlink()).unwrap_or(false) {
                if let Ok(t) = std::fs::canonicalize(&path) {
                    if t.parent() == std::fs::canonicalize(base).ok().as_deref() {
                        links.push((id, t));
                        continue;
                    }
                }
            }
            let ddef: Value = std::fs::read_to_string(path.join("domain_def.json"))
                .ok()
                .and_then(|t| serde_json::from_str(&t).ok())
                .unwrap_or(Value::Null);
            let mut flows = Vec::new();
            if let Ok(fd) = std::fs::read_dir(&path) {
                let mut dirs: Vec<PathBuf> = fd.flatten().map(|f| f.path()).filter(|p| p.is_dir()).collect();
                dirs.sort();
                for d in dirs {
                    if let Some(fmt) = flow_format(&d) {
                        if let Some(def) = self.def(&d, fmt) {
                            flows.push(def);
                        }
                    }
                }
            }
            flows.sort_by(|a, b| a.label.to_lowercase().cmp(&b.label.to_lowercase()).then(a.id.cmp(&b.id)));
            let from_flow = flows.iter().find(|f| !f.domain_label.is_empty()).map(|f| f.domain_label.clone());
            let label = ddef.get("label").and_then(Value::as_str).map(String::from).or(from_flow).unwrap_or_else(|| id.clone());
            let description = ddef.get("description").and_then(Value::as_str).unwrap_or("").to_string();
            out.push(Domain { id, label, description, path, aliases: Vec::new(), flows });
        }
        for (name, target) in links {
            if let Some(d) = out.iter_mut().find(|d| std::fs::canonicalize(&d.path).ok().as_deref() == Some(target.as_path())) {
                d.aliases.push(name);
            }
        }
        let live: std::collections::HashSet<PathBuf> = out.iter().flat_map(|d| d.flows.iter().map(|f| f.dir.clone())).collect();
        self.defs.retain(|k, _| live.contains(k));
        self.tracks.retain(|k, _| live.contains(k));
        out
    }

    /// Gives the state of one flow now: active, age, write rate, head, and the rates measured since the last scan.
    ///
    /// Why: the FLOWS module shows a green lamp while a flow writes, and its age is the latency that a reader sees.
    pub fn state(&mut self, def: &FlowDef, now_tai: u64) -> Value {
        let now = Instant::now();
        let rt = runtime(def);
        let mut write_rate_hz = None;
        let mut samples_s = None;
        if let Some(rt) = rt {
            let prev = self.tracks.get(&def.dir).copied();
            let (mut wr, mut ss) = (None, None);
            if let Some(p) = prev {
                let dt = now.duration_since(p.at).as_secs_f64();
                // a scan that came too late (nobody looked) or too soon gives no rate; keep the last one
                if (0.2..=8.0).contains(&dt) {
                    let dhead = match def.format {
                        Format::Wbs if def.buffer_length > 0 => {
                            (rt.head as i64 - p.rt.head as i64).rem_euclid(def.buffer_length as i64) as f64
                        }
                        _ => rt.head.saturating_sub(p.rt.head) as f64,
                    };
                    ss = Some(dhead / dt);
                    if def.format == Format::Wbs {
                        wr = Some(rt.mark.saturating_sub(p.rt.mark) as f64 / dt);
                    }
                } else {
                    wr = p.write_rate_hz;
                    ss = p.samples_s;
                }
            }
            write_rate_hz = wr;
            samples_s = ss;
            self.tracks.insert(def.dir.clone(), Track { at: now, rt, write_rate_hz: wr, samples_s: ss });
        }
        let age_ms = rt.filter(|r| r.last_write_tai > 0).map(|r| now_tai.saturating_sub(r.last_write_tai) / 1_000_000);
        let read_age_ms = rt.filter(|r| r.last_read_tai > 0).map(|r| now_tai.saturating_sub(r.last_read_tai) / 1_000_000);
        let active = age_ms.map(|a| a < ACTIVE_MS).unwrap_or(false);
        let round = |v: Option<f64>| v.map(|x| (x * 10.0).round() / 10.0);
        let mut m = Map::new();
        m.insert("id".into(), json!(def.id));
        m.insert("label".into(), json!(def.label));
        m.insert("media_type".into(), json!(def.media_type));
        m.insert("rate".into(), json!(def.rate));
        m.insert("channels".into(), json!(def.channels));
        m.insert("format".into(), json!(def.format.name()));
        m.insert("active".into(), json!(active));
        m.insert("age_ms".into(), json!(age_ms));
        m.insert("write_rate_hz".into(), json!(round(write_rate_hz)));
        m.insert("samples_per_s".into(), json!(round(samples_s)));
        m.insert("head".into(), json!(rt.map(|r| r.head)));
        if def.format == Format::Mxl {
            m.insert("read_age_ms".into(), json!(read_age_ms));
        }
        Value::Object(m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scratch folder for one test. Why: tests must not touch the live /dev/shm/mxl.
    fn scratch(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("wbs-mxl-explorer-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn official_flow_def_parses() {
        let t = r#"{"id":"25030044-0440-4417-1000-000000000002","label":"POD-33-1kHz-Reference",
            "media_type":"audio/float32","sample_rate":{"numerator":48000,"denominator":1},"channel_count":2,
            "domain_label":"Ward-Beck Test Signals"}"#;
        let d = parse_def(t, Format::Mxl, Path::new("/x/25030044-0440-4417-1000-000000000002.mxl-flow")).unwrap();
        assert_eq!(d.id, "25030044-0440-4417-1000-000000000002");
        assert_eq!(d.label, "POD-33-1kHz-Reference");
        assert_eq!(d.rate, Some(48000.0));
        assert_eq!(d.channels, 2);
        assert!(d.is_audio());
        assert_eq!(d.domain_label, "Ward-Beck Test Signals");
        let v = parse_def(r#"{"label":"V","media_type":"video/v210","grain_rate":{"numerator":30000,"denominator":1001}}"#, Format::Mxl, Path::new("/x/abc.mxl-flow")).unwrap();
        assert_eq!(v.id, "abc");
        assert!((v.rate.unwrap() - 29.97).abs() < 0.01);
        assert!(!v.is_audio());
    }

    #[test]
    fn wbs_flow_def_parses() {
        let t = r#"{"domain_id":"domain-wbs-dmf-01","flow_id":"wbs-a566-bus1","label":"A566 BUS 1","media_type":"audio/float32","sample_rate":48000,"channel_count":1,"buffer_length":480000}"#;
        let d = parse_def(t, Format::Wbs, Path::new("/x/wbs-a566-bus1")).unwrap();
        assert_eq!((d.id.as_str(), d.rate, d.channels, d.buffer_length), ("wbs-a566-bus1", Some(48000.0), 1, 480000));
    }

    #[test]
    fn domain_scan_of_a_temp_dir() {
        let base = scratch("scan");
        // a WBS domain with one flow
        let f = base.join("domain-wbs").join("wbs-tone");
        std::fs::create_dir_all(&f).unwrap();
        std::fs::write(f.join("flow_def.json"), r#"{"flow_id":"wbs-tone","label":"TONE","media_type":"audio/float32","sample_rate":48000,"channel_count":2,"buffer_length":4800}"#).unwrap();
        let tai = wbs_common::current_tai_ns();
        let mut h = vec![0u8; 64];
        h[0..4].copy_from_slice(&WBS_MAGIC.to_le_bytes());
        h[8..12].copy_from_slice(&100u32.to_le_bytes());
        h[16..24].copy_from_slice(&7u64.to_le_bytes());
        h[24..32].copy_from_slice(&tai.to_le_bytes());
        std::fs::write(f.join("ring.header"), h).unwrap();
        // an official domain with one flow and a label
        let o = base.join("domain-mxl");
        let of = o.join("1234.mxl-flow");
        std::fs::create_dir_all(&of).unwrap();
        std::fs::write(o.join("domain_def.json"), r#"{"label":"Official"}"#).unwrap();
        std::fs::write(of.join("flow_def.json"), r#"{"id":"1234","label":"A","media_type":"audio/float32","sample_rate":{"numerator":48000,"denominator":1},"channel_count":2}"#).unwrap();
        let mut data = vec![0u8; 2048];
        data[0xC8..0xD0].copy_from_slice(&96000u64.to_le_bytes());
        data[0xD0..0xD8].copy_from_slice(&(tai - 10_000_000_000).to_le_bytes());
        std::fs::write(of.join("data"), &data).unwrap();
        // an empty domain, a folder that is not a flow, and an alias
        std::fs::create_dir_all(base.join("domain-empty").join("not-a-flow")).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(base.join("domain-mxl"), base.join("mxl-alias")).unwrap();

        let mut s = Scanner::default();
        let ds = s.domains(&base);
        let ids: Vec<&str> = ds.iter().map(|d| d.id.as_str()).collect();
        assert_eq!(ids, ["domain-empty", "domain-mxl", "domain-wbs"]);
        assert_eq!(ds[0].format(), "empty");
        assert_eq!(ds[1].format(), "mxl");
        assert_eq!(ds[1].label, "Official");
        #[cfg(unix)]
        assert_eq!(ds[1].aliases, ["mxl-alias"]);
        assert_eq!(ds[2].format(), "wbs");
        let w = s.state(&ds[2].flows[0], tai + 5_000_000);
        assert_eq!(w["active"], true);
        assert_eq!(w["age_ms"], 5);
        assert_eq!(w["head"], 100);
        let m = s.state(&ds[1].flows[0], tai);
        assert_eq!(m["active"], false);
        assert_eq!(m["age_ms"], 10_000);
        assert_eq!(m["head"], 96000);
        let _ = std::fs::remove_dir_all(&base);
    }
}
