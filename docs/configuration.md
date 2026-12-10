---
title: Configuration and enrolment
nav_order: 3
---

# Configuration and enrolment

All configuration keys are documented in [`config/face-auth.toml.example`](https://github.com/karanshukla/vinoAuthFace/blob/main/config/face-auth.toml.example). The [settings window](settings.md) lets you view and edit both system and user configs in a GUI.

## Config sources

### PAM authentication (`vinoauthface-auth`)

| Source | Effect |
|---|---|
| `/etc/face-auth.toml` (root-owned) | Authoritative for all settings |
| `~/.config/face-auth.toml` | May only make authentication **stricter** (see [user overrides](#what-a-user-may-override-at-the-login-prompt)) |
| `FACE_AUTH_*` environment variables | **Ignored** |

### Root enrolment (`vinoauthface enroll` and `improve`)

When run as root, only `/etc/face-auth.toml` and explicit CLI flags are read (`~/.config/face-auth.toml` and `FACE_AUTH_*` from `sudo -E` are ignored). `--device` must point to an IR capture node or match `device` in `/etc/face-auth.toml`.

### Offline tools and non-root enrolment

Offline tools (`vinoauthface-camera-diag`, `vinoauthface-similarity-check`) and non-root `--embeddings-dir` runs layer in order: `FACE_AUTH_*` env vars, `~/.config/face-auth.toml`, then `/etc/face-auth.toml`. Env vars use the flat key names (e.g. `FACE_AUTH_CAPTURE_TIMEOUT_MS`).

Example `/etc/face-auth.toml`:

```toml
threshold = 0.6
scan_duration_ms = 5000
liveness.preset = "standard"
guards.start_delay_ms = 100
```

### Grouped keys

Settings use dotted prefixes: `liveness.*`, `lockout.*`, and `guards.*` (`seat_check`, `abort_if_ssh`, `abort_if_lid_closed`, `start_delay_ms`, `start_delay_scope`, `require_confirmation_elevation`). Write them as dotted keys rather than TOML `[table]` headers so keys appended at the end of `/etc/face-auth.toml` by scripts stay top-level. Legacy flat names still work and take precedence.

`liveness.preset` configures motion liveness:

| Preset | Motion threshold | Residual threshold | Behaviour |
|---|---|---|---|
| `off` | `0` | `0` | Disables motion liveness; a still photo or screen replay can unlock |
| `standard` | `0.01` | `0` | Default; rejects static photos while allowing natural drift |
| `strict` | `0.01` | `0.3` | Also rejects hand-moved photos; may fail if you hold completely still |

Setting `liveness.motion_threshold` or `liveness.residual_motion_threshold` overrides that field from the preset.

### What a user may override at the login prompt

A user's `~/.config/face-auth.toml` (owned by that user, resolved via `getent passwd`) is applied strictly as a narrowing overlay:

| Keys | Behaviour during PAM authentication |
|---|---|
| `threshold`, `detector_threshold`, `liveness.motion_threshold`, `liveness.residual_motion_threshold`, `liveness.preset`, `min_face_size_ratio` | Applied only if **>= the system value**. Looser values are ignored. |
| `device` | Applied only if it points to a real IR capture device on this machine. |
| `scan_duration_ms`, `scan_interval_ms`, `capture_timeout_ms`, `liveness.grace_ms` | Applied within built-in bounds. |
| `model_path`, `detector_model_path`, `embeddings_dir`, `pinned_camera_*`, `lockout.*`, `seal_embeddings`, `backend`, `npu_device`, `liveness.window_ms`, `bind_camera`, `guards.*` | **Ignored** (system policy only). |

To loosen matching thresholds, edit `/etc/face-auth.toml` as root.

### Leave `device` unset

UVC cameras usually expose a metadata node next to the capture node under the same card name. Leaving `device` unset lets auto-detection pick the first valid IR capture node. `pin-camera.sh` sets `device` automatically when pinning.

## Enrolment

Enrolment writes to a root-owned store, so run it with `sudo`:

```bash
sudo vinoauthface enroll --user $USER           # replace templates with a new capture
sudo vinoauthface improve --user $USER          # append frames for new lighting or angles
sudo vinoauthface enroll --guided --user $USER  # guided pose capture
```

`--guided` (for `enroll` and `improve`) captures measured poses; see [settings.md](settings.md#guided-enrolment). Running `improve` under different lighting helps recognition accuracy. Both commands accept `--user`, `--frames`, `--interval`, `--device`, `--threshold`, `--model`, `--embeddings-dir`, and `-v`.

> Note: The CLI binary is `vinoauthface`, while config files (`face-auth.toml`), `FACE_AUTH_*` env vars, `/var/lib/face-auth`, and the `face-auth` group keep the `face-auth` name.

Always re-enrol after switching recognition or detector models (vinoAuthFace checks the stored model tag and rejects mismatched templates).

## Recognition model: mbf vs r50

| Property | `mbf` | `r50` |
|---|---|---|
| Backbone | MobileFaceNet | ResNet50 |
| InsightFace pack | `buffalo_sc` | `buffalo_l` |
| Default for | CPU (`tract`) builds | OpenVINO / NPU builds |

`r50` gives a wider margin between genuine matches and impostors at a small speed cost. `deploy.sh` picks `r50` for OpenVINO builds and `mbf` for CPU builds, or preserves the model used by existing templates. Override with:

```bash
sudo FACE_AUTH_RECOGNITION_MODEL=r50 ./deploy.sh   # or mbf
```

Switching models requires re-enrolling because `mbf` and `r50` embeddings are incompatible. Each template file stores the model tag that created it. See [architecture.md](architecture.md#models) for sources and licensing.
