<p align="center"><img src="docs/assets/banner.png" alt="vinoAuthFace: IR camera face unlock for Linux" width="100%"></p>

# vinoAuthFace

Windows Hello-style face unlock for Linux using PAM and an IR camera. Works on immutable distros (Bazzite, Bluefin, Fedora Silverblue, Fedora Kinoite) with no background daemon, systemd unit, or D-Bus service.

- Unlocks `sudo`, polkit prompts, and GNOME, KDE, COSMIC, Sway, and Hyprland lock screens
- Ships as a static musl binary installed under `/usr/local`, `/etc`, and `/var/lib`
- Supports an optional OpenVINO backend for Intel NPUs

Fork of [authFace](https://github.com/pfalkingham/authFace), adding motion liveness, failed-match lockout, camera pinning, a tray icon, a settings GUI, and OpenVINO support. See [what this fork adds](docs/architecture.md#relationship-to-upstream).

> Face unlock is a convenience layer over your password, which always remains available as a fallback. Active near-IR cameras reject phone screens and ordinary printed photos. See [docs/security.md](docs/security.md) for the threat model.

## Quick start

You need a Windows Hello-style IR camera supported by `uvcvideo` (check [docs/hardware.md](docs/hardware.md) if unsure).

```bash
# 1. Install the latest release
curl -fsSL https://github.com/karanshukla/vinoAuthFace/releases/latest/download/install.sh | sudo bash

# 2. Enrol your face
sudo vinoauthface enroll --user $USER

# 3. Test authentication
sudo -k && sudo true

# 4. Pin the camera to its USB port (enroll prints the exact device)
sudo vinoauthface-pin-camera /dev/videoN
```

Pass installer flags after `bash -s --`, for example `--no-settings` to skip the settings GUI or `--no-tray` to skip both it and the tray icon. If [ovfetch](https://github.com/karanshukla/ovfetch) or OpenVINO is installed, the installer picks the OpenVINO NPU build automatically. To build from source, clone the repo and run `sudo ./deploy.sh`. See [docs/install.md](docs/install.md) for all options.

If your face does not match, the camera is unavailable, or lockout is active, PAM falls through to your password.

## Supported PAM services

| Where | PAM service |
|---|---|
| `sudo` | `sudo` |
| GNOME lock screen | `gdm-password` |
| KDE lock screen | `kde-fingerprint` (or `kde-smartcard`) |
| KDE login screen (opt-in: [off, both, or face](docs/pam.md#login-screen)) | `plasmalogin-fingerprint`, `plasmalogin`, or `sddm` |
| COSMIC lock screen and greeter | `cosmic-greeter` |
| swaylock | `swaylock` |
| hyprlock | `hyprlock` |
| polkit (`pkexec`, system settings, Bitwarden) | `polkit-1` |

See [docs/pam.md](docs/pam.md) for desktop-specific behaviour.

## Uninstall

```bash
sudo vinoauthface-uninstall           # keeps your face templates
sudo vinoauthface-uninstall --purge   # also removes face templates and the face-auth group
```

## Documentation

- [Installing](docs/install.md) — release installer, `deploy.sh`, building from source, OpenVINO/NPU, SELinux
- [Configuration and enrolment](docs/configuration.md) — config layering, user overrides, `mbf` vs `r50`
- [PAM integration](docs/pam.md) — PAM services, KDE lock/login screens, polkit, Bitwarden, keyrings
- [Hardware and diagnostics](docs/hardware.md) — supported cameras and `vinoauthface-camera-diag`
- [Troubleshooting](docs/troubleshooting.md) — diagnostics, logs, common issues
- [Tray icon](docs/tray.md) — status indicator, quick actions, and menu settings
- [Settings window](docs/settings.md) — GUI for system/user configs, guided enrolment, and cleanup
- [Security model](docs/security.md) — trust model, TPM sealing, spoofing, camera pinning
- [Architecture](docs/architecture.md) — pipeline, models, layout, upstream differences
- [Packages](docs/packaging.md) — `.deb` and `.rpm` packages
- [Releasing](docs/releasing.md) — release tags and `scripts/release.sh`
- [Comment style](docs/comment-style.md) — code comment guidelines

See [CHANGELOG.md](CHANGELOG.md) for release history and [SECURITY.md](SECURITY.md) for reporting vulnerabilities.

## License

Source code is licensed under the MIT License.

The downloaded ONNX models (`det_500m.onnx`, `w600k_mbf.onnx`, `w600k_r50.onnx`) are InsightFace weights licensed for **non-commercial research use only**. See [docs/architecture.md](docs/architecture.md#models) for details.
