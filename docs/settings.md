---
title: Settings window
nav_order: 8
---

# Settings window

`vinoauthface-settings`, or **vinoAuthFace** in the app menu, is a GUI for editing `/etc/face-auth.toml` and `~/.config/face-auth.toml`. It runs as your user and does not participate in authentication.

```bash
vinoauthface-settings    # or --page face|matching|liveness|camera|models|security|you|about
```

## Install

Installed by default with the tray, by both `install.sh` and `deploy.sh`. Pass `--no-settings` (or set `FACE_AUTH_SETTINGS=0` for `deploy.sh`) to leave it out.

Requires the tray's root helper and links against glibc for Wayland/OpenGL. Installs `/usr/local/bin/vinoauthface-settings` and `/usr/local/share/applications/vinoauthface-settings.desktop`. Re-deploys and upgrades keep it if it's there and leave it out if the tray is installed without it; pass `--with-settings` to add it.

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

On **About**, nothing checks the network until you click **Check for updates**. For a reminder once a day, turn on **Remind me about updates** on the **Security** page (`update_check = true`; off by default). Installing always asks for your password.

Sliders cover the values worth using, not everything the files accept. A value set by hand outside a slider's range, or between named choices (shown as **Custom**), is displayed and kept. To go below the standard match threshold, edit `/etc/face-auth.toml`.

| Choice | Value |
|---|---|
| Match threshold: Standard / Strict / Very strict | `threshold` = `0.6` / `0.65` / `0.7` |
| Non-rigid motion: Not required / Required | `liveness.residual_motion_threshold` = `0` / `0.3` |

On **Personal**, each value follows the system's until you click **Override** or pick a stricter choice. **Use system** or **Same as system** goes back.

Settings most people never need are folded under **Advanced** at the end of Matching, Liveness and Personal, and under the lockout settings on Security. Its label counts the ones changed from their defaults, and a note appears above it when one weakens security, is ignored, or can stop face unlock.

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
