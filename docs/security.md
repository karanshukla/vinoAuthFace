---
title: Security model
nav_order: 9
---

# Security model and limitations

vinoAuthFace is a convenience layer over your password, which always remains available as a fallback. To report a vulnerability, see [SECURITY.md](https://github.com/karanshukla/vinoAuthFace/blob/main/SECURITY.md).

## Trust model

- **Root-owned template store:** `/var/lib/face-auth` and per-user directories are `root:face-auth` (`2750`), and templates are `0640`. Enrolment requires `sudo`.
- **Set-group-ID `face-auth` instead of set-user-ID root:** Lock screens run PAM as your user, so `vinoauthface-auth` uses the `face-auth` group to read templates and write only `<user>/lockout/` (`2770`). A bug in `vinoauthface-auth` does not grant root access, and users cannot reset their own lockout state.
- **Environment scrubbing:** When real and effective UIDs or GIDs differ, `vinoauthface-auth` drops the caller's environment (keeping only `pam_exec` variables) and restricts non-root callers to authenticating themselves.
- **System-authoritative PAM config:** During PAM authentication, `/etc/face-auth.toml` is authoritative and `FACE_AUTH_*` env vars are ignored. `~/.config/face-auth.toml` can only tighten thresholds or pick a validated IR device. Root enrolment also ignores user configs and `FACE_AUTH_*` (including `sudo -E`). See [configuration.md](configuration.md).
- **Identity from `PAM_USER`:** `vinoauthface-auth` exits if `PAM_USER` is unset.
- **Remote session rejection:** Any non-loopback `PAM_RHOST` is rejected, and `guards.abort_if_ssh` (on by default) aborts if a remote shell server (`sshd`, Dropbear, `mosh-server`, Tailscale SSH) is an ancestor process. For `sudo`, `su` and polkit it also aborts while the account has any remote login session in logind, since a process can leave its login's process tree (a reattached `tmux`, a user service). A process that outlives its remote session is not caught, nor is a remote desktop that shares the local session. `guards.seat_check` doesn't help here: it compares accounts, and the remote login is the same account.
- **Constrained tray helper:** `vinoauthface-helper` runs via `pkexec` with fixed verbs and uses `PKEXEC_UID`. A face match can approve polkit prompts just like `sudo`; see [tray.md](tray.md#privileges).
- **Seat check (`guards.seat_check`, opt-in):** Requires the target user to own the active `seat0` session (or `seat0` to be at a login greeter). It stops another account's `sudo` from using your face, not a remote login to your own account. Disabled by default because it rejects `root` (breaking `sudo` `targetpw`/`rootpw`).

## Templates at rest (TPM sealing)

TPM sealing is off by default. Set `seal_embeddings = true` in `/etc/face-auth.toml` and re-enrol (or run `vinoauthface improve`) to encrypt templates via `systemd-creds` sealed to the machine's TPM (`host+tpm2`).

- **Why sealing matters:** Face embeddings are not one-way hashes; an attacker with your templates can reconstruct a recognizable likeness of your face via gradient descent.
- **Powered-off protection only:** Protects against offline disk theft, not a local root attacker while booted.
- **No PCR binding:** Keys survive firmware and OS updates without re-enrolment.
- **Account and model binding:** Credentials embed the username, UID, `machine-id`, and model tag; copying files across users or models fails decryption.
- **Hardware and SELinux:** Machines without a TPM warn and store unsealed templates. If a TPM is cleared, sealed templates fail closed until re-enrolled. Under SELinux, `vinoauthface-unseal` isolates `/dev/tpmrm0` and `credential.secret` access from greeters ([install.md](install.md#selinux)). Requires `systemd-creds --uid` (systemd 256+); greeters checking another user cannot unseal user-scoped credentials directly and fall back to password.

## Presentation attacks (something held up to the real camera)

- **Phone and monitor screens:** OLED and LCD displays emit almost no near-IR light, so screens produce no usable face signal. 100 attempts with a phone screen gave zero face detections.
- **Colour printed photos:** Colour inkjet ink reflects poorly under active near-IR illumination, so ordinary printed photos score below the match threshold. In a November 2026 check on a real IR camera (one person, `r50`), a colour inkjet print scored 0.18 to 0.29 and a live face 0.70 to 0.83, against a threshold of 0.6 ([#237](https://github.com/karanshukla/vinoAuthFace/pull/237)).
- **Motion liveness:** By default, a match requires facial motion within `liveness.window_ms` (default 1 second) across frames matching the enrolled face, preventing rigid photos or someone else's prior movement from passing. `liveness.grace_ms` (default 4 seconds) extends the scan once if a face matches while waiting for motion.
- **Hand-moved photo detection (opt-in):** Setting `liveness.residual_motion_threshold` requires non-rigid movement (like blinking or head turning) rather than uniform rigid motion. It is off by default because still users may not blink within a short scan.
- **Out of scope:** There is no depth sensing, so a realistic 3D mask or a hand-moved IR-printed capture remains out of scope (an industry-wide limitation of 2D IR systems; keep your password as the primary security boundary).

## Frame injection (a fake camera)

- **Camera binding (default on):** Enrolment records the camera's USB `VID:PID` in `<user>/cameras`. Auth rejects cameras with a different ID (`bind_camera = false` disables).
- **Physical USB port pinning (opt-in):** `pin-camera.sh` locks authentication to the camera's physical USB port path and V4L2 index in sysfs so a rogue USB device spoofing `VID:PID` cannot substitute. See [install.md](install.md#pinning-the-camera-recommended).
- **Checked on the open camera:** The binding and the pin are checked before the camera opens and again on the device that was opened, so swapping cameras in between doesn't help. A pin with only one of its two settings is refused.
- **Virtual device filtering:** Auto-detection and user configs ignore `v4l2loopback` nodes; only `/etc/face-auth.toml` can select one for testing.

## Other limitations

- **Lockout:** Exponential backoff throttles face scans without blocking password fallback. A scan counts as failed as soon as a face is detected and resets on a match. If the attempt can't be recorded (a full or read-only `/var`, a resource limit set by the caller), the scan stops and the password is asked.
- **Confirm with Enter (`guards.require_confirmation_elevation`, opt-in):** Stops a `sudo` you didn't notice from using your face. It doesn't stop malware running as you, which can give `sudo` a terminal of its own and press Enter there.
- **`sufficient` PAM ordering:** A match exits the auth stack immediately; on some layouts vinoAuthFace sits above `pam_nologin` or `pam_faillock`.
- **SELinux scope:** Covers `xdm_t` greeters; TTY `login` (`local_login_t`) and confined `sudo_t` are untested.
- **Integrity:** Model checksums are verified on install and by `vinoauthface doctor` (not re-hashed on every scan). Releases are verified against `SHA256SUMS`.

## Match accuracy against strangers

Both models were benchmarked in November 2026 on the [CBSR NIR Face](https://huggingface.co/datasets/EricJaebeom/CBSR-NIR-Face) dataset (197 people, 3,940 near-IR images). Every image went through the same pipeline as a live scan, then was compared with every other: 37,430 same-person pairs and 7,722,000 different-person pairs. At `threshold = 0.6`:

| | `mbf` | `r50` | Windows Hello requirement |
|---|---|---|---|
| Strangers accepted (FAR) | 4 pairs (1 in 1.9 million) | 0 of 7.7 million | under 1 in 100,000 |
| Same person accepted (TAR) | 95.8% | 99.1% | over 95% |

The last column is Microsoft's published [biometric requirement](https://learn.microsoft.com/en-us/windows-hardware/design/device-experiences/windows-hello-biometric-requirements), not a test of Windows Hello, and vinoAuthFace isn't certified against it. CBSR used a different camera from your laptop's. IDs 19 and 101 look like the same person, so they aren't counted as strangers.

The default `threshold = 0.6` sits between genuine user matches and impostor/2D-replay scores. `r50` provides a wider margin between genuine and stranger distributions than `mbf` (see [configuration.md](configuration.md#recognition-model-mbf-vs-r50)).

Note that live unlocks evaluate multiple frames per scan across multiple attempts before lockout, so per-unlock false-accept odds are higher than single-frame comparisons.

## Testing gaps

Automated CI tests use synthetic frames and `v4l2loopback` rather than physical hardware. Live IR liveness, `uvcvideo` USB port pinning, Intel NPU runtime behaviour, and real desktop lock screens are verified manually on hardware.
