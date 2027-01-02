<p align="center"><img src="crates/face-auth-tray/data/vinoauthface.svg" width="96" height="96" alt="vinoAuthFace logo"></p>

<h1 align="center">vinoAuthFace</h1>

<p align="center">Windows Hello-style face unlock for Linux.</p>

<p align="center"><img src="docs/assets/demo.svg" width="800" alt="In a terminal, sudo whoami prints Looking for your face, the infrared light by the webcam comes on, and the command runs as root with no password. Then the lock screen opens the same way."></p>

Look at your laptop and `sudo` runs. vinoAuthFace uses your infrared camera to unlock `sudo`, the lock screen and admin prompts, even in the dark. Your password still works everywhere.

## What it does

- **Unlocks `sudo`, your lock screen and your apps.** That covers polkit prompts, Bitwarden, and the GNOME, KDE, COSMIC, Sway and Hyprland lock screens ([full list](docs/pam.md)).
- **Runs on your Intel NPU.** With OpenVINO installed, a ResNet50 face model encodes a frame in about 4 ms. Without an NPU it uses the GPU or CPU.
- **Works on immutable distros.** It installs under `/usr/local`, so it survives OS updates on Bazzite, Bluefin, Silverblue and Kinoite.
- **Has no background service.** It starts when something asks for your password and exits when it's done. The tray icon is optional.
- **Keeps your face on your machine.** It stores numeric templates, not photos, in a root-owned folder. You can also [encrypt them with your TPM](docs/security.md#templates-at-rest-tpm-sealing).
- **Comes with a settings window**, guided enrolment, and `vinoauthface doctor` to check your setup.

## How well it tells people apart

On 3,940 near-infrared photos of 197 people, at the default settings:

| | NPU model (`r50`) | CPU model (`mbf`) | Microsoft's bar for Windows Hello |
|---|---|---|---|
| Strangers accepted | **0 of 7.7 million pairs** | 4 of 7.7 million pairs | under 1 in 100,000 |
| Right person accepted | **99.1%** | 95.8% | over 95% |

These compare single images from a public dataset, and aren't a Windows Hello certification. [How it was measured](docs/security.md#match-accuracy-against-strangers).

Ordinary photos of you don't get in either:

- **Phone screens:** the infrared camera found no face in 100 attempts.
- **Printed photos:** in a test with one person, a colour print held up to the camera scored 0.18 to 0.29 and their live face 0.70 to 0.83. Unlocking needs 0.6.
- **Still images:** a match also needs movement, so a photo held still fails whatever it scores.

It also backs off after failed matches, skips remote sessions, and checks that the camera is the model you enrolled with. You can pin it to one USB port too. Read the [security model](docs/security.md) for the rest.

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
- An x86_64 machine. An NPU is optional.

## Limits

Face unlock is there for convenience, and your password is still the security boundary. Like other infrared cameras without a depth sensor, it isn't built to stop a realistic 3D mask or a print made from an infrared capture of your face. [More on what's covered](docs/security.md#presentation-attacks-something-held-up-to-the-real-camera).

## Docs

[Installing](docs/install.md) · [Configuration](docs/configuration.md) · [Where it works](docs/pam.md) · [Hardware](docs/hardware.md) · [Troubleshooting](docs/troubleshooting.md) · [Tray icon](docs/tray.md) · [Settings window](docs/settings.md) · [Security model](docs/security.md) · [Architecture](docs/architecture.md) · [Packages](docs/packaging.md) · [Releasing](docs/releasing.md) · [Comment style](docs/comment-style.md)

[Contributing](CONTRIBUTING.md) · [Report a vulnerability](SECURITY.md) · [Changelog](CHANGELOG.md)

## License

The code is MIT. The face models it downloads (`det_500m.onnx`, `w600k_mbf.onnx`, `w600k_r50.onnx`) are InsightFace's, and they are for **non-commercial research use only** ([details](docs/architecture.md#models)).

Based on [authFace](https://github.com/pfalkingham/authFace) by pfalkingham. See [what this fork adds](docs/architecture.md#relationship-to-upstream). Part of [vinoPilot](https://vinopilot.ca): Copilot+ PC features for Linux, running locally on an Intel NPU.
