// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! MXL DOMAIN EXPLORER: each MXL domain on this machine, each flow in it, its state and its loudness.
//!
//! The user asked for it (user, 2026-12-12: "have a look at the MXL engine and be sure that there is a domain
//! explorer", "this requires the G-streamer input").
//!
//! * `GET /api/mxl/explorer`: the domains under the shared-memory base (`wbs_common::shm_base()`, Linux
//!   `/dev/shm/mxl`), each flow with its state (scan.rs), and GStreamer's state (gst.rs). The scan runs at most once
//!   a second, and only while GETs come.
//! * `GET /api/mxl/explorer/flow?domain=<id>&flow=<id>[&since=<n>]`: one flow, with its peaks, its momentary and
//!   short-term loudness and 5 minutes of history (meter.rs, loudness.rs). WBS flows are read from their ring,
//!   official MXL flows through GStreamer `mxlsrc`.
//!
//! The XTM shows it under MOIP → MXL EXPLORER (`web/index.ts`).

mod gst;
pub mod loudness;
mod meter;
mod plugin;
pub mod scan;
pub mod truepeak;
pub use plugin::plug;

use scan::{Domain, Scanner};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// The scan's state: the scanner, the domains of the last scan, its time, its JSON for each domain's flows.
///
/// Why: the GETs of several faces share one scan a second.
#[derive(Default)]
struct State {
    scanner: Scanner,
    domains: Vec<Domain>,
    flows: Vec<Vec<Value>>,
    at: Option<Instant>,
}

fn state() -> &'static Mutex<State> {
    static S: OnceLock<Mutex<State>> = OnceLock::new();
    S.get_or_init(Default::default)
}

/// The shared-memory base. Why: `WBS_SHM_BASE` moves it (the tests, other OSes); the scan reads all domains there.
pub fn base() -> PathBuf {
    PathBuf::from(wbs_common::shm_base())
}

/// Scans again when the last scan is older than 1 s.
///
/// Why: the face polls each second; 400 headers a second are cheap, but not more often ("lazy off screen").
fn fresh(s: &mut State) {
    if s.at.is_some_and(|t| t.elapsed() < Duration::from_secs(1)) {
        return;
    }
    let now_tai = wbs_common::current_tai_ns();
    let mut sc = std::mem::take(&mut s.scanner);
    s.domains = sc.domains(&base());
    s.flows = s.domains.iter().map(|d| d.flows.iter().map(|f| sc.state(f, now_tai)).collect()).collect();
    s.scanner = sc;
    s.at = Some(Instant::now());
}

/// GET /api/mxl/explorer: `{base, gst, domains: [{id, label, path, format, aliases, flow_count, active_count, flows}]}`.
///
/// Why: the DOMAINS and FLOWS modules list them. With `domain=<id>`, only that domain lists its flows (the others
/// give their counts), so the poll of a 400-flow machine stays small.
pub fn explorer(query: &str) -> Value {
    let only = wbs_plugin::reply::qs_first(query, "domain");
    let mut s = state().lock().unwrap_or_else(|e| e.into_inner());
    fresh(&mut s);
    let domains: Vec<Value> = s
        .domains
        .iter()
        .zip(&s.flows)
        .map(|(d, fl)| {
            let mut v = json!({
                "id": d.id,
                "label": d.label,
                "description": d.description,
                "path": d.path.display().to_string(),
                "format": d.format(),
                "aliases": d.aliases,
                "flow_count": fl.len(),
                "active_count": fl.iter().filter(|f| f["active"] == true).count(),
            });
            if only.as_deref().is_none_or(|o| o == d.id || d.aliases.iter().any(|a| a == o)) {
                v["flows"] = json!(fl);
            }
            v
        })
        .collect();
    json!({"base": base().display().to_string(), "gst": gst::describe(), "domains": domains})
}

/// Finds flow `id` of domain `dom` in the scan: its definition, the domain's folder, and its state.
///
/// Why: `flow` looks again when its want gave the flow a ring. Errors: no such domain or flow.
fn listed(dom: &str, id: &str) -> Result<(scan::FlowDef, PathBuf, Value), String> {
    let mut s = state().lock().unwrap_or_else(|e| e.into_inner());
    fresh(&mut s);
    let Some(di) = s.domains.iter().position(|d| d.id == dom || d.aliases.iter().any(|a| a == dom)) else {
        return Err(format!("no domain {dom}"));
    };
    let d = &s.domains[di];
    let Some(fi) = d.flows.iter().position(|f| f.id == id) else { return Err(format!("no flow {id} in {dom}")) };
    let mut v = s.flows[di][fi].clone();
    v["domain"] = json!(d.id);
    v["description"] = json!(d.flows[fi].description);
    Ok((d.flows[fi].clone(), d.path.clone(), v))
}

/// Wants the ring of flow `id`: a flow of this process gets it now (gives true), a flow of another process of the Tap
/// gets it soon (the finder asks its writer). Gives false also for a flow of another domain and for an unknown flow.
///
/// Why: a flow has no ring until something reads it, and the scan sees only the rings.
fn want(dom: &str, id: &str) -> bool {
    let own = wbs_mxl::registered_flows().into_iter().find(|f| f.flow_id == id).or_else(|| wbs_mxl::engine().flow(id));
    match own {
        Some(f) if f.domain_id == dom => {
            f.birth();
            // the next look scans again, not after a second
            state().lock().unwrap_or_else(|e| e.into_inner()).at = None;
            f.is_born()
        }
        Some(_) => false,
        None => {
            let _ = wbs_mxl::engine().external_flow(id);
            false
        }
    }
}

/// GET /api/mxl/explorer/flow?domain=&flow=[&since=]: the flow's state and its meter's readout.
///
/// Why: the FLOW module shows the picked flow. The GET starts the flow's meter, and the meter stops 5 s after the
/// last GET. Errors: no such domain or flow (the face shows them as a dot alarm).
///
/// A flow that the scan does not find can be one that has no ring yet (wbs_mxl birth.rs: nobody has read it). This GET
/// reads it, so it is the flow's first want (`want`): a module's output that nothing else takes has a meter too
/// (XTM.WBSps.ca#165: the OUT meter of a board stayed SILENT).
pub fn flow(query: &str) -> Result<Value, String> {
    let q = |k| wbs_plugin::reply::qs_first(query, k).unwrap_or_default();
    let (dom, id) = (q("domain"), q("flow"));
    if dom.is_empty() || id.is_empty() {
        return Err("domain and flow are needed".into());
    }
    let since = wbs_plugin::reply::qs_first(query, "since").and_then(|s| s.parse::<u64>().ok());
    let (def, dir, mut v) = match listed(&dom, &id) {
        Err(_) if want(&dom, &id) => listed(&dom, &id)?,
        found => found?,
    };
    let key = format!("{}/{}", dir.display(), def.id);
    match meter::ask(&key, &def, &dir) {
        Ok(m) => {
            if let (Some(o), Value::Object(r)) = (v.as_object_mut(), m.readout(since)) {
                o.extend(r);
            }
        }
        Err(e) => {
            v["metering"] = json!({"source": null, "error": e});
            v["peak_dbfs"] = json!([]);
            v["momentary_lufs"] = Value::Null;
            v["short_term_lufs"] = Value::Null;
            v["history"] = json!({"every_ms": meter::EVERY_MS, "max": meter::HISTORY, "next": 0, "from": 0, "points": []});
        }
    }
    Ok(v)
}

/// The flows that the meters read now. Why: the plugin's device lists them (`reads`).
pub fn metered() -> Vec<String> {
    meter::metered()
}

#[cfg(test)]
mod tests {
    use serde_json::{json, Value};
    use std::sync::Arc;
    use wbs_mxl::MxlFlow;

    /// Asks for the meter of `id` until it gives a peak or 3 s are over. Why: the meter thread needs its first pass.
    fn peaks(dom: &str, id: &str) -> Value {
        for _ in 0..30 {
            let p = super::flow(&format!("domain={dom}&flow={id}")).map(|v| v["peak_dbfs"].clone()).unwrap_or(Value::Null);
            if p.as_array().is_some_and(|a| a.iter().any(|x| !x.is_null())) {
                return p;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        Value::Null
    }

    /// A module's output that nobody has read yet has no ring: the meter's GET is its first want. And the same flow made
    /// again with more channels gets a new meter, not the old one's (XTM.WBSps.ca#165).
    #[test]
    fn a_meter_wakes_a_flow_that_nobody_reads() {
        let base = super::base().display().to_string();
        let play = |ch: usize| {
            let f = Arc::new(MxlFlow::new_unborn(&base, "dom-want", "wbs-want-out", "OUT", 48000, ch, 48000, 256, "rack"));
            f.set_clock_locked(false);
            wbs_mxl::register_flow(f.clone());
            let (f2, on) = (f.clone(), Arc::new(std::sync::atomic::AtomicBool::new(true)));
            let on2 = on.clone();
            let t = std::thread::spawn(move || {
                while on2.load(std::sync::atomic::Ordering::Relaxed) {
                    wbs_mxl::write_planar(&f2, &vec![vec![0.1; 480]; ch]);
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
            });
            (f, on, t)
        };
        let stop = |(f, on, t): (Arc<MxlFlow>, Arc<std::sync::atomic::AtomicBool>, std::thread::JoinHandle<()>)| {
            on.store(false, std::sync::atomic::Ordering::Relaxed);
            let _ = t.join();
            wbs_mxl::unregister_flow(&f.flow_id);
            f.close();
        };
        let one = play(1);
        assert!(!one.0.is_born(), "nobody reads it");
        // the domain is there as soon as one flow of it has a ring; a Tap always has its timecode
        let ltc = MxlFlow::new(&base, "dom-want", "wbs-ltc-test", "LTC", 48000, 1, 4800, 256, "ltc");
        ltc.birth();
        assert!(super::flow("domain=dom-want&flow=wbs-no-such-flow").is_err(), "an unknown flow stays unknown");
        assert_eq!(peaks("dom-want", "wbs-want-out"), json!([-20.0]));
        stop(one);
        let two = play(2);
        assert_eq!(peaks_of(2), json!([-20.0, -20.0]));
        stop(two);
    }

    /// The peaks once the meter has `n` channels. Why: the first answers can still be of the flow before.
    fn peaks_of(n: usize) -> Value {
        let mut p = Value::Null;
        for _ in 0..10 {
            p = peaks("dom-want", "wbs-want-out");
            if p.as_array().is_some_and(|a| a.len() == n && a.iter().all(|x| !x.is_null())) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        p
    }

    /// Prints GET /api/mxl/explorer of this machine (`WBS_SHM_BASE=/dev/shm/mxl cargo test -p
    /// wbs-mxl-explorer -- --ignored --nocapture`; a test has its own rings without it).
    ///
    /// Why: a check against the live /dev/shm/mxl without the Tap; it only reads.
    #[test]
    #[ignore]
    fn live_scan() {
        let v = super::explorer("");
        std::thread::sleep(std::time::Duration::from_millis(1100));
        let v2 = super::explorer("");
        for d in v2["domains"].as_array().unwrap() {
            println!("{} [{}] {} flows, {} active, aliases {:?}", d["id"], d["format"], d["flow_count"], d["active_count"], d["aliases"]);
            for f in d["flows"].as_array().unwrap().iter().take(3) {
                println!("   {}", f);
            }
        }
        println!("gst: {}", v2["gst"]);
        assert!(v["domains"].is_array());
        // meter one flow for 4 s: WBS_EXPLORER_FLOW=<domain>/<flow>, else the first active audio flow
        let pick = std::env::var("WBS_EXPLORER_FLOW").ok().and_then(|p| p.split_once('/').map(|(d, f)| (d.to_string(), f.to_string())));
        if let Some((d, f)) = pick.or_else(|| v2["domains"].as_array().unwrap().iter().find_map(|d| {
            d["flows"].as_array().unwrap().iter().find(|f| f["active"] == true && f["media_type"].as_str().unwrap_or("").starts_with("audio")).map(|f| (d["id"].as_str().unwrap().to_string(), f["id"].as_str().unwrap().to_string()))
        })) {
            let q = format!("domain={d}&flow={f}");
            for _ in 0..8 {
                let _ = super::flow(&q);
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
            let r = super::flow(&q).unwrap();
            // WBS_EXPLORER_DUMP=<dir>: the two replies as files (a scratch build of the face can show them)
            if let Ok(dir) = std::env::var("WBS_EXPLORER_DUMP") {
                let _ = std::fs::write(format!("{dir}/explorer.json"), super::explorer(&format!("domain={d}")).to_string());
                let _ = std::fs::write(format!("{dir}/flow.json"), r.to_string());
            }
            println!("meter {d}/{f}: peaks {} M {} S {} points {} {}", r["peak_dbfs"], r["momentary_lufs"], r["short_term_lufs"], r["history"]["points"].as_array().unwrap().len(), r["metering"]);
        }
    }
}
