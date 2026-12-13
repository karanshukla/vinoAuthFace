# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

`authFace`: a Rust PAM authentication module that unlocks Linux (sudo, lock screen, polkit)
via an IR camera, Windows Hello-style. Static musl binary, no daemon, no systemd, no D-Bus.
Designed to work on immutable distros (Bazzite, Bluefin, Silverblue, Kinoite) with zero system
packages beyond what's already there. User docs live in `docs/`; README.md is only the pitch,
quick start and an index. Don't duplicate them here, and when a change alters user-visible
behaviour, update the matching page.

## Build & test commands

```bash
# Add the target once
rustup target add x86_64-unknown-linux-musl

# Build the two deployable binaries (static musl, CPU/tract backend)
cargo build --release --locked --target x86_64-unknown-linux-musl -p face-auth -p face-enroll

# OpenVINO/NPU backend. Host (glibc) target, never musl: it dlopens OpenVINO's
# .so files at startup (openvino's runtime-linking), so it builds without
# OpenVINO; running it needs the runtime, which deploy.sh provisions with
# ovfetch. The rpath is how OpenVINO's own libraries are found in secure mode.
RUSTFLAGS="-C link-arg=-Wl,--disable-new-dtags,-rpath,/usr/local/lib/face-auth/openvino" \
cargo build --release --locked -p face-auth -p face-enroll \
  --features face-auth-core/npu,face-auth/npu,face-enroll/npu

# Run all tests (workspace-wide; face-auth-core holds nearly all of them)
cargo test --workspace --locked

# Run a single test
cargo test -p face-auth-core storage::tests::round_trips

# What CI gates on, besides tests
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo deny check
```

### CI and repo rules

- `ci.yml` (every PR, and pushes to main): `test` (unit tests + a from-source musl build of all
  six binaries), `clippy` (`-D warnings`), `deny` (`deny.toml`: crates.io only, license
  allow-list, advisories), and `deploy-script`, which runs a real `sudo ./deploy.sh` /
  `./uninstall.sh` cycle through every build path, including the checksum-verified download via
  a `file://` override (`FACE_AUTH_DEPLOY_RELEASE_BASE`, deploy.sh and upgrade.sh only, not a
  config option). The same job runs `vinoauthface-upgrade` against a fake source bundle.
- `ci.yml` also runs `shellcheck -S warning` on every script (in `test`) and a `coverage` job:
  `cargo llvm-cov` over the workspace tests, lcov uploaded as an artifact, summary on the run
  page, failing under a line-coverage floor. Raise the floor as coverage grows.
- `release.yml` smoke-tests what it built (static, `--version` carries the tag, the PAM
  entry point's exit codes) before staging it, then publishes static musl binaries, the glibc
  settings window (built on ubuntu-22.04 for an old glibc), `install.sh` and
  `vinoauthface-source.tar.gz` (the tag's tree plus `VERSION`, what `install.sh` and `upgrade.sh`
  install from) on `v*` tags. Versions
  are consecutive (`v2`, `v3`), cut with `scripts/release.sh`; see `docs/releasing.md`.
- `ci.yml`'s `npu` job builds, lints and tests the `npu` feature against an OpenVINO that
  ovfetch provisions, then runs the ovfetch deploy path (compiling on OpenVINO's CPU plugin,
  since runners have no NPU). It isn't a required check. `release.yml` also ships the npu build
  (glibc, ubuntu-22.04, no OpenVINO at build time) as `*-openvino-x86_64-unknown-linux-gnu`, inside `vinoauthface-binaries-x86_64.tar.xz` with every other release binary.
- `guard.yml` fails any non-owner PR touching anything outside its prose allow-list (see SECURITY.md). It runs
  from main's copy via `pull_request_target`, so changes to it only take effect once merged.
- The `main` ruleset requires a PR plus `test`, `clippy`, `deny`, `deploy-script` and `guard`.
  Dependabot PRs always trip `guard` by design and merge through the owner bypass.
- Comments follow [docs/comment-style.md](docs/comment-style.md): a comment is the last resort
  (extract, name, or pin a rule with a named test pair first), and a rule's test is cited from
  the code as ``(pinned by `tests::name`)``. `crates/face-auth-core/tests/doc_links.rs` (CI job
  Doc Links, also part of `cargo test`) fails on a citation with no such `#[test]` in any crate.
- rustfmt is deliberately *not* enforced: upstream isn't fmt-clean, and reformatting its files
  would make every resync conflict. Match the surrounding style by hand.
- Every Actions `uses:` is pinned to a commit SHA with a version comment.
- A `deny.toml` advisory ignore needs a written reason next to it.
- tract 0.21 couldn't run SCRFD's `Resize` (sizes + empty scales) correctly; `detector.rs`'s
  `fix_empty_resize_scales` patches the graph. It is still applied on 0.23 and nobody has checked
  whether 0.23 still needs it. Re-check it if tract is ever moved.
- tract is on 0.23 (moved from 0.21 to drop the unmaintained `anymap2`, and the stuck `time` pin
  from #14) and openvino on 0.11. Dependabot ignores their minor/major bumps: moving either is a
  deliberate port. tract 0.22 changed the plan types `detector.rs`/`inference.rs` are built on.

To actually exercise a change end-to-end (not just unit tests), deploy and test on real
hardware: `sudo ./deploy.sh`, `sudo vinoauthface enroll --user $USER`, `sudo -k && sudo true`.
After that, `sudo ./update.sh` rebuilds and swaps only the binaries (same backend as installed),
which is the quick loop for code changes; anything touching models, config or PAM needs
`deploy.sh` again. Keep its install modes and paths in step with `deploy.sh`. Test a
stored face outside PAM with `sudo vinoauthface-auth --verify $USER` (add
`RUST_LOG=face_auth_core=debug` for scores). Without enrolling, `vinoauthface-camera-diag list` and
`cargo run --release --example bench` exercise capture, detection and encoding on the real
camera.

## Architecture

### Workspace layout

Seven crates. All the logic lives in `face-auth-core`; the rest are thin CLI/PAM/debug/tray/GUI shims:

- **`crates/face-auth-core`**: The library. Camera I/O, detection, inference, preprocessing,
  storage, verification, config, lockout. Everything below refers to files here unless noted.
- **`crates/face-auth`** (`src/main.rs`): The PAM binary. Identity comes from `PAM_USER` only
  (resolved and validated through `user::lookup`, never `USER`/`LOGNAME`/`id -un`), refuses
  remote `PAM_RHOST` sessions, loads config via `FaceAuthConfig::load_for_auth`, then calls
  `authenticate_scan`. Exit 0 = matched, exit 1 = anything else (PAM's `sufficient` line falls
  through to password). `vinoauthface-auth --verify USER` (root only) runs the same scan outside PAM;
  `vinoauthface-auth --enrolled` (tray status) answers for the caller's own user ID only.
  The crate also builds `vinoauthface-unseal` (`src/unseal.rs`, std only): `seal::unseal` runs it
  so sealed templates unseal in its own SELinux domain rather than the greeter's. Keep it free of
  `face-auth-core` so an npu build never links OpenVINO into it.
- **`crates/face-enroll`** (`src/main.rs`): The enrollment CLI (`clap`-based).
- **`crates/face-similarity-check`** (`src/main.rs`): Offline debug tool, not deployed by
  `deploy.sh`. Runs the same CLAHE → detect → crop → encode → cosine-similarity pipeline as a
  live auth attempt, but fed from image files (`image::open`, upscaled the same `*257` way
  `capture.rs` upscales raw camera bytes) instead of the IR camera, for gauging false-accept
  risk against photos of other people without needing a second person at the camera. Everything
  runs locally against the on-disk model/embeddings; only the printed similarity score is
  produced, nothing is transmitted anywhere. Templates are root-owned, so it needs sudo.
- **`crates/face-camera-diag`** (`src/main.rs`): Offline camera discovery/diagnostic tool, also
  not deployed by `deploy.sh`. `list` enumerates every `/dev/video*` node with driver/card name
  (`VIDIOC_QUERYCAP`), resolved USB VID:PID (walks up sysfs from `capture::device_bus_path`), and
  current pixel format/resolution (`VIDIOC_G_FMT` via `capture::query_format`), for figuring out
  which node is the IR sensor and what format it reports without reading through the
  docs. `dump` captures one frame from a given device and writes it as a 16-bit PGM for visual
  inspection. Purely read-only against devices it's just listing; `dump` takes the target device
  the same way live vinoauthface-auth would.
- **`crates/face-auth-tray`**: The tray icon (installed by default, `deploy.sh --no-tray` skips it, see `docs/tray.md`),
  which replaces upstream's GTK GUI. Two binaries: `vinoauthface-tray` (per-user, `ksni`
  StatusNotifierItem, never in the auth path; spots scans by `vinoauthface-auth` in `/proc`, reads
  enrolment via `vinoauthface-auth --enrolled`; `status.rs` is what it reads about the install,
  `main.rs` the start-up, and `app/` the rest: `tray.rs` the item and its messages, `menu.rs` the menu, `actions.rs` what a menu action runs and says (the decisions are pure functions with tests), `event_loop.rs`, `notifier.rs`) and `vinoauthface-helper`, the only thing its polkit policy
  lets pkexec run. The helper takes one verb (`enrol|retrain|enrol-guided|retrain-guided|upgrade|login-off|login-both|login-face|set-*|write-config|delete-unused-models|clear-cache`), no flags, and the
  target user from `PKEXEC_UID` only; keep it that way, and keep ksni/zbus out of it. `write-config` is
  the one verb with caller-chosen content (a new `/etc/face-auth.toml` on stdin, from the settings
  window); `face-auth-core/src/config_write.rs` checks it, and a new system-policy key that picks what
  is compared (like `model_path`) needs a `trusted_path` check there. `delete-unused-models` and `clear-cache` take no path:
  the helper works out what goes (`face-auth-core/src/model_files.rs`) and never leaves
  `/usr/local/share/face-auth` or `/var/cache/face-auth`. `data/` holds the
  policy, desktop files and the generated icon (`FACE_AUTH_BLESS_ICONS=1 cargo test -p
  face-auth-tray` after changing `icon.rs`).
- **`crates/face-auth-settings`**: `vinoauthface-settings`, the egui settings window on the shared
  vino-ui crate (vinoUserInterface, from crates.io), covering every key; see `docs/settings.md`.
  Host (glibc) only, never in the musl builds: winit and glow dlopen the desktop's libraries.
  `keys.rs` lists every `FaceAuthConfig` key (a test fails when one is missing); `keys/values.rs` spells
  values as TOML and `keys/lines.rs` edits the file line by line (never a TOML rewrite: comments stay); changes to `/etc` go through the helper's `write-config`. A new config key
  needs a `Key` there and a row in `window/pages.rs` (`window.rs` is the frame, `window/rows.rs`
  the kinds of row).

`face-auth-core/src/installed.rs` is the one copy of the installed helper paths, the
`vinoauthface-auth --enrolled` query and pkexec's cancelled exit codes that the tray and the
settings window share. Unit tests get scratch directories from `face-auth-core/src/test_support.rs`.

`with_ov_core` (inference.rs) first loads `libopenvino_c` itself (`load_openvino`: fixed
directories only, `OPENVINO_SEARCH`, never the environment; none found is `OpenVinoMissing`, the
one error the encoder and detector fall back to tract for; any other failure on the NPU/GPU
retries on OpenVINO's CPU plugin, `openvino_or_cpu`, and the PAM binary logs it), then preloads
`/usr/local/lib/face-auth/npu` before the first Core:
deploy.sh's root copy of the user's `ovfetch npu install` prefix (ovfetch 0.6.0), the compiler
Fedora's 1.32.0 driver rpm lacks. Absolute entries in its `ovfetch-preload.txt` are re-rooted to
that dir by file name (`npu_preload_entries`), so the list can't load anything outside it. The
dir exists only when `ovfetch detect` reported an `npu_prefix` on the last deploy and the device
is the NPU; deploy removes it otherwise. The linuxlab VM has no NPU, so this path only runs on the
laptop.

The `npu` Cargo feature (on `face-auth-core`, propagated through the other crates but the settings window) swaps
the inference backend from pure-Rust `tract-onnx` (CPU) to `openvino` (NPU/GPU/CPU via OpenVINO
runtime); see `#[cfg(feature = "npu")]` in `inference.rs` and `detector.rs`. Backend selection
at runtime is `config.backend()` (`"tract"` default or `"openvino"`) plus `config.npu_device()`
(`"NPU"`/`"GPU"`/`"CPU"`), independent of which one was compiled in.

### Auth/enroll pipeline (`lib.rs`)

`FaceAuth` owns a `FaceDetector` + `FaceEncoder` (both loaded once at construction, from
`config.model_path()`/`config.detector_model_path()`). `authenticate_scan` (the PAM path and
`vinoauthface-auth --verify`), `authenticate_once` (single-shot, no in-tree caller) and `enroll` /
`enroll_append` (`vinoauthface enroll`) all run the same per-frame pipeline:

```
capture (V4L2, GREY/YUYV/Y16, brighter of a frame pair) → assess_frame (mean + variance gates)
  → CLAHE (preprocess::histogram_equalize) → detect (SCRFD det_500m: box + 5 landmarks, `scrfd.rs`)
  → align to the ArcFace template (`face_input`; box crop +30% if the legacy slim detector has no
    landmarks) → normalize → encode (tract or OpenVINO, 512-d embedding)
  → cosine similarity vs stored embeddings
```

The detector is one of three formats, one module each, chosen by `DetectorKind::identify` from the
model's outputs (count, then names and shapes): the slim box-only one (`detector.rs`), SCRFD
(`scrfd.rs`) and a BlazeFace-style five-point detector (`blazeface.rs`, two passes, not shipped).
A new format is a variant, an `identify` case and its preprocess/decode pair in `FaceDetector::detect`;
any five points in `scrfd::TEMPLATE` order align the same way.

`authenticate_scan` polls this in a loop until `scan_duration_ms` elapses (plus, once,
`liveness_grace_ms` if a frame matched but was held back for liveness). The loop is paced by
the camera itself; `scan_interval_ms` is an extra delay that defaults to 0. It additionally
requires **motion-based liveness**: the first face-bearing frame only seeds a baseline (never
encoded/matched), and a match is only accepted once one face frame shows both total motion
(`preprocess::motion_profile`'s `total` ≥ `liveness_motion_threshold`, against the oldest face
frame within `liveness_window_ms`, so a still face's slow drift counts) and motion a rigid shift
can't explain in the most-changed 8x8 block against the previous face frame (`local` ≥
`liveness_residual_motion_threshold`; the shift is refined to a quarter pixel). Both
are measured on a normalised patch of the face, cut from the pre-CLAHE frame with the earlier
frame's box, so background motion and exposure changes don't count. `total` defeats a static
photo; `local` a photo moved by hand (default 0 = off: a still face may not blink within one
scan). `examples/motion-profile.rs` prints all three for a clip (optional `GAP` mimics the window).

Every entry point calls `config.verify_pinned_camera()` first (no-op unless `pin-camera.sh` has
been run). The two authenticate paths also consult `lockout::check` before any camera work;
enrolment does not.

### Config layering (`config.rs`)

Two loaders, deliberately different:

- `FaceAuthConfig::load()` (the offline tools, and `vinoauthface enroll` when not root) merges
  struct defaults → `/etc/face-auth.toml` → `~/.config/face-auth.toml` → `FACE_AUTH_*` env vars.
  Enrolment as root uses `load_system()` plus its CLI flags instead, and only accepts a `--device`
  that passes `capture::is_ir_capture_device` or equals the system `device`: under `sudo -E` the
  user's file and environment would pick what root writes templates for.
- `FaceAuthConfig::load_for_auth(user)` (the PAM path) reads `/etc/face-auth.toml` only, ignores
  the environment, and applies the target user's `~/.config/face-auth.toml` through
  `apply_user_overlay`, a whitelist that may only *tighten* thresholds
  (`threshold`, `detector_threshold`, `liveness_*_threshold`), adjust timing within bounds,
  or pick a validated IR `device`. Anything else (model paths, `embeddings_dir`, camera pin,
  lockout, backend) is system policy. **A new setting is system-only unless you deliberately add
  it to the overlay**, and only if a user choosing it can never weaken authentication; add a
  test next to `user_overlay_cannot_redirect_lookups` when you do.

Every field is `Option<T>` with a `fn field_name(&self) -> T` accessor supplying the
default. Always add new settings this way (optional field + accessor with fallback), not by
making the raw field required, so old config files without the new key keep working.

### Recognition-model identity (`storage.rs`, `config.rs::model_tag()`)

Two interchangeable recognition models are supported (`r50` default for NPU builds, `mbf` for CPU
builds; override at deploy time via `FACE_AUTH_RECOGNITION_MODEL`, see `docs/configuration.md`'s model table). They produce
numerically incompatible 512-d embedding spaces, so mixing them silently would corrupt matching.
`EmbeddingStore` (v2 binary format) tags each saved embeddings file with `model_tag` (the
`model_path` basename, plus `+<detector basename>` for any detector but the legacy
`version-slim-320.onnx`, since aligned embeddings differ); `FaceAuth::check_model_tag` refuses to authenticate or `--improve`
against a store tagged for a different model. Legacy v1 files (no tag) and a fresh
`EmbeddingStore::default()` are treated as "unknown" and always pass: a mismatch can only be
raised once both sides are actually known (`model_tag_matches`). Keep this permissive-on-unknown
behavior if you touch this path; it's what keeps existing installs from breaking on upgrade.

### Lockout (`lockout.rs`)

Per-user exponential backoff state (`<user>/lockout/state.bin`, the one group-writable
directory in the store, so the set-group-ID `vinoauthface-auth` can update it from a lock screen running
as the user, while the user themselves cannot reach it to reset the count) tracked across
separate PAM invocations (each `vinoauthface-auth` run is a fresh process). Only throttles the *face*
factor (never PAM's password fallback) and caps the actual sleep at `max_tarpit_ms`
regardless of the computed cooldown, so a long lockout window still can't stall the password
prompt. `authenticate_scan` only counts a scan toward failure if a face was actually detected
during it: an unattended `sudo` invocation with nobody in front of the camera isn't a failed
*attempt*. It counts the failure up front, when the first face is seen (`record_pending_failure`),
and a match resets it, so a scan that errors out or is killed (the `sudo` caller can kill the
`pam_exec` child) is still counted. Every update is load-modify-save under an exclusive `flock` on
`lockout/state.lock`, so parallel scans don't lose increments; if another process holds it past
`LOCK_WAIT` (`LockBusy`), the scan declines rather than run uncounted.

### On-disk formats

Both `embeddings.bin` and `lockout/state.bin` are little-endian binary, versioned, written via
temp-file + fsync + `fs::rename` + directory fsync, with modes set explicitly rather than trusted
to umask (`storage.rs`: templates `0o640` in `0o2750` directories, lockout `0o660` in `0o2770`;
the set-group-ID bit on directories makes entries inherit the `face-auth` group). New state the
lock-screen path must write goes under `lockout/`; anything else stays group read-only. Paths
are built by `storage::user_store_dir` (which validates the username). Loads bound every length
read from disk before allocating (`MAX_EMBEDDINGS`, `MAX_MODEL_TAG_LEN`) and reject trailing bytes and
non-finite values. Follow this pattern for any new per-user state file; `cameras.rs` (the
text `<user>/cameras` list of enrolled USB IDs) is the small example.

`/var/lib/face-auth` itself is `root:face-auth` `2750`. Never make it user-writable: whatever can
write a template chooses whose face unlocks the account (upstream's privesc fix, issue #25).

### Deploy/uninstall scripts

`deploy.sh` and `uninstall.sh` are the integration-test surface for anything touching config
defaults, model paths, or PAM: they encode where files land and how PAM stanzas are patched
(see `docs/pam.md` and `docs/install.md` for the specifics: insertion points per
service, `.face-auth.bak` backups, SHA-256 checksum verification, SELinux policy compile/load).
CI (`ci.yml`'s `deploy-script` job) actually runs both scripts on the runner, not just lints
them, so a real regression here fails the build. If you change a default path or add a new
required file, update both scripts and `config/face-auth.toml.example` together, not just the
Rust defaults. The deploy script is often the only thing that actually creates these files on a
target system.

`install.sh` is the one-line installer (`curl … | sudo bash`): it verifies a release's source
bundle and runs that release's `deploy.sh --prebuilt`, which downloads the release binaries and
never builds. Keep everything in its `main` function, called on the last line, so a truncated
download can't run. `setup.sh` is the system half of `deploy.sh` (PAM, login screen, Bitwarden,
SELinux), installed as `vinoauthface-setup`; it reads `login-mode.sh` and `selinux/` from beside
itself, so anything it needs must also be copied into `/usr/local/share/face-auth/`.
`vinoauthface-upgrade` hands every install, CPU or NPU, to the installed `install.sh`. Scripts tell
the two builds apart with `vinoauthface-auth --build` (`openvino` or `tract`), not `ldd`: the npu
build loads OpenVINO at run time.

`pin-camera.sh` (installed as `vinoauthface-pin-camera`) is a separate, opt-in hardening step (frame-injection defense via USB bus-path
pinning). Read `docs/security.md`'s "Frame injection (a fake camera)" section before touching
`config.rs::verify_pinned_camera` or `capture.rs`'s `device_bus_path`/`device_capture_index`.

### Platform constraint

V4L2 ioctl numbers/struct layouts in `capture.rs` are hardcoded for x86_64. Porting to
aarch64 needs the `v4l` crate instead, not a quick tweak.

### Upstream

This is a fork of `pfalkingham/authFace` (git remote `upstream`), resynced by replaying fork
features onto `upstream/main` rather than merging (the histories had diverged too far). To keep
future syncs cheap, prefer extending upstream's structure over reshaping it, and keep fork-only
behaviour in clearly separate functions/files (`lockout.rs`, `pin-camera.sh`, the `npu` cfg
blocks). The GTK GUI and GNOME scan-indicator extension are intentionally dropped here (the tray replaces
them); skip them when pulling upstream changes.

## Temp files and large downloads

`/tmp` is tmpfs on this machine, and so is Claude Code's scratchpad (it lives under `/tmp`), so anything written there is held in RAM. Put venvs, model and runtime downloads, extracted archives and build output on disk under `~/.cache/claude-scratch/<task>/` instead, and keep only small throwaway files in the scratchpad. An in-repo `.venv` or `target/` is already on disk and fine.
