---
title: Architecture
nav_order: 10
---

# Architecture

## How it works

```text
PAM (sudo / gdm-password / swaylock / hyprlock / polkit-1 / kde-fingerprint or kde-smartcard / cosmic-greeter)
  │
  ▼
vinoauthface-auth (set-group-ID face-auth)
  ├─ Scrub caller environment if running with elevated privileges
  ├─ Resolve PAM_USER via getent; non-root callers may only authenticate themselves
  ├─ Refuse remote PAM_RHOST sessions and SSH ancestry
  ├─ Load /etc/face-auth.toml + narrowing user overlay
  ├─ Verify pinned camera identity and check lockout
  ├─ V4L2 capture (IR node; GREY/YUYV/Y16), keeping brighter of each frame pair
  ├─ Reject dark/flat frames and apply CLAHE equalization
  ├─ Face detection (SCRFD det_500m): bounding box + five landmarks
  ├─ Align landmarks to ArcFace template and normalize
  ├─ Encode (tract or OpenVINO; MobileFaceNet or ResNet50)
  ├─ Check motion liveness across matching face frames
  ├─ Cosine similarity against stored templates
  └─ Exit 0 (match) or exit 1 (no match → password prompt)
```

## Models

### Recognition and detection

Face recognition uses InsightFace weights:

- `w600k_r50.onnx` (ResNet50 from `buffalo_l`) on OpenVINO builds
- `w600k_mbf.onnx` (MobileFaceNet from `buffalo_sc`) on CPU builds (see [configuration.md](configuration.md#recognition-model-mbf-vs-r50))

Face detection uses InsightFace `det_500m.onnx` (SCRFD from `buffalo_sc`), which outputs a bounding box and five facial landmarks for alignment before encoding. If `det_500m.onnx` is absent, vinoAuthFace falls back to the legacy box-only `version-slim-320.onnx` detector ([Ultra-Light-Fast-Generic-Face-Detector-1MB](https://github.com/Linzaer/Ultra-Light-Fast-Generic-Face-Detector-1MB), MIT). `detector_model_path` also supports BlazeFace-style five-point detectors (`regressors` and `classificators` outputs; none shipped). Switching detectors requires re-enrolling.

### Licensing

InsightFace's model zoo weights (`w600k_mbf.onnx`, `w600k_r50.onnx`, `det_500m.onnx`) are licensed for **non-commercial research use only**. No models are checked into this repo; `deploy.sh` downloads and verifies them against `config/models.sha256`.

## Why it is built this way

Most Linux face-auth tools require a D-Bus daemon or system Python runtime, forcing package layering and reboots on immutable distros (Bazzite, Bluefin, Fedora Silverblue, Kinoite). vinoAuthFace installs standalone binaries under `/usr/local` with no daemon or systemd units.

The camera pipeline is IR-only (no RGB fallback) because active near-IR illumination resists screen spoofing and works in the dark. Optional OpenVINO inference runs larger models like `w600k_r50` on Intel NPUs.

## Relationship to upstream

Fork of [authFace](https://github.com/pfalkingham/authFace), kept in sync with upstream. Additions in this fork:

- Motion liveness (including opt-in non-rigid residual motion check) — [security.md](security.md#presentation-attacks-something-held-up-to-the-real-camera)
- Exponential failed-match lockout without blocking password fallback — [troubleshooting.md](troubleshooting.md#face-auth-stopped-being-tried-after-a-few-failures)
- Physical USB port camera pinning — [security.md](security.md#frame-injection-a-fake-camera)
- SCRFD face detection and landmark alignment — [Models](#models)
- Optional OpenVINO / Intel NPU backend — [install.md](install.md#openvino--npu-backend)
- `mbf` / `r50` recognition models with model-tagged templates — [configuration.md](configuration.md#recognition-model-mbf-vs-r50)
- `polkit-1`, Bitwarden biometric unlock, and KDE lock/login screen support — [pam.md](pam.md)
- `YUYV` and `Y16` sensors and greyscale IR auto-detection — [hardware.md](hardware.md)
- Prebuilt releases, `.deb`/`.rpm` packages, `vinoauthface-camera-diag`, and `vinoauthface-similarity-check`
- Optional tray icon ([tray.md](tray.md)) and settings window ([settings.md](settings.md)) replacing upstream's GTK GUI and GNOME extension

See [CHANGELOG.md](https://github.com/karanshukla/vinoAuthFace/blob/main/CHANGELOG.md) for full history.

## Project structure

```text
crates/
  face-auth-core/          # Capture, config, detection, inference, storage, liveness, lockout
  face-auth/               # PAM binary (reads PAM_USER) and vinoauthface-unseal
  face-enroll/             # vinoauthface CLI (enroll, improve, doctor)
  face-camera-diag/        # Standalone camera discovery tool (list, dump)
  face-similarity-check/   # Offline photo FAR/TAR evaluation tool
  face-auth-tray/          # Tray icon and vinoauthface-helper (pkexec)
  face-auth-settings/      # Optional egui settings window
config/face-auth.toml.example
selinux/face-auth.{te,fc}
install.sh / deploy.sh / uninstall.sh / setup.sh / upgrade.sh
login-mode.sh / setting-mode.sh / pin-camera.sh
```
