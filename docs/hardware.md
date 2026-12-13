---
title: Hardware and diagnostics
nav_order: 5
---

# Hardware and diagnostics

## Compatibility

vinoAuthFace reads cameras strictly over V4L2 via `uvcvideo` on **x86_64**. Cameras behind `libcamera` or MIPI CSI stacks (such as Intel IPU6) are unsupported.

You need an IR capture node outputting `GREY`, `YUYV`, or `Y16` for active near-IR spoof resistance to hold. Capture automatically scales `Y16` intensities to handle both low- and high-aligned sensors.

| Camera stack | `vinoauthface-camera-diag list` | Support |
|---|---|---|
| UVC IR (`uvcvideo` + `GREY`/`YUYV`/`Y16`) | `DRIVER=uvcvideo`, IR node in `GREY`/`YUYV`/`Y16` | Supported |
| UVC RGB-only | `DRIVER=uvcvideo`, colour nodes only | Never auto-detected; MJPEG is rejected, and `YUYV` lacks IR spoof resistance |
| Intel IPU6 / MIPI / libcamera | No standard `uvcvideo` node | Not supported |

### Reports

| Laptop | IR camera | Driver | Status |
|---|---|---|---|
| Reference FHD IR laptop | `2b7e:55c0`, `/dev/video2`, `GREY` | `uvcvideo` | Supported |

To report working or broken hardware, open a [GitHub issue](https://github.com/karanshukla/vinoAuthFace/issues/new) with `sudo vinoauthface doctor --report` (or `vinoauthface-camera-diag list` if not installed).

## vinoauthface-camera-diag

Standalone offline diagnostic tool (not installed by `deploy.sh`):

```bash
curl -fL https://github.com/karanshukla/vinoAuthFace/releases/latest/download/vinoauthface-binaries-x86_64.tar.xz \
  | tar -xJ vinoauthface-camera-diag-x86_64-unknown-linux-musl
./vinoauthface-camera-diag-x86_64-unknown-linux-musl list
```

Or build from source with `cargo build --release -p face-camera-diag`.

### Listing V4L2 devices

```text
$ vinoauthface-camera-diag list
DEVICE         DRIVER     CARD                         VID:PID    FORMAT         NOTES
/dev/video0    uvcvideo   Integrated_Webcam_FHD: Integrat 2b7e:55c0  1920x1080 MJPG
/dev/video1    uvcvideo   Integrated_Webcam_FHD: Integrat 2b7e:55c0  -
/dev/video2    uvcvideo   Integrated_Webcam_FHD: Integrat 2b7e:55c0  360x360 GREY   <- auto-detect picks this
/dev/video3    uvcvideo   Integrated_Webcam_FHD: Integrat 2b7e:55c0  -
```

Nodes reporting `GREY`, `YUYV`, or `Y16` can be captured; `-` is usually a metadata node. Even when sysfs truncates card names without "IR", auto-detection identifies native greyscale capture nodes.

### Dumping a test frame

Capture a single PGM frame to verify the IR illuminator produces a lit image:

```bash
vinoauthface-camera-diag dump --device /dev/video2 --out frame.pgm
```

## Other tools

From a source checkout:

| Command | Purpose |
|---|---|
| `cargo run --example detect-camera` | Explains why each V4L2 node is or is not treated as IR |
| `cargo run --example frame-stats` | Prints per-frame brightness to diagnose strobing illuminators |
| `cargo run --release --example bench` | Measures pipeline stages |

### `vinoauthface-similarity-check`

Scores image files against enrolled templates offline (requires `sudo` to read root-owned templates):

```bash
sudo vinoauthface-similarity-check --user $USER photo1.jpg photo2.png
```

Batch mode measures TAR, FAR, and EER across genuine and impostor directories:

```bash
sudo vinoauthface-similarity-check --user $USER --genuine-dir me/ --impostor-dir others/ \
  --sweep 0.30:0.70:0.02 --csv scores.csv
```

- `--sweep START:END:STEP` prints `threshold,far,frr` CSV rows.
- `--csv FILE` writes per-image scores.
- Either `--genuine-dir` or `--impostor-dir` can be used on its own.
