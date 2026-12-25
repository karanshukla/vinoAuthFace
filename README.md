<p align="center"><img src="crates/face-auth-tray/data/vinoauthface.svg" width="96" height="96" alt="vinoAuthFace logo"></p>

<h1 align="center">vinoAuthFace</h1>

<p align="center">Windows Hello-style face unlock for Linux.</p>

<p align="center"><img src="docs/assets/demo.svg" width="800" alt="In a terminal, sudo whoami prints Looking for your face, the infrared light by the webcam comes on, and the command runs as root with no password. Then the lock screen opens the same way."></p>

Look at your laptop and `sudo` runs. vinoAuthFace uses your infrared camera to unlock `sudo`, the lock screen and admin prompts. If it doesn't recognise you, you type your password like before.

Based on [authFace](https://github.com/pfalkingham/authFace) by pfalkingham. See [what this fork adds](docs/architecture.md#relationship-to-upstream).

## What it does

- Unlocks `sudo`, polkit prompts, and the GNOME, KDE, COSMIC, Sway and Hyprland lock screens ([full list](docs/pam.md)).
- Checks for movement, so a still photo doesn't pass.
- Backs off after failed matches, and can be locked to one physical camera.
- Works on immutable distros: Bazzite, Bluefin, Silverblue and Kinoite.
- Runs only when something asks for your password. There is no background service, only an optional tray icon.
- Uses your Intel NPU if OpenVINO is installed, and the CPU if not.

> [!IMPORTANT]
> This is a convenience on top of your password, not a replacement for it. Phone screens and ordinary printed photos don't work on an infrared camera, but a realistic 3D mask, or a photo printed for infrared and moved by hand, might. Read the [security model](docs/security.md) before you rely on it.

## Install

```bash
# 1. Install
curl -fsSL https://github.com/karanshukla/vinoAuthFace/releases/latest/download/install.sh | sudo bash

# 2. Enrol your face
sudo vinoauthface enroll --user $USER

# 3. Try it
sudo -k && sudo true

# 4. Lock it to your camera (enroll prints the device)
sudo vinoauthface-pin-camera /dev/videoN
```

You get a settings window and a tray icon too. For the `vinoauthface` command without them, use `sudo bash -s -- --no-gui`. To build from source, clone the repo and run `sudo ./deploy.sh`. [Installing](docs/install.md) has every option.

| To | Run |
|---|---|
| Upgrade | `sudo vinoauthface-upgrade` |
| Add or drop the window and tray later | `sudo vinoauthface-upgrade --gui` or `--no-gui` |
| Uninstall | `sudo vinoauthface-upgrade --uninstall` (add `--purge` to delete your face data too) |

## Requirements

- A Windows Hello-style infrared camera that works with `uvcvideo`. A normal webcam won't do. [Check yours](docs/hardware.md).

## Docs

[Installing](docs/install.md) · [Configuration](docs/configuration.md) · [Where it works](docs/pam.md) · [Hardware](docs/hardware.md) · [Troubleshooting](docs/troubleshooting.md) · [Tray icon](docs/tray.md) · [Settings window](docs/settings.md) · [Security model](docs/security.md) · [Architecture](docs/architecture.md) · [Packages](docs/packaging.md) · [Releasing](docs/releasing.md) · [Comment style](docs/comment-style.md)

[Contributing](CONTRIBUTING.md) · [Report a vulnerability](SECURITY.md) · [Changelog](CHANGELOG.md)

## License

The code is MIT. The face models it downloads (`det_500m.onnx`, `w600k_mbf.onnx`, `w600k_r50.onnx`) are InsightFace's, and they are for **non-commercial research use only** ([details](docs/architecture.md#models)). Part of [vinoPilot](https://vinopilot.ca): Copilot+ PC features for Linux, running locally on an Intel NPU.
