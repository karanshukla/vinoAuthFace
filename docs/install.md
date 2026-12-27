---
title: Installing
nav_order: 2
---

# Installing

Install vinoAuthFace from a prebuilt release or a source checkout. Both run `deploy.sh` to set up binaries, models, configuration, and PAM hooks:

```bash
# Latest release (checksum-verified prebuilt binaries)
curl -fsSL https://github.com/karanshukla/vinoAuthFace/releases/latest/download/install.sh | sudo bash

# Or from a git checkout
sudo ./deploy.sh
```

## Release installer options

`install.sh` downloads `vinoauthface-source.tar.gz` and `SHA256SUMS` from GitHub, verifies the checksum, and runs `deploy.sh --prebuilt`. Pass flags after `bash -s --`:

| Option | Effect |
|---|---|
| `vN` | Install release `vN` instead of the latest release |
| `--no-gui` | Install only the `vinoauthface` command, and remove the tray icon and settings window if they're there |
| `--gui` | Add both to an install that left them out |
| `--no-settings` | Skip or remove the [settings window](settings.md) |
| `--with-settings` | Add the settings window to an install that left it out |
| `--no-tray` | Skip the [tray icon](tray.md) and the settings window, which needs it |
| `--login=off\|both\|face` | Configure KDE [login screen](pam.md#login-screen) mode |
| `-h`, `--help` | List the options and exit, without root or a download (`deploy.sh` takes it too) |

Re-running the installer keeps your existing config, face templates, and PAM settings.

### Installed helper commands

Every install adds four commands to `/usr/local/bin`:

| Command | Purpose |
|---|---|
| `vinoauthface-upgrade` | Upgrade, switch releases ([Updating](#updating)) or uninstall |
| `vinoauthface-setup` | Re-apply PAM hooks, login-screen mode, Bitwarden policy, and SELinux rules |
| `vinoauthface-pin-camera` | Pin the IR camera by physical USB port ([Pinning the camera](#pinning-the-camera-recommended)) |
| `vinoauthface-uninstall` | Remove vinoAuthFace ([Uninstalling](#uninstalling)) |

## Requirements

- Windows Hello-style IR camera supported by `uvcvideo` (see [hardware.md](hardware.md))
- PAM with `pam_exec.so`
- `curl` and `unzip` (checked by `deploy.sh`)
- `policycoreutils` and `checkpolicy` on SELinux systems (preinstalled on standard Fedora; see [SELinux](#selinux) for Atomic variants)

## Distros

`deploy.sh` inspects `/etc/pam.d`, `/usr/lib/pam.d`, `authselect`, and SELinux state rather than matching distro names:

- **Fedora / Fedora Atomic (Silverblue, Kinoite, Bazzite):** Primary target. `/usr/local` maps to `/var/usrlocal` on Atomic variants so installs survive updates.
- **Debian / Ubuntu / Mint:** Supported via `@include common-auth`.
- **Arch / CachyOS / EndeavourOS:** Supported via `include system-auth`.
- **openSUSE (Tumbleweed, Leap, Aeon, MicroOS):** Copies vendor PAM files from `/usr/lib/pam.d` to `/etc/pam.d`.
- **SteamOS:** Unsupported (Steam Deck has no IR camera, and OS updates wipe `/etc`).

## What deploy.sh does

`deploy.sh` installs files and runs `setup.sh` (also installed as `vinoauthface-setup`). Run `sudo vinoauthface-setup` if an OS or `authselect` update resets `/etc/pam.d`.

### Binary selection

1. `--prebuilt` passed: downloads the release's binaries archive and installs from it (OpenVINO build if OpenVINO is detected, static musl CPU build otherwise). Needs `xz`.
2. OpenVINO + Cargo available: builds the OpenVINO backend from source.
3. OpenVINO available without Cargo: downloads the prebuilt OpenVINO release binaries.
4. Existing binaries in `target/`: reuses them unless source files are newer (set `FACE_AUTH_FORCE_BUILD=1` to rebuild).
5. Cargo available: builds static musl CPU binaries from source.
6. Fallback: downloads release binaries.

### Installed files and system hooks

- **Binaries:** Installs `vinoauthface-auth` (set-group-ID `face-auth`), `vinoauthface`, and bash/zsh/fish completions under `/usr/local/share`.
- **Models:** Downloads `det_500m.onnx` and `w600k_r50.onnx` (OpenVINO) or `w600k_mbf.onnx` (CPU) into `/usr/local/share/face-auth/` and verifies `config/models.sha256`.
- **Config:** Creates `/etc/face-auth.toml` if missing, or appends new commented defaults on re-deploy.
- **Tray:** Installs `vinoauthface-tray`, `vinoauthface-helper`, polkit policy, and desktop entries unless `--no-tray` is passed.
- **NPU cache:** Clears `/var/cache/face-auth` and runs `vinoauthface-auth --warm-cache` on OpenVINO builds.
- **Storage:** Secures `/var/lib/face-auth` as `root:face-auth` (`2750`), templates `0640`, and `lockout/` `2770`.
- **System integration (`setup.sh`):** Patches PAM services (saving `.face-auth.bak` backups), applies `--login` mode, installs Bitwarden's polkit policy if a Bitwarden client is found, and loads the SELinux module.

## Building from source

### Core (static musl)

Install `musl-gcc` (`sudo dnf install gcc musl-gcc`, `sudo apt install musl-tools`, or `sudo pacman -S --needed musl`) and Rust via `rustup`:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
rustup target add x86_64-unknown-linux-musl

git clone https://github.com/karanshukla/vinoAuthFace.git
cd vinoAuthFace
cargo build --release --locked --target x86_64-unknown-linux-musl -p face-auth -p face-enroll
sudo ./deploy.sh
```

`deploy.sh` runs Cargo as the invoking user so `target/` stays user-owned.

### OpenVINO / NPU backend

The `npu` feature uses OpenVINO (linked against glibc, loading OpenVINO dynamically at runtime) to run inference on an Intel NPU, GPU, or CPU. When `deploy.sh` or `install.sh` detects OpenVINO, it selects the NPU build and sets `backend = "openvino"` in `/etc/face-auth.toml`. Pick the device with `npu_device = "auto" | "NPU" | "GPU" | "CPU"`; `auto`, the default, tries the NPU, then the GPU, then the CPU.

If a model fails to compile on the NPU, scans fall back to the GPU, then the CPU. If the one you picked fails, or `auto` can't use an NPU the machine has, a warning goes to `journalctl -t vinoauthface-auth`. If OpenVINO cannot be loaded at runtime, inference falls back to `tract`. Run `vinoauthface-auth --openvino-devices` to list devices OpenVINO sees.

#### Using ovfetch (recommended)

Install [ovfetch](https://github.com/karanshukla/ovfetch) (`cargo install ovfetch --locked` or from its GitHub releases). `deploy.sh` uses `ovfetch install --openvino-only` to stage and verify a runtime compatible with your NPU driver into `/usr/local/lib/face-auth/openvino`.

If your NPU driver lacks a compiler library, `deploy.sh` also runs `ovfetch npu install` and mirrors the prefix to `/usr/local/lib/face-auth/npu` so PAM callers can read it without accessing your home directory. Run `ovfetch detect` to inspect your NPU driver status.

If `ovfetch` is absent, `deploy.sh` checks existing `/usr/local/lib/face-auth/openvino`, system packages (`libopenvino_c.so*`), and `/opt/intel` or `~/.local/opt` OpenVINO archives.

### Container build

```bash
podman run --rm -v "$PWD":/src:Z -w /src docker.io/library/rust:alpine \
  sh -c 'apk add --no-cache musl-dev && \
         cargo build --release --locked --target x86_64-unknown-linux-musl \
           -p face-auth -p face-enroll'
sudo ./deploy.sh
```

### Immutable distros via distrobox

```bash
distrobox create --image registry.fedoraproject.org/fedora:latest --name authface-dev
distrobox enter authface-dev
sudo dnf install -y gcc musl-gcc cmake
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --target x86_64-unknown-linux-musl
source "$HOME/.cargo/env"
cd ~/Projects/vinoAuthFace
cargo build --release --locked --target x86_64-unknown-linux-musl -p face-auth -p face-enroll
exit
sudo ./deploy.sh
```

## Pinning the camera (recommended)

```bash
sudo vinoauthface-pin-camera /dev/videoN   # or ./pin-camera.sh
```

Run this once enrolment and a test unlock work (`vinoauthface enroll` prints the exact command). Without `/dev/videoN` it pins the configured `device`, or, if that is unset, the IR camera a scan would auto-detect (`vinoauthface-auth --device` prints it). It creates a `/dev/face-auth-ir` udev symlink and records the camera's physical USB bus path and V4L2 index in `/etc/face-auth.toml`. Re-run if you move or replace the camera. See [security.md](security.md#frame-injection-a-fake-camera).

## SELinux

Display manager greeters run in SELinux's confined `xdm_t` domain. `deploy.sh` compiles and loads `selinux/face-auth.te` and `selinux/face-auth.fc` to grant `xdm_t` access to the camera, NPU (`/dev/accel/*`), template store, lockout state, and NPU cache.

When `seal_embeddings = true`, greeters run `/usr/local/libexec/vinoauthface-unseal`, which transitions into `face_auth_unseal_t` so `xdm_t` never accesses `/dev/tpmrm0` or systemd's host key directly.

If SELinux build tools were missing during install:

```bash
sudo dnf install -y policycoreutils checkpolicy
sudo checkmodule -M -m -o face_auth.mod selinux/face-auth.te
grep -q '^/dev/accel/accel.*accelerator_device_t' /etc/selinux/targeted/contexts/files/file_contexts \
  && grep -v '^/dev/accel/' selinux/face-auth.fc > face_auth.fc || cp selinux/face-auth.fc face_auth.fc
sudo semodule_package -o face_auth.pp -m face_auth.mod -f face_auth.fc
sudo semodule -i face_auth.pp
sudo restorecon -R /dev/accel /var/lib/face-auth /var/cache/face-auth /usr/local/lib/face-auth
```

On Fedora Atomic, layer `checkpolicy`, reboot, and run `sudo vinoauthface-setup`:

```bash
sudo rpm-ostree install checkpolicy
systemctl reboot
```

Remove the module with `sudo semodule -r face_auth`.

## Updating

Set `update_check = true` in `/etc/face-auth.toml`, or turn on **Remind me about updates** in Settings, and the tray icon checks GitHub Releases once a day and `vinoauthface doctor` checks when you run it. It's off by default. Nothing installs by itself, and a build from source is never offered a release.

```bash
sudo vinoauthface-upgrade          # latest release (alias: vinoauthface-update)
sudo vinoauthface-upgrade vN       # switch to release vN
sudo vinoauthface-upgrade --force  # reinstall current release
sudo vinoauthface-upgrade --no-gui # remove the tray and settings window (--gui adds them)
vinoauthface-upgrade --help        # list the options
```

`vinoauthface-upgrade` preserves config, templates, PAM hooks, `--no-tray`, and whether the settings window is installed. From a source checkout, run `git pull && sudo ./deploy.sh`.

### Updating after a code change

```bash
sudo ./update.sh            # rebuild and replace changed binaries only
sudo ./update.sh --no-tray  # skip rebuilding the tray
```

Use `deploy.sh` instead if you changed models, config defaults, PAM hooks, or SELinux policy.

## Uninstalling

```bash
sudo vinoauthface-upgrade --uninstall           # keeps face templates
sudo vinoauthface-upgrade --uninstall --purge   # also removes templates and the face-auth group
```

`sudo vinoauthface-uninstall`, and `sudo ./uninstall.sh` in a source checkout, run the same script. It strips added PAM lines while preserving other edits made to your PAM files.
