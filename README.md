# X700 MXL DOMAIN EXPLORER: the MXL domains and flows on this machine

The X700 lists each MXL domain on the Tap's machine and each flow in it. It shows whether each flow
writes, the time since its last write, and the loudness of a picked flow.

- The XTM shows it under **MOIP → MXL EXPLORER**.
- The Ward-Beck Audio Tap runs it (`/api/mxl/explorer`, crate `wbs-mxl-explorer`).
- The user asked for it (user, 2026-12-12: "have a look at the MXL engine and be sure that there is a domain
  explorer", "this requires the G-streamer input").

The feature list follows a public domain explorer for MXL (github.com/jonasohland/mxl-domain-explorer). This repo
holds none of its code. This explorer reads audio only (no video pictures).

Each face carries the number X700, top right. The name at its foot tells them apart.

| Module | What it does |
|---|---|
| **X700 DOMAINS** | A row for each domain under the shared-memory base (Linux `/dev/shm/mxl`). |
| **X700 FLOWS** | A row for each flow of the open domain. |
| **X700 FLOW** | The picked flow: its fields, its peaks, its loudness and 5 minutes of history. |

## Controls

DOMAINS:

| Control | What it does |
|---|---|
| Row | Lamp: green while a flow of the domain writes. Screen: the domain's label (green = open). Then the format (`WBS`, `MXL`, `MIXED`, `EMPTY`) and the flows that write / all flows. Click a row to open the domain. |
| BACK, NEXT | Turn the pages. The screen between them shows the page. A page holds the rows that fit the module. |
| GSTREAMER | `MXLSRC READY`, `NO MXLSRC`, `NOT FOUND` or `LOOKING …`. The tooltip gives the paths and how to fix a fault. |

FLOWS:

| Control | What it does |
|---|---|
| Row | Lamp: green while the flow writes (its last write is less than 2 s old). Screen: the flow's label, or its id when more flows of the domain have the same label (green = picked). Then the rate and the channels (`48K 2CH`; video `VIDEO 30FPS`) and the time since the last write. Click a row to pick the flow. |
| BACK, NEXT | Turn the pages. |

FLOW:

| Control | What it does |
|---|---|
| FLOW | The flow's label, on two rows (green while it writes). |
| Fields | FORMAT (`WBS` or `MXL` and the media type), RATE, LAST WRITE, WRITES/S (WBS flows), SAMPLES/S, LAST READ (official flows), METER (`RING`, `GSTREAMER` or `NOT AUDIO`). |
| PEAK | One micro POD-22 bar for each channel (max. 8), in pairs: the highest sample of each 200 ms. |
| LOUDNESS LUFS | `M`: momentary loudness (400 ms). `S`: short-term loudness (3 s). `--` = silence or a window that is not full. |
| Graph | 5 minutes of M (green) and S (yellow), −60 … 0 LUFS. The dashed line is −23 LUFS (EBU R 128). |

Alarms (yellow dot matrix):

- **NO TAP**: the Tap does not answer.
- **NO EXPLORER**: the Tap answers, but has no `/api/mxl/explorer` (a build without this plugin).
- **NO GSTREAMER** or **NO MXLSRC**: an official MXL domain exists, and GStreamer or its `mxlsrc` element is
  missing. The WBS flows still meter.
- On FLOW: the meter's fault (for example `GStreamer stopped: …`, or `16 flows are metered already`).

## The two flow formats

| Format | Folder | How the Tap reads it |
|---|---|---|
| **WBS** | `<domain>/<flow>/`: `flow_def.json`, `ring.header` (64 bytes, "MXL1"), `ring.data` (planar Float32) | Directly from the ring, each 50 ms |
| **MXL** (the official SDK) | `<domain>/<uuid>.mxl-flow/`: `flow_def.json` (NMOS), `data`, `channels` | Through GStreamer: a `gst-launch-1.0` child process |

The GStreamer reader for an official flow:

```
gst-launch-1.0 -q mxlsrc domain=<domain dir> audio-flow-id=<uuid> ! audioconvert
  ! audio/x-raw,format=F32LE,layout=interleaved ! fdsink fd=1
```

The Tap reads the samples from the child's stdout. Nothing links to GStreamer, so the Tap builds without it.

- `mxlsrc` is in libgstmxl, from the MXL SDK's `rust/gst-mxl-rs` (Apache 2.0). Put it in
  `~/.local/share/gstreamer-1.0/plugins` or on `GST_PLUGIN_PATH`.
- `mxlsrc` loads libmxl. The Tap puts the libmxl folder first on the child's library path.

The Tap looks for these in this order:

| What | Where |
|---|---|
| gst-launch-1.0 | `WBS_GST_LAUNCH` (a full path), then `PATH`, then the official installers' folders (Windows, macOS) |
| libmxl | `WBS_MXL_LIB_DIR` (a folder; it replaces the list), then `<Tap>/lib`, the Tap's folder, the Tap tree's `MXL-SDK/build/<preset>/lib`, `/opt/mxl/lib`, `/usr/local/lib` |

## State of a flow

| Field | WBS flow | Official flow |
|---|---|---|
| `active` | `age_ms` < 2000 | `age_ms` < 2000 |
| `age_ms` | now (TAI) − the header's TAI time of the last write | now (TAI) − the later of `lastWriteTime` and the head index's own time |
| `write_rate_hz` | change of the write sequence ÷ time between two scans | `null` |
| `samples_per_s` | change of the write head ÷ time between two scans | change of `headIndex` ÷ time between two scans |
| `head` | the ring position of the write head | `headIndex` |
| `read_age_ms` | — | now (TAI) − `lastReadTime` |

libmxl does not write `lastWriteTime` at each commit of an audio flow. The head index counts samples (video: grains)
since the TAI epoch, so `headIndex ÷ rate` is the time of the last write.

## Loudness

ITU-R BS.1770 (`rust/src/loudness.rs`):

- K-weighting: a high shelf and a high pass, with coefficients made for each sample rate (not only 48 kHz).
- Momentary = the mean of the last four 100 ms blocks; short-term = the last thirty. No gate.
- Channel weights: 1.0 for each channel. A 6-channel flow is taken as 5.1 (L R C LFE Ls Rs): LFE 0, Ls and Rs 1.41.
- Check values: a 997 Hz sine at 0 dBFS on one channel reads −3.01 LUFS. A 1 kHz sine at −20 dBFS on one channel
  reads −23.0 LUFS; on two channels, −20.0 LUFS.

## Lazy

- The scan runs at most once a second, and only while a `GET /api/mxl/explorer` comes.
- A meter starts on the first `GET /api/mxl/explorer/flow` of its flow and stops 5 s after the last one.
- Max. 16 flows are metered at the same time, 4 of them official ones.
- The history holds 5 minutes (1500 points, one each 200 ms).
- The face polls the list each 1 s and the picked flow each 250 ms, only while the rack shows.

## API

```
GET /api/mxl/explorer[?domain=<id>]
  {base, gst: {launch, mxlsrc, path, lib_dir, checking, hint},
   domains: [{id, label, description, path, format, aliases, flow_count, active_count,
              flows: [{id, label, media_type, rate, channels, format, active, age_ms, write_rate_hz,
                       samples_per_s, head, read_age_ms}]}]}

GET /api/mxl/explorer/flow?domain=<id>&flow=<id>[&since=<n>]
  {…the flow's fields, domain, description,
   metering: {source: "ring" | "gstreamer" | null, running_s, frames, error},
   peak_dbfs: [dBFS | null, …], momentary_lufs, short_term_lufs,
   history: {every_ms: 200, max: 1500, next, from, points: [[M, S], …]}}
```

- With `domain=`, only that domain lists its `flows`; the others give their counts. A symbolic link to a domain is in
  its `aliases`, and `domain=` takes it too.
- `format` of a domain is `wbs`, `mxl`, `mixed` or `empty`.
- `since=<n>` gives only the history points after point `n` (`next` of the last reply). `from` is the number of the
  first point sent.
- A flow that is not audio is listed but not metered (`metering.error`).
- The second GET is a read of the flow. A flow of the Tap that nothing has read has no ring yet. The GET gives it
  one.
- Both are `GET` only. An unknown domain or flow gives 404 `{error}`.

## Reuse it

- `rust/src/loudness.rs` and `rust/src/truepeak.rs` need only the standard library. Give them planar samples from any
  source; `rust/examples/use_it.rs` shows how.
- `rust/src/scan.rs` (`Scanner`) lists the domains and flows below any folder. It reads only; it changes no flow.
- `web/graph.ts` (`drawGraph`) draws the 5-minute graph on any canvas.

`module.json` also holds the card of the **X67** transmitters (OUTPUTS → TRANSMITTERS). Their face is in the XTM
(`src/views/data-stream-view.ts`), which has no module repo of its own for them.

## Files

| File | Job |
|---|---|
| `rust/src/lib.rs` | The two GETs, the scan once a second |
| `rust/src/scan.rs` | The domain scan: the flow definitions, the headers, the state of each flow |
| `rust/src/meter.rs` | The meters: the ring reader, the GStreamer reader, the history, start and stop |
| `rust/src/loudness.rs` | BS.1770 K-weighting, momentary and short-term loudness, the peaks |
| `rust/src/gst.rs` | Finds gst-launch-1.0, libmxl and mxlsrc; starts the reader child |
| `rust/src/plugin.rs` | The plugin for the Tap host: the routes and the device |
| `rust/examples/use_it.rs` | The loudness meter on its own, in some ten lines |
| `rust/build.rs` | Writes the plugin's endpoint catalogue |
| `web/index.ts` | The face: DOMAINS, FLOWS and FLOW, their clicks and their API hover |
| `web/explorer.ts` | The face's state: the polls of the two GETs, the history |
| `web/graph.ts` | The 5-minute graph of M and S |
| `web/mxl-explorer.css` | The face's styles |
| `module.json` | The cards: the number, the guide and the core code of each face |
| `test/module-test.json` | The checks for `tools/module-test.mjs` (see [TEST.md](TEST.md)) |

## Licence

Licensed under the Apache License 2.0 (see LICENSE and NOTICE). © 2016 Tony Kuzub, contributor and maintainer.
