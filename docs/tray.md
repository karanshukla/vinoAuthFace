---
title: Tray icon
nav_order: 7
---

# Tray icon

`vinoauthface-tray` is an optional session tray icon showing scan state, status, and quick actions. It runs as your user and does not participate in authentication.

Privileged actions invoke `pkexec`, which requires a polkit agent:

| Desktop | Tray support | Polkit agent |
|---|---|---|
| KDE Plasma | Native | Built in |
| GNOME | Needs AppIndicator extension | Built in |
| COSMIC | Panel status area applet | Built in |
| sway / Hyprland | Needs a bar tray module (e.g. Waybar) | Start one (`hyprpolkitagent`, `polkit-gnome`, `lxqt-policykit`) |

## Install

Installed by default (skip with `--no-tray` or `FACE_AUTH_TRAY=0`). Starts at login via `/etc/xdg/autostart/vinoauthface-tray.desktop`, or run `vinoauthface-tray` directly (single-instance per session). **vinoAuthFace** in the app menu runs `vinoauthface-tray --settings`: it opens the [settings window](settings.md) if installed, and starts the tray if it isn't running.

| File | Purpose |
|---|---|
| `/usr/local/bin/vinoauthface-tray` | Tray application |
| `/usr/local/libexec/vinoauthface-helper` | Root helper invoked via `pkexec` |
| `/usr/share/polkit-1/actions/io.github.karanshukla.vinoauthface.policy` | Polkit actions (`/usr/local/share/polkit-1/actions` on read-only `/usr`) |
| `/etc/xdg/autostart/vinoauthface-tray.desktop` | Autostart entry (tray only) |
| `/usr/local/share/applications/vinoauthface-{tray,enrol}.desktop` | Desktop launchers (`enrol` is hidden from the app menu) |
| `/usr/local/share/face-auth/{login,setting}-mode.sh` | Login screen and Settings menu helpers |

## Menu

- **Update to vN…:** Shown when a newer release exists and `update_check = true` (off by default). Runs `vinoauthface-upgrade` and restarts the tray. A deb or rpm install links to the release instead.
- **Status:** Shows camera, enrolment state, backend, models, and version (`sudo vinoauthface doctor` for full diagnostics).
- **Enrol face… / Add face scans…:** Runs `enroll` or `improve` for your user.
- **Test scan:** Runs a live verification scan and shows a notification.
- **Login screen:** Shown on Plasma Login / SDDM to switch between `off`, `both`, and `face`.
- **Settings:** Opens the [settings window](settings.md) if installed; otherwise shows a submenu for **Security** (`Convenient`, `Balanced`, `Strict`), **Scan time**, **Confirm sudo with Enter**, **Remind me about updates**, and **Hide icon when idle** (saved to `~/.config/face-auth.toml` via `tray_idle_minutes`).

Manual `/etc/face-auth.toml` values that do not match a submenu preset show as `custom`. Options that can break login or weaken security (disabling liveness, camera pinning, model paths, `lockout.*`, `seal_embeddings`) stay out of the tray submenu.

### Icon states and idle hiding

- **Ready:** Green emitter dot (enrolled with a detected IR camera).
- **Not ready:** Dimmed icon until enrolled with a working camera.
- **Scanning:** Amber emitter dot while `vinoauthface-auth` is running in `/proc` (hidden if `/proc` uses `hidepid`).

After `tray_idle_minutes` of inactivity (default `30`, `0` disables), the icon switches to `Passive` so Plasma moves it to the panel drawer until the next scan, status change, or click.

## Privileges

- **Process monitoring over `/proc`:** `vinoauthface-auth` never writes status files into your user session. The tray watches the binary with inotify and reads `/proc` only once it has been run, or every 2 seconds if it can't be watched.
- **Fixed helper verbs:** `vinoauthface-helper` accepts only fixed `exec.argv1` verbs (`enrol`, `retrain`, `upgrade`, `login-*`, `set-*`, `write-config`, `delete-unused-models`, `clear-cache`) and reads the target user from `PKEXEC_UID`. All actions require `auth_admin`.
- **Polkit approval:** Because `deploy.sh` patches `polkit-1`, a face match can approve tray polkit prompts unless you remove vinoAuthFace from `/etc/pam.d/polkit-1`.
- **Lockout applies to Test scan:** Failed test scans increment the lockout counter like normal attempts.
