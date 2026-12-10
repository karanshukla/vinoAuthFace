---
title: Home
layout: home
nav_order: 1
permalink: /
---

# vinoAuthFace

Windows Hello-style face unlock for Linux using PAM and an IR camera. Works on immutable distros (Bazzite, Bluefin, Fedora Silverblue, Fedora Kinoite) with no background daemon, systemd unit, or D-Bus service.

- Unlocks `sudo`, polkit prompts, and GNOME, KDE, COSMIC, Sway, and Hyprland lock screens
- Ships as a static musl binary under `/usr/local`, `/etc`, and `/var/lib`
- Supports an optional OpenVINO backend for Intel NPUs

> Face unlock is a convenience layer over your password, which always remains available as a fallback. Active near-IR cameras reject phone screens and ordinary printed photos; see [the security model](security.md).

## Start here

You need a Windows Hello-style IR camera supported by `uvcvideo`; [check your hardware](hardware.md) first, then install the latest release:

```bash
curl -fsSL https://github.com/karanshukla/vinoAuthFace/releases/latest/download/install.sh | sudo bash
```

To build from source instead:

```bash
git clone https://github.com/karanshukla/vinoAuthFace && cd vinoAuthFace
sudo ./deploy.sh
```

See [Installing](install.md) for installer options, NPU setup, building from source, and uninstalling, or the [GitHub README](https://github.com/karanshukla/vinoAuthFace#readme) for the quick-start walkthrough.

Fork of [authFace](https://github.com/pfalkingham/authFace); see [what this fork adds](architecture.md#relationship-to-upstream).
