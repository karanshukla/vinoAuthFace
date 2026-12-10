---
title: PAM integration
nav_order: 4
---

# PAM integration

`deploy.sh` (via `setup.sh`) adds this line to supported PAM services:

```text
auth sufficient pam_exec.so quiet stdout /usr/local/bin/vinoauthface-auth
```

| Service | File | Covers |
|---|---|---|
| `sudo` | `/etc/pam.d/sudo` | `sudo` (including `sudo -i` and `sudo su -`) |
| `gdm-password` | `/etc/pam.d/gdm-password` | GNOME lock screen |
| `swaylock` | `/etc/pam.d/swaylock` | swaylock |
| `hyprlock` | `/etc/pam.d/hyprlock` | hyprlock |
| `polkit-1` | `/etc/pam.d/polkit-1` | polkit prompts |
| `kde-fingerprint` or `kde-smartcard` | `/etc/pam.d/kde-fingerprint` or `/etc/pam.d/kde-smartcard` | KDE lock screen (see [KDE](#kde)) |
| `cosmic-greeter` | `/etc/pam.d/cosmic-greeter` | COSMIC lock screen and greeter |

KDE login screen unlock is opt-in; see [Login screen](#login-screen).

### Insertion point and fallback

The `pam_exec` line goes immediately above the first authenticating `auth` rule (`pam_unix`, `pam_sss`, `pam_fprintd`, `pam_u2f`, or `include`/`substack`/`@include`). Gates above it (`pam_nologin`, `pam_faillock preauth`) still run first. If an included stack already invokes vinoAuthFace, `deploy.sh` skips patching to avoid double scans.

Because the flag is `sufficient`, a match (exit `0`) authenticates immediately; anything else falls through to your password.

### Scan status message

While scanning, `vinoauthface-auth` prints `Looking for your face...`:

- In a terminal (`sudo`), it writes directly to the TTY and clears the line when finished.
- In graphical prompts, `pam_exec` relays stdout as a PAM info message (stderr is redirected to `/dev/null` and errors go to `journalctl -t vinoauthface-auth`).

`su` and console `login` are not configured.

## KDE

KScreenLocker runs `kde-fingerprint` (and `kde-smartcard` on Plasma < 6.8) in the background alongside the password field once the lock screen wakes. `deploy.sh` places vinoAuthFace in whichever background slot is free (using `[success=done new_authtok_reqd=done default=die]` when dedicated so a miss does not disable the slot on Fedora, or `sufficient` when sharing `kde-fingerprint` with `pam_fprintd`). Re-run `sudo vinoauthface-setup` if you enable or disable fingerprint login.

- **No status text:** Plasma drops PAM info messages from background services.
- **Retry:** Submit an empty or wrong password to restart the lock-screen PAM services.

## Login screen

KDE login screen unlock (`plasmalogin` or `sddm`) is `off` by default:

| Mode | PAM configuration | Behaviour |
|---|---|---|
| `off` | None | Password only |
| `both` | `required` below password stack with `--pass-if-unavailable` | Password and face both required; if models cannot load at all, password alone logs in |
| `face` | `sufficient` above password in `plasmalogin-fingerprint` (or `plasmalogin` / `sddm`) | Face match logs in; otherwise falls back to password |

Set the mode via:

- `sudo vinoauthface-setup --login=off|both|face` (or `--login=` on `install.sh` / `deploy.sh`)
- The tray icon's **Login screen** menu
- `sudo /usr/local/share/face-auth/login-mode.sh off|both|face` (`status` prints the current mode)

Re-deploying or upgrading preserves your current mode.

### Greeter caveats

- **Hands-free vs Enter:** Only `plasmalogin-fingerprint` scans hands-free alongside the password field; `plasmalogin` and `sddm` require selecting your user and pressing Enter with an empty password in `face` mode.
- **Recovery in `both` mode:** A covered camera, closed lid, or active lockout blocks graphical login in `both` mode. Switch to a VT (`Ctrl+Alt+F3`), log in, and run `sudo /usr/local/share/face-auth/login-mode.sh off`.
- **GDM and COSMIC:** Not managed by `--login` because `gdm-password` and `cosmic-greeter` also serve their lock screens.
- **SELinux and sealed templates:** Greeters unseal via `vinoauthface-unseal` in its own SELinux domain (`install.md#selinux`).
- **Older Plasma (`< 6.7`):** Early versions counted biometric lock-screen failures against `pam_faillock`; upgrade Plasma if you hit this.

## hyprlock

`hyprlock` starts PAM immediately on lock and runs as your user via `vinoauthface-auth`'s set-group-ID `face-auth` bit. Custom `auth:pam:module` services must be patched manually.

## COSMIC

`cosmic-greeter` displays one PAM prompt at a time, hiding the password field while scanning and showing no status text.

## Vendor-only services and NixOS

When a supported service only exists in `/usr/lib/pam.d` (such as on openSUSE or image-based distros), `deploy.sh` copies it to `/etc/pam.d` before patching, and `uninstall.sh` removes that copy.

On NixOS, `vinoauthface-setup` skips `/etc/pam.d` edits; configure `pam_exec` via `security.pam.services.<name>` in `configuration.nix` instead.

## polkit and Bitwarden

Patching `polkit-1` enables face unlock for polkit `auth_self` prompts (`pkexec`, system settings, Bitwarden) for the calling user. If a Bitwarden client is detected, `deploy.sh` installs Bitwarden's polkit action so you can enable **Settings → Unlock with system authentication** in Bitwarden.

## Keyrings

Because face login does not supply your password to PAM, secret stores (`pam_kwallet5`, `pam_oo7`, `pam_gnome_keyring`) stay locked after a face login until an app prompts for your password once. Lock-screen unlocks keep the keyring open. (`pam_exec` cannot populate `PAM_AUTHTOK`.)
