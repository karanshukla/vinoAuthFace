# Security

vinoAuthFace runs inside PAM as `sufficient`, bypassing the password prompt on a match. Report vulnerabilities through [GitHub private vulnerability reporting](https://github.com/karanshukla/vinoAuthFace/security/advisories/new) rather than public issues. If an issue also affects [upstream authFace](https://github.com/pfalkingham/authFace), note that so disclosure can be coordinated.

## Threat model

| Threat | Defence |
|---|---|
| Local user plants or swaps a template | `/var/lib/face-auth` and user directories are `root:face-auth` (`2750`), templates are `0640`, and enrolment requires root. Only `<user>/lockout/` (`2770`) is group-writable. Only `vinoauthface-auth` holds set-group-ID `face-auth`. |
| Local user weakens matching via config or env | During PAM auth, `vinoauthface-auth` treats `/etc/face-auth.toml` as authoritative and ignores `FACE_AUTH_*`. `~/.config/face-auth.toml` can only tighten thresholds or pick a validated IR device. |
| Wrong account's template used | Target identity comes exclusively from `PAM_USER`, resolved via NSS and validated before path use. |
| Remote session triggers local camera | Non-loopback `PAM_RHOST` values are rejected, and scans abort if `sshd` is in the process ancestry (`guards.abort_if_ssh`). Enabling `guards.seat_check` also restricts prompts to the active `seat0` user. |
| Photo or screen held up to camera | Active near-IR cameras reject OLED and LCD screens. Motion liveness rejects rigidly held images. |
| Spoofed USB device injects frames | `pin-camera.sh` pins the physical USB port and V4L2 index; `vinoauthface-auth` re-verifies this from sysfs on each run. Auto-detection ignores `v4l2loopback` nodes. |
| Brute-force retry loop | Repeated failed matches trigger an exponential lockout stored under the root-owned template directory. |
| Malformed template or V4L2 data | Lengths read from disk or V4L2 are bounds-checked; non-finite floats and trailing bytes are rejected. |
| Tampered model or release binary | Models are verified against pinned SHA-256 checksums on install and by `vinoauthface doctor`. Release bundles are verified against `SHA256SUMS`. |
| Untrusted PR or dependency changes | Non-owner PRs outside docs/prose fail the `guard` workflow. `cargo-deny` restricts crates to crates.io, `Cargo.lock` is enforced, and CI actions are pinned to commit SHAs. |

## Out of scope

- **Hand-moved IR-visible prints and 3D masks:** There is no depth sensing, so a realistic 3D mask or a moved IR-reflective print can pass. Keep your password as the primary security boundary.
- **Local root attackers:** Root can modify templates, configuration, and installed binaries.
- **Physical presence without intent:** A match proves you are in front of the camera, not intent (see `guards.require_confirmation_elevation` in `config/face-auth.toml.example`).
- **Compromised maintainer keys:** Repository rulesets slow down unauthorized changes but cannot prevent a compromised maintainer key from signing releases.
