// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! GStreamer for the official MXL flows: where `gst-launch-1.0` and libmxl are, whether the `mxlsrc` element is
//! installed, and the reader child process.
//!
//! The reader is one `gst-launch-1.0` child for each metered flow:
//!
//! ```text
//! mxlsrc domain=<domain dir> audio-flow-id=<uuid> ! audioconvert
//!   ! audio/x-raw,format=F32LE,layout=interleaved ! fdsink fd=1
//! ```
//!
//! The Tap reads the raw samples from the child's stdout. Nothing links to GStreamer, so the Tap builds without it.
//! `mxlsrc` comes from the MXL SDK's `rust/gst-mxl-rs` (libgstmxl). It loads libmxl, so the child gets the libmxl
//! folder on `LD_LIBRARY_PATH`.
//!
//! Why a separate file: the official flows need GStreamer and the WBS flows do not. meter.rs calls `spawn`, lib.rs
//! shows `describe`.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const LAUNCH: &str = if cfg!(windows) { "gst-launch-1.0.exe" } else { "gst-launch-1.0" };
const INSPECT: &str = if cfg!(windows) { "gst-inspect-1.0.exe" } else { "gst-inspect-1.0" };
const LIBMXL: &str = if cfg!(windows) {
    "mxl.dll"
} else if cfg!(target_os = "macos") {
    "libmxl.dylib"
} else {
    "libmxl.so"
};
/// The variable that the loader reads for the libmxl folder. Why: mxlsrc opens libmxl by name.
const LIB_PATH_VAR: &str = if cfg!(windows) {
    "PATH"
} else if cfg!(target_os = "macos") {
    "DYLD_LIBRARY_PATH"
} else {
    "LD_LIBRARY_PATH"
};

/// Folders that the official GStreamer installers use.
///
/// Why: on Windows and macOS, gst-launch-1.0 is often not on PATH.
fn known_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if cfg!(windows) {
        for k in ["GSTREAMER_1_0_ROOT_MSVC_X86_64", "GSTREAMER_1_0_ROOT_X86_64"] {
            if let Ok(r) = std::env::var(k) {
                v.push(Path::new(&r).join("bin"));
            }
        }
        v.push(PathBuf::from(r"C:\gstreamer\1.0\msvc_x86_64\bin"));
    } else if cfg!(target_os = "macos") {
        v.push(PathBuf::from("/Library/Frameworks/GStreamer.framework/Versions/1.0/bin"));
        v.push(PathBuf::from("/opt/homebrew/bin"));
        v.push(PathBuf::from("/usr/local/bin"));
    }
    v
}

/// Finds gst-launch-1.0: `WBS_GST_LAUNCH`, then PATH, then the installers' folders.
///
/// Why: the official flows are read only through GStreamer (user, 2026-12-12: "this requires the G-streamer input").
pub fn find_launch() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("WBS_GST_LAUNCH") {
        let p = PathBuf::from(p.trim());
        return p.is_file().then_some(p);
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path).chain(known_dirs()).map(|d| d.join(LAUNCH)).find(|p| p.is_file())
}

/// The folders where libmxl can be, in the order of the search.
///
/// Why: mxlsrc loads libmxl, which is seldom on the loader's path. `WBS_MXL_LIB_DIR` overrides the list.
pub fn lib_dirs() -> Vec<PathBuf> {
    if let Ok(p) = std::env::var("WBS_MXL_LIB_DIR") {
        if !p.trim().is_empty() {
            return vec![PathBuf::from(p.trim())];
        }
    }
    let mut v = Vec::new();
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        v.push(dir.join("lib"));
        v.push(dir.clone());
    }
    // the MXL SDK's own build in the Tap's tree (modules/<repo>/rust → the Tap's root)
    let sdk = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../MXL-SDK/build");
    for preset in ["Linux-Clang-Release", "Linux-GCC-Release", "Linux-Clang-Debug", "Linux-GCC-Debug", "Darwin-Clang-Release"] {
        v.push(sdk.join(preset).join("lib"));
    }
    v.push(PathBuf::from("/opt/mxl/lib"));
    v.push(PathBuf::from("/usr/local/lib"));
    v
}

/// The first folder of `lib_dirs` that holds libmxl. Why: it goes on the child's library path.
pub fn lib_dir() -> Option<PathBuf> {
    lib_dirs().into_iter().find(|d| d.join(LIBMXL).is_file()).and_then(|d| d.canonicalize().ok().or(Some(d)))
}

/// Puts `dir` first on the child's library path. Why: mxlsrc in the child must find libmxl.
fn with_lib(cmd: &mut Command, dir: Option<&Path>) {
    let Some(dir) = dir else { return };
    let old = std::env::var_os(LIB_PATH_VAR).unwrap_or_default();
    let mut parts = vec![dir.to_path_buf()];
    parts.extend(std::env::split_paths(&old));
    if let Ok(j) = std::env::join_paths(parts) {
        cmd.env(LIB_PATH_VAR, j);
    }
}

/// What the probe found.
///
/// Why: the face shows a GStreamer alarm when an official domain exists and mxlsrc is missing.
#[derive(Clone, Debug, Default)]
pub struct Probe {
    pub launch: Option<PathBuf>,
    pub mxlsrc: bool,
    pub lib_dir: Option<PathBuf>,
    pub checking: bool,
    at: Option<Instant>,
}

/// Runs `gst-inspect-1.0 mxlsrc` with the libmxl folder; true when it exits 0 within 20 s.
///
/// Why: the element can be missing although GStreamer is installed. The first run can rebuild GStreamer's registry,
/// which takes some seconds.
fn has_mxlsrc(launch: &Path, lib: Option<&Path>) -> bool {
    let mut cmd = Command::new(launch.with_file_name(INSPECT));
    cmd.arg("mxlsrc").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    with_lib(&mut cmd, lib);
    let Ok(mut child) = cmd.spawn() else { return false };
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        match child.try_wait() {
            Ok(Some(s)) => return s.success(),
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

fn probe_cell() -> &'static Mutex<Probe> {
    static P: OnceLock<Mutex<Probe>> = OnceLock::new();
    P.get_or_init(Default::default)
}

/// Gives the last probe, and starts a new probe in the background when it is due (the first call, then once a
/// minute while mxlsrc is missing).
///
/// Why: a GET must not wait for gst-inspect. GStreamer or the element can be installed while the Tap runs.
pub fn probe() -> Probe {
    let mut p = probe_cell().lock().unwrap_or_else(|e| e.into_inner());
    let due = match p.at {
        None => true,
        Some(at) => !p.mxlsrc && at.elapsed() > Duration::from_secs(60),
    };
    if due && !p.checking {
        p.checking = true;
        p.at = Some(Instant::now());
        let _ = std::thread::Builder::new().name("mxl-explorer-gst".into()).spawn(|| {
            let launch = find_launch();
            let lib = lib_dir();
            let mxlsrc = launch.as_deref().map(|l| has_mxlsrc(l, lib.as_deref())).unwrap_or(false);
            if !mxlsrc {
                wbs_log::log_limited(wbs_log::Level::Info, "MXL EXPLORER", "no-mxlsrc", Duration::from_secs(3600), &hint_for(launch.is_some(), false, lib.is_some()));
            }
            let mut p = probe_cell().lock().unwrap_or_else(|e| e.into_inner());
            *p = Probe { launch, mxlsrc, lib_dir: lib, checking: false, at: Some(Instant::now()) };
        });
    }
    p.clone()
}

/// What to do to read official flows. Why: the API and the face's alarm say how to fix it.
fn hint_for(launch: bool, mxlsrc: bool, lib: bool) -> String {
    if !launch {
        "GStreamer not found: install gst-launch-1.0 (Debian/Ubuntu: gstreamer1.0-tools gstreamer1.0-plugins-base), or set WBS_GST_LAUNCH".into()
    } else if !mxlsrc && !lib {
        "mxlsrc needs libmxl: build the MXL SDK (MXL-SDK/build/<preset>/lib) or set WBS_MXL_LIB_DIR".into()
    } else if !mxlsrc {
        "GStreamer has no mxlsrc: build MXL-SDK rust/gst-mxl-rs and copy libgstmxl to ~/.local/share/gstreamer-1.0/plugins (or GST_PLUGIN_PATH)".into()
    } else {
        String::new()
    }
}

/// GStreamer as GET /api/mxl/explorer shows it: `{launch, mxlsrc, lib_dir, checking, hint}`.
///
/// Why: without GStreamer, the WBS flows still meter, and the face tells why the official flows do not.
pub fn describe() -> Value {
    let p = probe();
    json!({
        "launch": p.launch.is_some(),
        "mxlsrc": p.mxlsrc,
        "path": p.launch.as_ref().map(|l| l.display().to_string()),
        "lib_dir": p.lib_dir.as_ref().map(|l| l.display().to_string()),
        "checking": p.checking,
        "hint": if p.checking { String::new() } else { hint_for(p.launch.is_some(), p.mxlsrc, p.lib_dir.is_some()) },
    })
}

/// The gst-launch-1.0 arguments that read one official audio flow as F32LE interleaved on stdout.
///
/// Why: one place for the pipeline, so the test checks it.
pub fn reader_args(domain_dir: &Path, flow_id: &str) -> Vec<String> {
    vec![
        "-q".into(),
        "mxlsrc".into(),
        format!("domain={}", domain_dir.display()),
        format!("audio-flow-id={flow_id}"),
        "!".into(),
        "audioconvert".into(),
        "!".into(),
        "audio/x-raw,format=F32LE,layout=interleaved".into(),
        "!".into(),
        "fdsink".into(),
        "fd=1".into(),
    ]
}

/// Starts the reader child for one official audio flow; its stdout gives the samples, its stderr the faults.
///
/// Why: the meter of an official flow reads through GStreamer. On Linux the child dies with the Tap.
pub fn spawn(domain_dir: &Path, flow_id: &str) -> Result<Child, String> {
    let p = probe();
    let Some(launch) = p.launch else { return Err(hint_for(false, false, false)) };
    if !p.mxlsrc {
        return Err(if p.checking { "GStreamer: looking for mxlsrc".into() } else { hint_for(true, false, p.lib_dir.is_some()) });
    }
    let mut cmd = Command::new(launch);
    cmd.args(reader_args(domain_dir, flow_id)).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    with_lib(&mut cmd, p.lib_dir.as_deref());
    #[cfg(target_os = "linux")]
    unsafe {
        use std::os::unix::process::CommandExt;
        cmd.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
            Ok(())
        });
    }
    cmd.spawn().map_err(|e| format!("gst-launch-1.0: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reader_pipeline() {
        let a = reader_args(Path::new("/dev/shm/mxl/d"), "abc").join(" ");
        assert_eq!(a, "-q mxlsrc domain=/dev/shm/mxl/d audio-flow-id=abc ! audioconvert ! audio/x-raw,format=F32LE,layout=interleaved ! fdsink fd=1");
    }

    #[test]
    fn hints_name_the_missing_part() {
        assert!(hint_for(false, false, false).contains("GStreamer not found"));
        assert!(hint_for(true, false, false).contains("libmxl"));
        assert!(hint_for(true, false, true).contains("gst-mxl-rs"));
        assert!(hint_for(true, true, true).is_empty());
    }
}
