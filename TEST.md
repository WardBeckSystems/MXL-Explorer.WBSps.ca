# Test: X700 MXL DOMAIN EXPLORER

## Automated test

Run this command in the XTM ([XTM.WBSps.ca](https://github.com/WardBeckSystems/XTM.WBSps.ca)):

```sh
node tools/module-test.mjs MXL-Explorer.WBSps.ca
```

The command uses [test/module-test.json](test/module-test.json). It checks these items:

| Check | What it checks |
|---|---|
| `cargo test -p wbs-mxl-explorer` | The K-weighting: 997 Hz at 0 dBFS = −3.01 LUFS at 44.1, 48 and 96 kHz; 1 kHz at −20 dBFS = −23.0 LUFS; the windows fill before they read; the LFE is left out and the surrounds weigh 1.41. The official and WBS `flow_def.json`. A scan of a temporary base: the formats, the label, an alias, a folder that is not a flow, the state of each flow. The ring read that wraps, the de-interleave, the GStreamer pipeline, the hints. |
| The XTM, headless, on MOIP → MXL EXPLORER | 3 modules, each with the number X700: `.mxe-domains`, `.mxe-flows`, `.mxe-flow` |
| The XTM, headless, on OUTPUTS → TRANSMITTERS, with a stubbed list of flows | The X67 modules draw their groups, and no text says MXL67 |
| `GET /api/mxl/explorer` (only when the Tap answers) | The keys `base`, `gst`, `domains` |

These checks need no GStreamer.

A check against this machine's `/dev/shm/mxl`, without the Tap (it only reads):

```sh
cargo test -p wbs-mxl-explorer -- --ignored --nocapture
WBS_EXPLORER_FLOW=domain-wbs-dmf-01/wbs-flow-ref-tone cargo test -p wbs-mxl-explorer -- --ignored --nocapture
```

It prints each domain, three flows of each, GStreamer's state, and a 4 s meter of one flow.

## Test by hand

You need GStreamer with `mxlsrc` (see [README.md](README.md#the-two-flow-formats)) for step 5.

1. Open MOIP → MXL EXPLORER. Make sure that no module shows an alarm, and GSTREAMER shows `MXLSRC READY`.
2. Make sure that DOMAINS lists each folder of `/dev/shm/mxl`. A domain where the Tap writes has a green lamp.
3. Click a domain. Make sure that FLOWS lists its flows, and that the lamps of the flows that write are green.
4. Pick `wbs-flow-ref-tone` (a −18 dBFS tone on 6 channels). Make sure that FLOW shows METER `RING`, six bars at
   −18 dBFS, and M and S at −13.4 LUFS (L R C at weight 1, Ls Rs at 1.41, the LFE left out).
5. Write a −20 dBFS 1 kHz tone into an official flow:
   ```sh
   LD_LIBRARY_PATH=<MXL-SDK>/build/Linux-Clang-Release/lib gst-launch-1.0 audiotestsrc freq=1000 volume=0.1 is-live=true \
     ! audio/x-raw,format=F32LE,rate=48000,channels=2 ! mxlsink domain=/dev/shm/mxl/domain-test flow-id=<a uuid> label=TEST
   ```
   Open `domain-test` and pick `TEST`. Make sure that METER shows `GSTREAMER`, two bars at −20 dBFS, and M and S at
   −20.0 LUFS. Stop the tone: the lamp goes off within 2 s.
6. Leave the rack. 5 s later, `GET /api/plugins` shows the explorer device off (no meter runs).

Last test by hand: 2026-12-12, without the Tap (the ignored test above). `wbs-flow-ref-tone` read −18.0 dBFS on 6
peaks and −13.4 LUFS M and S. An official flow written by `mxlsink` (1 kHz, −20 dBFS, 2 channels) read through
`mxlsrc`: −20.0 dBFS peaks, −20.0 LUFS M and S, active, age 23 ms.
