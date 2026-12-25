---
title: Troubleshooting
nav_order: 6
---

# Troubleshooting

Diagnostic commands:

```bash
sudo vinoauthface doctor                                                      # full install check
sudo vinoauthface doctor --report                                             # anonymized report for issues
sudo vinoauthface doctor --json                                               # the same checks, for scripts
vinoauthface-camera-diag list                                                 # inspect V4L2 nodes
sudo env RUST_LOG=face_auth_core=debug,vinoauthface_auth=debug vinoauthface-auth --verify $USER
echo $?                                                                       # 0 = match, 1 = no match, 2 = error
journalctl -b -t vinoauthface-auth                                            # recent PAM scan outcomes
sudo ausearch -m avc -ts recent                                               # SELinux denials
```

`RUST_LOG` only applies to `sudo ... --verify`. Under PAM, `vinoauthface-auth` strips caller environment variables and logs one line per scan to syslog (`authpriv`).

## "PAM_USER is not set"

`vinoauthface-auth` does not read `USER` or `LOGNAME`. Test from the command line with `sudo vinoauthface-auth --verify <username>`.

## Lock-screen unlock is slow on the NPU backend

The OpenVINO compile cache in `/var/cache/face-auth` is empty or invalidated after a driver update. Rebuild it as root:

```bash
sudo vinoauthface-auth --warm-cache
```

## "reports pixel format ... expected GREY, YUYV or Y16"

`device` points to an RGB webcam or metadata node. Unset `device` in `/etc/face-auth.toml` to use auto-detection, or check `vinoauthface-camera-diag list`.

## "no IR camera found"

Auto-detection found no IR or greyscale capture node (it never falls back to `/dev/video0`). Check `vinoauthface-camera-diag list` or set `device` in `/etc/face-auth.toml`.

## "camera identity mismatch"

Camera pinning is enabled and `device` points to a different USB port or V4L2 index. Re-run `sudo vinoauthface-pin-camera` if you moved or replaced the camera.

## "no face detected" every time

Most IR cameras strobe their illuminator; vinoAuthFace captures frames in pairs and keeps the brighter frame. If every frame is dark (`cargo run --example frame-stats`), the IR illuminator is not firing at the hardware or driver level.

## Lock screen asks for the password, sudo works

Lock screens run `vinoauthface-auth` as your user via its set-group-ID `face-auth` bit:

- Check `ls -l /usr/local/bin/vinoauthface-auth` shows `-rwxr-sr-x root face-auth` (re-run `deploy.sh` if missing).
- Ensure `/usr/local/bin` is not mounted `nosuid`.
- Verify your lock screen's PAM service is configured ([pam.md](pam.md)).

## The lock screen unlocks right after I lock it

If you are still facing the camera when locking, raise `guards.start_delay_ms` in `/etc/face-auth.toml` (see [#21](https://github.com/karanshukla/vinoAuthFace/issues/21)).

## Face auth never runs over SSH, or with the lid closed

- **SSH:** Scans are skipped when `sshd`, Dropbear, `mosh-server` or `tailscaled` is in the process ancestry (`guards.abort_if_ssh = true`). `sudo`, `su` and polkit also skip them, even at the desk, while your account is logged in remotely: `loginctl list-sessions`, then `loginctl show-session ID -p Remote`. A `tmux` or `screen` started over SSH keeps its session open until it exits.
- **Closed lid:** When `guards.abort_if_lid_closed = true` (off by default), built-in cameras are skipped while the lid is shut. Leave it off if an external USB hub hides its removable port flag.

## The lock screen waits before scanning

Screen lockers start PAM immediately on lock, so `guards.start_delay_ms` (default `2000` ms) delays the first scan once per lock session. `sudo`, polkit, and login prompts are not delayed unless `guards.start_delay_scope = "all"`.

## sudo says the face matched and waits for Enter

`guards.require_confirmation_elevation = true` asks you to press Enter on the terminal after a face match for `sudo` or `su` so a background `sudo` can't silently use your face while you sit at your desk. Non-interactive `sudo` calls without a TTY fall back to your password.

## Face auth stopped being tried after a few failures

Repeated failed matches where a face was detected trigger an exponential cooldown (`lockout.*` in `/etc/face-auth.toml`), falling straight through to your password until a successful match resets the counter.

## My threshold change did nothing

`~/.config/face-auth.toml` can only tighten thresholds. Lower `threshold` in `/etc/face-auth.toml` as root.
