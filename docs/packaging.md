---
title: Packages (deb, rpm)
nav_order: 12
---

# Packages (deb, rpm)

`release.yml` builds `.deb` and `.rpm` packages (CPU `tract` build) on every tag and publishes them with `SHA256SUMS`:

```bash
sudo apt install ./vinoauthface-x86_64.deb
sudo dnf install ./vinoauthface-x86_64.rpm
```

Add the `-tray` and `-settings` packages if needed (matching the same version). Unversioned filenames mean `releases/latest/download/<name>` always points to the latest release; [vinoPilot](https://github.com/karanshukla/vinoPilot) can also install and update them (`vinopilot install vinoauthface --via deb|rpm`). The OpenVINO NPU build remains `deploy.sh`-only.

| Package | Contents |
|---|---|
| `vinoauthface` | `vinoauthface-auth`, `vinoauthface`, `vinoauthface-setup`, `vinoauthface-fetch-models`, `/etc/face-auth.toml`, template store |
| `vinoauthface-tray` | Tray icon, `vinoauthface-helper`, polkit policy, desktop files, icons |
| `vinoauthface-settings` | Optional settings window |

## Install prefix

Packages build with `VINOAUTHFACE_PREFIX=/usr` (vs `/usr/local` for `deploy.sh`) via `crates/face-auth-core/build.rs` and rewrite script/policy/desktop paths accordingly.

## Post-install and removal

Package install only places files and does not touch `/etc/pam.d` or download models. Enable face unlock afterwards:

```bash
sudo vinoauthface-fetch-models
sudo vinoauthface enroll --user $USER
sudo vinoauthface-setup
```

For headless installs, `touch /etc/vinoauthface-auto-setup` (or set `VINOAUTHFACE_AUTO_SETUP=1`) beforehand to run model download and setup automatically. Removing the package strips added PAM lines, deletes downloaded models and cache, and unloads the SELinux module while keeping templates and `/etc/face-auth.toml`.

## Building and testing locally

```bash
packaging/build.sh [VERSION]      # outputs to packaging/dist/ (requires cargo, musl-tools, cmake, nfpm)
packaging/smoke-test.sh VERSION   # verifies packages (requires dpkg-deb / rpm)
```

Non-tag dev builds use version `0~dev`.
