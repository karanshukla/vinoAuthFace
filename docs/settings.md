---
title: Settings window
nav_order: 8
---

# Settings window

`vinoauthface-settings` is an optional GUI for editing `/etc/face-auth.toml` and `~/.config/face-auth.toml`. It runs as your user and does not participate in authentication.

```bash
vinoauthface-settings    # or --page face|matching|liveness|camera|models|security|you|about
```

## Install

```bash
curl -fsSL https://github.com/karanshukla/vinoAuthFace/releases/latest/download/install.sh | sudo bash -s -- --with-settings
sudo ./deploy.sh --with-settings   # or from a checkout
```

Requires the tray's root helper and links against glibc for Wayland/OpenGL. Installs `/usr/local/bin/vinoauthface-settings` and `/usr/local/share/applications/vinoauthface-settings.desktop`. Re-deploys and upgrades preserve it; pass `--no-settings` or run `uninstall.sh` to remove it.

## Pages

| Page | Covers |
|---|---|
| **Face** | [Guided enrolment](#guided-enrolment) |
| **Matching** | `threshold`, `detector_threshold`, `min_face_size_ratio`, `scan_duration_ms`, `liveness.grace_ms`, `capture_timeout_ms`, `scan_interval_ms` |
| **Liveness** | `liveness.preset`, `liveness.motion_threshold`, `liveness.residual_motion_threshold`, `liveness.window_ms` |
| **Camera** | `device`, `bind_camera`, removing a camera pin |
| **Models** | `model_path`, `detector_model_path`, `backend`, `npu_device`, [model and cache cleanup](#disk-space) |
| **Security** | `guards.*`, `lockout.*`, `seal_embeddings`, `embeddings_dir`, `update_check` |
| **Personal** | `~/.config/face-auth.toml`: stricter thresholds, scan timing, IR camera override, `tray_idle_minutes` |
| **About** | Installed version, manual update check, and links |

On **About**, nothing checks the network until you click **Check for updates** (hidden if `update_check = false`).

## Saving

Edits on **Personal** save immediately to `~/.config/face-auth.toml`; values looser than the system config are marked **Ignored**.

System-wide edits queue until you click **Apply…** (runs `pkexec /usr/local/libexec/vinoauthface-helper write-config` to validate and atomically update `/etc/face-auth.toml`) or **Discard**. New camera pins must still be set with `sudo vinoauthface-pin-camera`.

## Guided enrolment

The **Face** page walks through straight-on, left/right turns, up/down tilts, and glasses poses, skipping near-duplicate frames. **Start** / **Enrol again** runs `vinoauthface enroll --guided` (replaces templates); **Add poses** runs `vinoauthface improve --guided` (appends). **Skip** advances to the next pose and **Stop** aborts without saving. There is no live camera preview so frames stay inside the root process.

In a terminal, run `sudo vinoauthface enroll --guided --user $USER` (`Enter` skips a step; `cancel` aborts).

## Your own models

`model_path` and `detector_model_path` are shown read-only; edit `/etc/face-auth.toml` to change them, placing custom `.onnx` files in a root-owned directory:

```bash
sudo install -m 644 my-model.onnx /usr/local/share/face-auth/
```

Click **Check** to validate a model on CPU (`tract`). Switching models requires all users to re-enrol.

## Disk space

On the **Models** page:

- **Unused models:** Lists `.onnx` files in `/usr/local/share/face-auth` not used by `/etc/face-auth.toml` and lets you delete them (`delete-unused-models`).
- **Compiled cache:** Shows `/var/cache/face-auth` size and lets you clear it (`clear-cache`); it rebuilds on the next unlock or with `sudo vinoauthface-auth --warm-cache`.

Face templates in `/var/lib/face-auth` are never modified here (only `sudo vinoauthface-uninstall --purge` deletes them).
