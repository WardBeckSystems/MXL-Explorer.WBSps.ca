# X700 MXL DOMAIN EXPLORER: the MXL domains and flows on this machine

<!-- made:top -->
| Module | What it does | Live module | Archive document | Core code |
|---|---|---|---|---|
| **X700 MXL Domains** | EACH MXL DOMAIN ON THIS MACHINE | [#mxlexplorer](https://xtm.wbsps.ca/#mxlexplorer) | new module | [wbs-mxl-explorer](https://github.com/WardBeckSystems/X700-MXL-Explorer.WBSps.ca/tree/main/rust/src) |
| **X700 MXL Flows** | EACH FLOW OF THE OPEN DOMAIN | [#mxlexplorer](https://xtm.wbsps.ca/#mxlexplorer) | new module | [wbs-mxl-explorer](https://github.com/WardBeckSystems/X700-MXL-Explorer.WBSps.ca/tree/main/rust/src) |
| **X700 MXL Flow** | STATE, PEAKS AND LOUDNESS OF ONE FLOW | [#mxlexplorer](https://xtm.wbsps.ca/#mxlexplorer) | new module | [wbs-mxl-explorer](https://github.com/WardBeckSystems/X700-MXL-Explorer.WBSps.ca/tree/main/rust/src) |
| **X67 MXL Transmitter** | FOUR MXL FLOWS, EACH OUT AS AES67 | [#mxl](https://xtm.wbsps.ca/#mxl) | new module | [wbs-aes67](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap/tree/main/apps/aes67/src) |
<!-- /made:top -->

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

## Front

<!-- made:front -->
<img src="docs/front.png" alt="The front of the X700 MXL Domains" height="420">
<img src="docs/front-x700-flows.png" alt="The front of the X700 MXL Flows" height="420">
<img src="docs/front-x700-flow.png" alt="The front of the X700 MXL Flow" height="420">
<!-- /made:front -->

## In its bucket

<!-- made:bucket -->
<img src="docs/bucket.png" alt="The whole bucket: MXLEXPLORER in the XTM" width="100%">
<!-- /made:bucket -->

## Its board

<!-- made:board -->
Hold the model number X700 for 0.6 s: the board opens.

<img src="docs/pcb.png" alt="The board: IN, GUIDE, CIRCUIT, SETTINGS, OUT" width="100%">
<!-- /made:board -->

## How to use

<!-- made:use -->
Open the XTM at [#mxlexplorer](https://xtm.wbsps.ca/#mxlexplorer) and [#mxl](https://xtm.wbsps.ca/#mxl). The [Ward-Beck Audio Tap](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap) must run on the same computer.

**X700 MXL Domains**

1. PUSH NEXT to see more domains.
2. PICK a domain. Its name turns green.
3. WATCH its flows in the list beside it.

**X700 MXL Flows**

1. PICK a domain in the list before it.
2. PUSH NEXT to see more flows.
3. PICK a flow. Its name turns green.
4. WATCH its lamp. Green means the flow writes.

**X700 MXL Flow**

1. PICK a flow in the list before it.
2. WATCH LAST WRITE. It stays small while live.
3. WATCH PEAK. Each channel has a bar.
4. WATCH M and S, the loudness in LUFS.

**X67 MXL Transmitter**

1. WATCH the bars move with the sound.
2. PUSH the yellow screen to type a name.
3. PUSH the meter to open its keys.
4. PUSH TX to send the flow as AES67.
5. WATCH TX light. The flow is on air.
<!-- /made:use -->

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

## Ins and outs

<!-- made:io -->
| Module |  | Flow | Channels | Rate |
|---|---|---|---|---|
| X67 | in | the MXL flow that you pick, `wbs-flow-master-stereo`, `wbs-flow-ref-tone-low`, `wbs-flow-bit-spitter`, `wbs-network-ams81`, `wbs-moip-ams81`, `wbs-flow-bit-spitter-<n>`, `wbs-flow-bit-spitter-<n>-44k1`, `wbs-flow-bit-spitter-<n>-88k2`, … 57 more | 1, 2, 3, 4, 5, 6, 8, 13, 16 | – |
<!-- /made:io -->

## API

<!-- made:api -->
The Tap answers on `http://localhost:8467`. The answers below are from a Tap with no settings, cut where "…" stands. Send a body with `curl -s localhost:8467/<route> -d '<body>'`.

**`GET /api/mxl/explorer`**: the domains under the shared-memory base (`wbs_common::shm_base()`, Linux

```json
{
  "base": "/dev/shm/mxl",
  "gst": { "launch": false, "mxlsrc": false, "path": null, "lib_dir": null, "checking": true, "hint": "" },
  "domains": [
    {
      "id": "domain-wbs-dmf-01",
      "label": "domain-wbs-dmf-01",
      "description": "",
      "path": "/dev/shm/mxl/domain-wbs-dmf-01",
      "format": "wbs",
      "…": "4 more keys"
    },
    "… 1 more"
  ]
}
```

**`GET /api/mxl/explorer/flow?domain=domain-wbs-dmf-01&flow=wbs-flow-ref-tone`**

```json
{
  "id": "wbs-flow-ref-tone",
  "label": "Ward-Beck POD-33 Precision Tone Flow (Float32 5.1)",
  "media_type": "audio/float32",
  "rate": 48000,
  "channels": 6,
  "format": "wbs",
  "active": true,
  "age_ms": 0,
  "write_rate_hz": null,
  "samples_per_s": null,
  "head": 12054,
  "domain": "domain-wbs-dmf-01",
  "description": "",
  "metering": { "source": "ring", "running_s": 0, "frames": 0, "error": "" },
  "…": "5 more keys"
}
```

The plugin `aes67` of the Tap answers here; its code is not in this repo.

**`GET /api/aes67`**

```json
{
  "ptp_leader": null,
  "sap_group": "239.255.255.255:9875",
  "dry_run": false,
  "refused": null,
  "announce": false,
  "sap": true,
  "rtsp_port": null,
  "ipmxl": {
    "engine": "ipMXL-67-30-gst",
    "available": true,
    "gstreamer": { "launch": "/usr/bin/gst-launch-1.0", "version": "1.24.2", "missing": [] },
    "install": null
  },
  "transmitters": [
    {
      "flow_id": "wbs-flow-master-stereo",
      "label": "Master Bus",
      "loop_out": false,
      "bit_spitter_set": false,
      "batch": false,
      "…": "30 more keys"
    },
    "… 167 more"
  ]
}
```

**`POST /api/aes67`**. The answer is the new state, as `GET` gives it.

```jsonc
{"flow_id":"wbs-flow-ref-tone","enabled":true}
{"flow_id":"wbs-flow-ref-tone","enabled":false}
```

**`GET /api/batch`**

```json
{
  "active": false,
  "running": false,
  "dry_run": false,
  "refused": null,
  "flows": [
    {
      "flow_id": "wbs-flow-batch-239-255",
      "name": "Batch 239.255 local",
      "multicast_ip": "239.255.20.1",
      "channels": 2,
      "sample_rate": 48000,
      "…": "5 more keys"
    },
    "… 13 more"
  ]
}
```

**`POST /api/batch`**. The answer is the new state, as `GET` gives it.

```jsonc
{"active":false}
```
<!-- /made:api -->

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

## Hooks and handles

<!-- made:hooks -->
### DSP and engine

Crate [`wbs-mxl-explorer`](https://github.com/WardBeckSystems/X700-MXL-Explorer.WBSps.ca/tree/main/rust/src)

<details>
<summary>39 public items</summary>

| Public item | What it does |
|---|---|
| `const SHORT_BLOCKS: usize = 30` (`loudness`) | Short-term window in 100 ms blocks. |
| `const MOMENTARY_BLOCKS: usize = 4` (`loudness`) | Momentary window in 100 ms blocks. |
| `struct Biquad` (`loudness`) | One biquad, direct form II transposed, in f64. |
| `fn run(&mut self, x: f64) -> f64` (`loudness`, `Biquad`) | Filters one sample. |
| `fn k_weighting(fs: f64) -> [Biquad; 2]` (`loudness`) | The two K-weighting stages for sample rate `fs` (Hz). |
| `fn weights(channels: usize) -> Vec<f64>` (`loudness`) | The weight of each channel of a flow `channels` wide. |
| `fn lufs(ms: f64) -> f64` (`loudness`) | Loudness in LUFS of a weighted mean square. |
| `struct Loudness` (`loudness`) | A BS.1770 loudness meter for one flow. |
| `fn new(rate: f64, channels: usize) -> Loudness` (`loudness`, `Loudness`) | Makes a meter for `channels` channels at `rate` Hz. |
| `fn feed(&mut self, planar: &[Vec<f32>])` (`loudness`, `Loudness`) | Feeds planar samples (one slice for each channel, all the same length). |
| `fn momentary(&self) -> Option<f64>` (`loudness`, `Loudness`) | Momentary loudness (400 ms) in LUFS. |
| `fn short_term(&self) -> Option<f64>` (`loudness`, `Loudness`) | Short-term loudness (3 s) in LUFS. |
| `fn take_peaks(&mut self) -> Vec<f32>` (`loudness`, `Loudness`) | The sample peak of each channel since the last call, and a new start. |
| `fn take_true_peaks(&mut self) -> Vec<f32>` (`loudness`, `Loudness`) | The true peak (BS.1770-4 Annex 2, 4× oversampled) of each channel since the last call, and a new start. |
| `fn plug()` | Plugs MXL DOMAIN EXPLORER into the host. |
| `const ACTIVE_MS: u64 = 2000` (`scan`) | A flow is active while its last write is younger than this, in ms. |
| `const WBS_MAGIC: u32 = 0x4D58_4C31` (`scan`) | "MXL1", the first 4 bytes of a WBS `ring.header`. |
| `enum Format` (`scan`) | The format of a flow or a domain. |
| `fn name(self) -> &'static str` (`scan`, `Format`) | Gives the name the API uses. |
| `struct FlowDef` (`scan`) | What `flow_def.json` says about a flow. |
| `fn is_audio(&self) -> bool` (`scan`, `FlowDef`) | True for an audio flow. |
| `fn parse_def(text: &str, format: Format, dir: &Path) -> Option<FlowDef>` (`scan`) | Reads a flow's `flow_def.json` in the given format. |
| `struct Runtime` (`scan`) | What the flow's header says now. |
| `fn runtime(def: &FlowDef) -> Option<Runtime>` (`scan`) | Reads the runtime counters of a flow. |
| `struct Domain` (`scan`) | One domain as found. |
| `fn format(&self) -> &'static str` (`scan`, `Domain`) | Gives the domain's format: "wbs", "mxl", "mixed" or "empty". |
| `struct Scanner` (`scan`) | The scanner: the definitions read so far (by file time) and the counters of the last scan. |
| `fn domains(&mut self, base: &Path) -> Vec<Domain>` (`scan`, `Scanner`) | Lists each domain under `base` and each flow in it. |
| `fn state(&mut self, def: &FlowDef, now_tai: u64) -> Value` (`scan`, `Scanner`) | Gives the state of one flow now: active, age, write rate, head, and the rates measured since the last scan. |
| `const COEF: [[f64; 12]; 4]` (`truepeak`) | The 48 coefficients of BS.1770-4 Annex 2: `COEF[p][k]` = phase p, tap k (tap k multiplies the sample k back). |
| `struct TruePeak` (`truepeak`) | The interpolator of one channel: the last 12 samples, written twice so a window is always contiguous. |
| `fn new() -> TruePeak` (`truepeak`, `TruePeak`) | A cleared interpolator. |
| `fn step(&mut self, x: f32) -> f32` (`truepeak`, `TruePeak`) | Pushes one sample and gives its true peak magnitude (linear). |
| `fn block(&mut self, x: &[f32]) -> f32` (`truepeak`, `TruePeak`) | The largest true peak of `x` (linear). |
| `fn dbtp(p: f32) -> Option<f64>` (`truepeak`) | dBTP of a linear true peak; None at silence. |
| `fn base() -> PathBuf` | The shared-memory base. |
| `fn explorer(query: &str) -> Value` | GET /api/mxl/explorer: `{base, gst, domains: [{id, label, path, format, aliases, flow_count, active_count, flows}]}`. |
| `fn flow(query: &str) -> Result<Value, String>` | GET /api/mxl/explorer/flow?domain=&flow=[&since=]: the flow's state and its meter's readout. |
| `fn metered() -> Vec<String>` | The flows that the meters read now. |

</details>

Crate [`wbs-aes67`](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap/tree/main/apps/aes67/src)

<details>
<summary>84 public items</summary>

| Public item | What it does |
|---|---|
| `fn devices() -> Vec<wbs_plugin::Device>` | Gives each transmitter as a device of the plugin: the MXL flow it sends, its group:port and SAP name. |
| `struct Pick` | What a reader asks of the status: only these transmitter keys, only these transmitters. |
| `fn from_query(query: &str) -> Pick` (`Pick`) | Reads `fields` and `flow` from a query. |
| `fn from_body(body: &serde_json::Map<String, Value>) -> Pick` (`Pick`) | Reads `fields` and `flow` from a POST body: a comma list or a list of strings. |
| `fn status() -> Value` | Gives the status of all transmitters, the PTP leader, the announce state and GStreamer. |
| `fn status_pick(pick: &Pick) -> Value` | Gives the status with only the transmitters and keys of `pick`. |
| `fn holds_awake() -> Option<bool>` | Gives true when a running transmitter keeps the Tap awake (wbs_common::demand). |
| `fn any_running() -> bool` | Gives true when a transmitter runs. |
| `fn would_start(body: &serde_json::Map<String, Value>) -> bool` | Gives true when this POST /api/aes67 body starts a transmitter (`all: true`, or a flow switched or toggled on). |
| `fn refuse_start(body: &serde_json::Map<String, Value>) -> Option<String>` | Gives the reason why this POST /api/aes67 body cannot start what it asks for, or None: the transmit gate, and TEST MODE when it starts one test transmitter. |
| `fn batch_would_start(body: &serde_json::Map<String, Value>) -> bool` | Gives true when this POST /api/batch body switches the batch on. |
| `fn control(body: &serde_json::Map<String, Value>) -> Result<Value, String>` | Serves POST /api/aes67: {"flow_id": "...", "enabled": true\|false, "name": "...", "quality": "good\|bad\|ugly"}, or {"all": true\|false}, or {"routed_from": {flow … |
| `fn control_pick(body: &serde_json::Map<String, Value>, pick: &Pick) -> Result<Value, String>` | Does `control` and gives the status with only what `pick` asks for. |
| `fn batch_status() -> Value` | Gives the state of the batch: its synths (mxl) and its transmitters, in table order. |
| `fn batch_control(body: &serde_json::Map<String, Value>) -> Result<Value, String>` | Serves POST /api/batch: {"active": true\|false, "quality": "good\|bad\|ugly"?}. |
| `fn profile_changed(old: &wbs_common::profile::Gates, new: &wbs_common::profile::Gates)` | Applies a live change of the install profile. |
| `fn stop_all() -> Vec<String>` | Stops each transmitter, sends the SAP deletions and withdraws the Bonjour records. |
| `fn flow_path(flow: &str) -> Vec<String>` | Gives the signal path of the flow that a transmitter sends, source first (wbs_plugin::path). |
| `fn current_song() -> String` | Gives the song now: the song of the watcher, asked again when it is more than 3 s old. |
| `fn plug()` (`plugin`) | Registers the plugin and the aes67 service with the host. |
| `enum Quality` | How clean the packets of a transmitter are. |
| `const ALL: [Quality; 3] = [Quality::Good, Quality::Bad, Quality::Ugly]` (`Quality`) | Each quality, in the order of its u8 value. |
| `fn name(self) -> &'static str` (`Quality`) | Gives "good", "bad" or "ugly". |
| `fn parse(s: &str) -> Option<Quality>` (`Quality`) | Reads "good", "bad" or "ugly" (any case). |
| `struct ImpairStats` | The counts of what the impairments did, packet by packet. |
| `struct Impairment` | The network between a transmitter and its receivers. |
| `fn new(seed: u64) -> Self` (`Impairment`) | Makes the network with a random seed, at 48 frames a packet. |
| `fn with_frames(mut self, frames: usize) -> Self` (`Impairment`) | Sets the frames in each packet. |
| `fn step(&mut self, q: Quality, mut pkt: Vec<u8>, stats: &ImpairStats) -> Vec<Vec<u8>>` (`Impairment`) | Takes one packet and gives what to send now. |
| `enum RtspTarget` | What an RTSP URL asks for. |
| `struct RtspRequest` | One RTSP request: its method, URL and CSeq. |
| `fn parse_rtsp_request(text: &str) -> Option<RtspRequest>` | Reads the request line and the CSeq of one RTSP request (the headers up to the blank line). |
| `fn rtsp_target(url: &str) -> Option<RtspTarget>` | Reads the target of rtsp://host:port/by-name/&lt;url-encoded name> or /by-id/&lt;n> (a path alone works too). |
| `fn rtsp_response(code: u16, reason: &str, cseq: Option<&str>, extra: &str, sdp: Option<&str>) -> String` | Makes an RTSP/1.0 response. |
| `fn rtsp_reply(text: &str, lookup: impl Fn(&RtspTarget) -> Option<String>) -> String` | Answers one request: OPTIONS, or DESCRIBE of a transmitter. |
| `fn sdp(tx_id: &str, flow: &str, engine: Engine, name: &str, version: u32, group: Ipv4Addr, channels: usize, sample_rate: u32, frames: usize, refclk: &str, info: &SdpInfo,` | Gives the SDP (RFC 4566 with the AES67 / RFC 7273 clock attributes) of one transmitter. |
| `fn path_lines(path: &[String], last: &str, base: &str) -> String` | Gives the signal path lines of the SDP (wbs_plugin::path), at the session level before m=. |
| `struct SdpInfo` | What the SDP of a transmitter says about its signal (the i= lines and the block of each channel). |
| `fn channel_lines(chans: &[services::ChannelDesc], first: usize, n: usize) -> String` | Gives the block of each channel for channels `first .. first+n` of a described flow, numbered from 01. |
| `fn pick_frames(payload: &[u8], nch: usize, n: usize, first: usize, channels: usize) -> Vec<Vec<f32>>` | Gives interleaved frames of `channels` channels from planar f32 LE (`nch` channels × `n` frames), from channel `first`. |
| `fn dyn_label(l: &str) -> String` | Gives the label of an on-demand flow: "Ward-Beck Master Bus (Float32 5.1).Compressed" -> "Master Bus 5.1.Compressed". |
| `fn sap_packet(flow_id: &str, version: u32, sdp: &str, delete: bool) -> Vec<u8>` | Makes a SAP packet (RFC 2974): v1, IPv4 origin, no auth, application/sdp payload. |
| `fn l24(frames: &[Vec<f32>]) -> Vec<u8>` | Gives interleaved big-endian 24-bit samples. |
| `fn rtp_packet(seq: u16, ts: u32, ssrc: u32, frames: &[Vec<f32>]) -> Vec<u8>` | Makes an RTP packet: the 12-byte header and the L24 payload. |
| `const PAYLOAD_TYPE: u8 = 96` | The RTP payload type of each transmitter. |
| `const PTIME_FRAMES: usize = 48` | The frames in one packet at 48 kHz (1 ms). |
| `const ENGINE_FLOWS: [&str; 4] =` | The engine flows that transmit, in the order of the router (X67-1 … 4 = groups .1 … .4). |
| `const SPITTER_FLOWS: [(usize, &str); 5]` | The Bit Spitter's own transmitters: its 1, 2, 4, 8 and 16-channel flows (mxl spitters), groups .11 … .15 (by-id 11 … 15). |
| `const SPITTER_INDEX: usize = 10` | The group index of the first Bit Spitter transmitter (.11). |
| `const LOOP_OUTS: [(&str, &str); 2] = [("wbs-network-ams81", "Network loop out") …` | The loop outs, X67-5 / 6 (groups .5 / .6): the AMS-81 outputs of the network and MoIP receivers, 48 kHz 5.1. |
| `const RX8_INDEX: usize = 22` | The group index of the first stereo transmitter of the RX-8 (rx1, .23). |
| `const RX8_INDEX_2: usize = 44` | The group index of the transmitter of rx9 (.45). |
| `const RX8_OUTS: usize = 16` | The number of RX-8 stereo transmitters. |
| `fn rx8_index(n: usize) -> usize` | Gives the group index of the fold-down of receiver line `n` (0-15). |
| `fn rx8_fold(n: usize) -> String` | Gives the flow id of the fold-down of receiver line `n` (0-15): "wbs-rx&lt;n+1>-ams81". |
| `struct Extra` | One wide or odd-rate transmitter of the Bit Spitter (groups .16 … .22, by-id 16 … 22). |
| `const SPITTER_EXTRA: [Extra; 7]` | The wide and odd-rate transmitters of the Bit Spitter. |
| `const EXTRA_INDEX: usize = SPITTER_INDEX + SPITTER_FLOWS.len()` | The group index of the first wide or odd-rate transmitter (.16). |
| `const BATCH_INDEX: usize = 30` | The group index (by-id - 1) of the first batch transmitter (by-id 31). |
| `const DYN_INDEX: usize = 60` | The group index of the first transmitter made on demand (.61). |
| `const DYN_MAX: usize = 40` | The number of groups for the transmitters made on demand. |
| `const DYN_INDEX_2: usize = 202` | The group index of the second block of transmitters made on demand (.203). |
| `const DYN_MAX_2: usize = 48` | The number of groups in the second block. |
| `const LTC_INDEX: usize = 160` | The group index of the first LTC transmitter (.161). |
| `const LTC_MAX: usize = 22` | The number of LTC transmitters. |
| `const ROUTER_INDEX: usize = 190` | The group index of the first router output (.191). |
| `const ROUTER_MAX: usize = 12` | The number of router outputs. |
| `fn router_slot(flow_id: &str) -> Option<usize>` | Gives the place of a router output in its block: "wbs-router-out-3" → 2. |
| `fn ltc_slot(flow_id: &str) -> Option<usize>` | Gives the place of an LTC flow in the LTC block: "wbs-ltc-29df-utc" → its place (rate by rate, UTC / COMPUTER / OFFSET). |
| `fn on_demand(flow_id: &str) -> bool` | Gives true when the flow gets a transmitter on demand. |
| `fn frames_for(channels: usize, rate: u32) -> usize` | Gives the frames in each packet for `channels`: 1 ms up to 8 channels, else 125 µs. |
| `const GST_OFFSET: usize = 100` | The group index of a twin is the index of its native transmitter + 100 (.101 …). |
| `const GST_SUFFIX: &str = ".gst"` | The end of the id of a twin. |
| `enum Engine` | What puts the packets of a transmitter on the wire. |
| `fn name(self) -> &'static str` (`Engine`) | Gives "native" or "gst". |
| `fn ptime_text(frames: usize, rate: u32) -> String` | Gives the ptime of the SDP (ms) for `frames` at `rate`: "1", "0.125", "1.08844". |
| `fn port() -> u16` | Gives the RTP port (WBS_AES67_PORT, default 5004). |
| `fn rtsp_port() -> u16` | Gives the RTSP port (WBS_AES67_RTSP_PORT, default 9010). |
| `fn ttl() -> u32` | Gives the multicast TTL (WBS_AES67_TTL, default 16). |
| `fn group_for(index: usize) -> Ipv4Addr` | Gives the multicast group of the transmitter at `index`: 239.69.&lt;host octet 4>.&lt;index + 1>, or the base of WBS_AES67_NET. |
| `fn groups() -> Vec<Ipv4Addr>` | Gives each group that this Tap can transmit on, running or not: the natives and their twins, the batch, the RX-8, the on-demand, LTC and router blocks. |
| `fn is_loop(source: Option<&str>, ours: &[Ipv4Addr]) -> bool` | Gives true when a receiver that takes `source` gives one of our own groups back into a loop out. |
| `fn sanitize_name(raw: &str) -> Option<String>` | Cleans a transmitter name from a request: trimmed, no control characters, at most 64 characters. |
| `fn autostart()` | Starts the transmitters of WBS_AES67 at the start: "all" (or "1"), or a comma list of flow ids. |

</details>

### Face

| Export | File | What it is |
|---|---|---|
| `const explorer` | [web/explorer.ts](web/explorer.ts) | The one state of the explorer. |
| `drawGraph(cv, points, max)` | [web/graph.ts](web/graph.ts) | Draws `points` (oldest first, `max` = 5 minutes) on `cv`, at the canvas's shown size. |
| `age(ms)` | [web/index.ts](web/index.ts) | A time in ms as a short age: 12 MS, 5 S, 12 MIN, 3 H, 2 D. |
| `shape(f)` | [web/index.ts](web/index.ts) | A flow's rate and width: "48K 2CH", "44.1K 1CH", "VIDEO 30FPS". |
| `class MxlExplorerView` | [web/index.ts](web/index.ts) | The view of MXL DOMAIN EXPLORER: it draws the bay, fills the lists, moves the meter and handles the clicks. |

`data-*` handles (the code looks for them): `data-mxe-age`, `data-mxe-alarm`, `data-mxe-back`, `data-mxe-bars`, `data-mxe-domain`, `data-mxe-f`, `data-mxe-fields`, `data-mxe-flow`, `data-mxe-flows-title`, `data-mxe-graph`, `data-mxe-gst`, `data-mxe-list`, `data-mxe-m`, `data-mxe-name`, `data-mxe-next`, `data-mxe-page`, `data-mxe-s`, `data-title`.

`data-*` marks (the face writes them; the XTM's shell or CSS reads them): `data-meter-ch`, `data-rack-units`.
<!-- /made:hooks -->

## Build with it

<!-- made:build -->
The crate `wbs-mxl-explorer` is a member of the workspace of the [Ward-Beck Audio Tap](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap), where this repo is `modules/MXL-Explorer.WBSps.ca`. It builds there, not alone. Another crate of the workspace uses it with:

```toml
[dependencies]
wbs-mxl-explorer = { path = "../../MXL-Explorer.WBSps.ca/rust" }
```

The example [rust/examples/use_it.rs](rust/examples/use_it.rs):

```rust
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
```

Build and test:

```sh
git clone --recurse-submodules https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap && cd Ward-Beck-Audio-Tap
cargo test -p wbs-mxl-explorer
cargo run -p wbs-mxl-explorer --example use_it

# the face, in the XTM
git clone --recurse-submodules https://github.com/WardBeckSystems/XTM.WBSps.ca && cd XTM.WBSps.ca
npm install && npx vite
```
<!-- /made:build -->

## Reuse it

<!-- made:reuse -->
- **As a Tap plugin**: `wbs-mxl-explorer` plugs into the Audio Tap. Put it in the dependencies of `host/`; the host finds its `plug()`. Leave it out, and the Tap runs without it.
- **As a crate**: the DSP is [`wbs-aes67`](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap/tree/main/apps/aes67/src), in its own repo.
- **Its engine** is the plugin `aes67` of the [Ward-Beck Audio Tap](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap): use it through the routes above.
- **As a face**: the XTM mounts this repo as `MXL-Explorer.WBSps.ca/`. The face imports the parts that it shares (the module shell, the dot screens) from the `src/` of the XTM, so it runs inside the XTM or a page with that folder. The XTM uses it so (`src/app.ts`):

  ```ts
  mountLazy(mxlexplorerStageEl, () => import('../MXL-Explorer.WBSps.ca/web'), (m, el) => new m.MxlExplorerView(el).build());
  ```
- **Licence**: Apache 2.0 ([LICENSE](LICENSE), [NOTICE](NOTICE)). Keep the notices. Ward-Beck Systems is a trademark; the licence does not cover the name.
<!-- /made:reuse -->

- `rust/src/loudness.rs` and `rust/src/truepeak.rs` need only the standard library. Give them planar samples from any
  source; `rust/examples/use_it.rs` shows how.
- `rust/src/scan.rs` (`Scanner`) lists the domains and flows below any folder. It reads only; it changes no flow.
- `web/graph.ts` (`drawGraph`) draws the 5-minute graph on any canvas.

`module.json` also holds the card of the **X67** transmitters (OUTPUTS → TRANSMITTERS). Their face is in the XTM
(`src/views/data-stream-view.ts`), which has no module repo of its own for them.

## Test

<!-- made:test -->
The tests and the procedure by hand: [TEST.md](TEST.md). From the XTM's folder:

```sh
node tools/module-test.mjs MXL-Explorer.WBSps.ca
```
<!-- /made:test -->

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
