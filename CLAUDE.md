# CLAUDE.md

A Rust PAM module that unlocks Linux (sudo, lock screen, polkit) with an IR camera. Static musl binary, no
daemon, no systemd, no D-Bus, so it works on immutable distros with nothing layered.

User docs live in `docs/`, and README.md is only the pitch, the quick start and an index. When a change alters
user-visible behaviour, update the matching page. Read `docs/architecture.md` for the auth pipeline and crate map,
and `docs/security.md` for the threat model before changing anything on the authentication path.

## Commands

```bash
cargo test --workspace --locked
cargo test -p face-auth-core storage::tests::round_trips      # one test; nearly all live in face-auth-core
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo deny check
shellcheck -S warning *.sh scripts/*.sh                       # CI runs it on every script

# The CPU (tract) build: static musl
cargo build --release --locked --target x86_64-unknown-linux-musl -p face-auth -p face-enroll

# The OpenVINO/NPU build: host (glibc) target, never musl, because it dlopens OpenVINO at startup.
# It builds without OpenVINO installed. The rpath is how OpenVINO's own libraries are found in secure mode.
RUSTFLAGS="-C link-arg=-Wl,--disable-new-dtags,-rpath,/usr/local/lib/face-auth/openvino" \
cargo build --release --locked -p face-auth -p face-enroll \
  --features face-auth-core/npu,face-auth/npu,face-enroll/npu
```

Unit tests don't exercise a camera, PAM or an NPU. On real hardware:

- `sudo ./deploy.sh`, `sudo vinoauthface enroll --user $USER`, then `sudo -k && sudo true`.
- `sudo ./update.sh` is the quick loop for code changes: it rebuilds and swaps only the binaries. Models, config and
  PAM changes need `deploy.sh` again. Keep its install modes and paths in step with `deploy.sh`.
- `sudo vinoauthface-auth --verify $USER` tests a stored face outside PAM (`RUST_LOG=face_auth_core=debug` for scores).
- Without enrolling, `vinoauthface-camera-diag list` and `cargo run --release --example bench` use the real camera.

## Repo rules

- **rustfmt is deliberately not enforced.** Upstream isn't fmt-clean, and reformatting its files would make every
  resync conflict. Match the surrounding style by hand.
- **This is a fork of `pfalkingham/authFace`** (remote `upstream`), resynced by replaying fork features onto
  `upstream/main`. Extend upstream's structure instead of reshaping it, and keep fork-only behaviour in separate files
  or functions. Skip upstream's GTK GUI and GNOME extension; the tray replaces them. PRs go to this fork.
- Comments follow [docs/comment-style.md](docs/comment-style.md): extract, name, or pin a rule with a test pair first,
  then cite the test as ``(pinned by `tests::name`)``. The Doc Links job fails on a citation with no such `#[test]`.
- Every Actions `uses:` is pinned to a commit SHA with a version comment. A `deny.toml` advisory ignore needs a
  written reason beside it.
- `guard.yml` fails a non-owner PR that touches anything outside its prose allow-list. It runs from main's copy, so a
  change to it takes effect only once merged. Dependabot PRs always trip it and merge through the owner bypass.
- **tract (0.23) and openvino (0.11) move only as a deliberate port.** The plan types in `detector.rs` and
  `inference.rs` are built on tract's API, and Dependabot ignores both. `fix_empty_resize_scales` works around a tract
  0.21 bug with SCRFD's `Resize`; nobody has checked whether 0.23 still needs it, so check when tract moves.
- The V4L2 ioctl numbers and struct layouts in `capture.rs` are hardcoded for x86_64. aarch64 needs the `v4l` crate.
- `/tmp` is tmpfs on the development machines. Put venvs, model downloads, extracted archives and build output under
  `~/.cache/claude-scratch/<task>/`. An in-repo `target/` is already on disk.

## Security invariants

Breaking one of these can let the wrong face, or the wrong user, authenticate.

- **Identity comes from `PAM_USER` only**, resolved and validated through `user::lookup`, never from `USER`, `LOGNAME`
  or `id -un`. Remote `PAM_RHOST` sessions are refused. Exit 0 is a match; anything else is exit 1, and PAM falls
  through to the password. `--verify USER` is root only, and `--enrolled` answers for the caller's own uid only.
- **`load_for_auth` is not `load`.** The PAM path reads `/etc/face-auth.toml`, ignores the environment, and applies the
  user's file through `apply_user_overlay`, a whitelist that may only tighten thresholds, adjust timing within bounds or
  pick a validated IR device. Root enrolment uses `load_system()`, because `sudo -E` would let a user's file and
  environment pick what root writes templates for.
- **A new setting is system-only** unless a user choosing it can never weaken authentication. If you do add one to the
  overlay, add a test beside `user_overlay_cannot_redirect_lookups`.
- **`/var/lib/face-auth` is `root:face-auth` `2750` and never user-writable.** Whatever can write a template chooses
  whose face unlocks the account. State that the lock-screen path has to write goes under `<user>/lockout/`, the one
  group-writable directory; everything else stays group read-only.
- **The pkexec helper takes one verb, no flags, and the target user from `PKEXEC_UID`.** Keep ksni and zbus out of it.
  `write-config` is the only verb with caller-chosen content, and `config_write.rs` checks it: a new system key that
  picks what is compared, like `model_path`, needs a `trusted_path` check there. `delete-unused-models` and
  `clear-cache` take no path.
- **`vinoauthface-unseal` stays free of `face-auth-core`.** It unseals templates in its own SELinux domain, and an NPU
  build must never link OpenVINO into it.
- OpenVINO is loaded from fixed directories (`OPENVINO_SEARCH`), never from the environment. Entries in the copied
  `ovfetch-preload.txt` are re-rooted by file name (`npu_preload_entries`), so the list can't load anything outside its
  directory.
- Every entry point checks the camera pin first (`verify_pinned_camera`, or `verify_pinned_device` on a device already
  resolved) and opens the camera with `open_checked_camera`, which checks it again on the open descriptor. Read "Frame
  injection" in `docs/security.md` before touching any of these, `device_bus_path` or `device_capture_index`.

## Behaviour to keep

- **Liveness**: the first face frame only seeds a baseline and is never matched. `total` motion defeats a still photo;
  `local` motion defeats a photo moved by hand and is off by default, because a still face may not blink within one
  scan. Both are measured on a patch cut from the frame before CLAHE, so background motion and exposure don't count.
  `examples/motion-profile.rs` prints them for a clip.
- **Lockout** throttles the face factor only and never the password, and caps its sleep at `max_tarpit_ms`. A scan with no
  face in it isn't a failed attempt. The failure is counted when the first face is seen and reset by a match, so a scan
  that is killed still counts. Updates are load-modify-save under an exclusive `flock`; on `LockBusy` the scan declines
  instead of running uncounted, and any other failure to record it stops the scan with an error (the caller controls the
  resource limits the write runs under). Only the two authenticate paths check it, not enrolment.
- **Model tags**: `mbf` and `r50` embeddings are incompatible, so each store is tagged with its model and detector, and a
  mismatch refuses to authenticate. An unknown tag always passes. Keep it that way, or existing installs break on upgrade.
- **On-disk formats** are versioned little-endian, written as temp file, fsync, rename, directory fsync, with modes set
  explicitly. Loads bound every length before allocating and reject trailing bytes and non-finite values. A new per-user
  state file follows the same pattern; `cameras.rs` is the small example.
- **A config field is `Option<T>` plus an accessor with the default**, so old files keep working. A new key also needs a
  `Key` in the settings crate's `keys.rs` (a test fails without it) and a row in `window/pages.rs`. The settings window
  edits TOML line by line, so comments survive; don't rewrite the file.
- **Only a missing OpenVINO (`OpenVinoMissing`) falls back to tract.** Any other NPU or GPU failure retries on OpenVINO's
  CPU plugin and is logged. `config.backend()` and the compiled feature are independent.
- **A new detector format** is a `DetectorKind` variant, an `identify` case, and its preprocess and decode pair. Any five
  points in `scrfd::TEMPLATE` order align the same way.
- The settings window is glibc only and stays out of the musl builds, because winit and glow dlopen the desktop's libraries.
- After changing `icon.rs`, run `FACE_AUTH_BLESS_ICONS=1 cargo test -p face-auth-tray`.

## Scripts

- `deploy.sh` and `uninstall.sh` decide where files land and how PAM stanzas are patched, and CI runs both for real. When
  a default path or a required file changes, update both and `config/face-auth.toml.example`, not only the Rust defaults.
- `install.sh` keeps everything in `main`, called on the last line, so a truncated `curl | bash` can't run.
- `setup.sh` is installed as `vinoauthface-setup` and reads its neighbours, so anything it needs is also copied into
  `/usr/local/share/face-auth/`.
- Tell the two builds apart with `vinoauthface-auth --build` (`openvino` or `tract`), not `ldd`: the NPU build loads
  OpenVINO at run time.
- `FACE_AUTH_DEPLOY_RELEASE_BASE` is a test override for `deploy.sh` and `upgrade.sh`, not a config option.
- Release tags are consecutive integers (`v2`, `v3`), cut with `scripts/release.sh`.
