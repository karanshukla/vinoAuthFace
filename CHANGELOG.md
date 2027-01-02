# Changelog

Releases are numbered consecutively (v2, v3, ...). GitHub's release pages list
the pull requests in each one; this file says what changed for you.

## [v24] - 2027-01-02

- **Model paths in the settings window have a Copy button.** They used to look like text boxes you could type in.
- **Hint text and switches in the settings window are easier to see,** in light and dark.
- **Another program on your computer can no longer hang the tray's D-Bus service** ([RUSTSEC-2026-0752](https://rustsec.org/advisories/RUSTSEC-2026-0752)).

## [v23] - 2026-12-30

- **Update reminders are off until you turn them on.** The tray used to check GitHub every day by default. Turn on Remind me about updates in Settings, or set `update_check = true`; if you already set it, nothing changes. There's one notification per release, and installing still asks for your password.
- **A build from source is never offered a release,** even one built from a release tag.
- **A deb or rpm install no longer gets an update button that can't work.** It links to the release, and your package manager does the update.
- **About shows what changed in the new release.**
- **The settings window has an Appearance page.** Pick Light, Dark or System there; it follows the desktop by default. System title bar and System colors moved there from the Personal page.
- **Several settings are picked by name instead of a slider:** Match threshold, Non-rigid motion, Maximum cooldown and the tray delay. A value you set by hand shows as Custom. The other sliders cover only the values worth using.
- **Settings that weaken security or stop face unlock say so.**
- **Rarely used settings are folded into an Advanced drawer,** which shows how many you've changed.
- **Non-rigid motion can be turned off under the Strict preset.** It used to snap back to 0.30.
- **Another program on your computer can no longer cut the tray off from D-Bus** with a malformed message ([RUSTSEC-2026-0724](https://rustsec.org/advisories/RUSTSEC-2026-0724), [RUSTSEC-2026-0740](https://rustsec.org/advisories/RUSTSEC-2026-0740)).

## [v22] - 2026-12-25

- **Consistent `Auto | NPU | GPU | CPU` device switch and fallback.** `npu_device` now defaults to `auto`, falling back from NPU to GPU to CPU when a device is unavailable.
- **The app icon matches the size of the other vino apps.**
- **`vinoauthface-upgrade --uninstall` removes vinoAuthFace,** and `--purge` deletes your face templates too. `vinoauthface-uninstall` still works.
- **`--help` and `-h` work on `install.sh`, `deploy.sh` and `vinoauthface-upgrade`,** without root or a download.
- **`vinoauthface doctor --json`** prints the checks for scripts.
- **`--no-gui` installs only the `vinoauthface` command.** `install.sh`, `deploy.sh` and `vinoauthface-upgrade` take it, and it removes the tray icon and settings window from an install that has them. `--gui` adds them. `--no-tray` and `--no-settings` still work.
- **Reinstalling keeps a tray-free install that way.** Running `install.sh` or `deploy.sh` again used to add the tray back.
- **The settings window can use your desktop's title bar.** Turn on System title bar on the Personal page; it's off by default.
- **It can use your desktop's colors too.** System colors, beside it, takes KDE's whole color scheme, or the accent color on other desktops. Also off by default, and kept readable whatever the scheme.
- **`sudo`, `su` and polkit skip the face scan while your account is logged in remotely.** The SSH check only looked at parent processes, which a reattached `tmux` or a user service doesn't have. The lock screen is unaffected. `guards.abort_if_ssh = false` turns off both checks.
- **A scan that can't be recorded for the lockout stops and asks for the password.** It used to carry on uncounted.
- **Confirm sudo with Enter works.** `pam_exec` detaches the helper from the terminal, so the prompt never appeared and a matching face was always refused.
- **The camera is checked again once it is open.** The USB binding and the port pin were only checked beforehand, so a camera swapped in between went unnoticed.
- **Half a camera pin is refused.** With only one of `pinned_camera_path` and `pinned_camera_index` in the config, the pin was silently ignored. Re-run `vinoauthface-pin-camera`, or remove both lines.
- **The SSH check also covers mosh, Tailscale SSH and Dropbear.**
- **A clock that was wrong at boot no longer blocks face unlock for hours.** A lockout recorded before the clock was set back lasted until the time caught up.
- **Cameras that pad their frames work.** The SCRFD detector refused every frame from a driver that reports more bytes than the image.
- **Scans start sooner when no `device` is set.** The camera was auto-detected, opening each candidate, at least twice per scan. The Plasma Login password screen no longer waits out the lock screen's start delay.
- **34 fewer dependencies.** The PAM binary no longer builds image codecs it never used.

## [v21] - 2026-12-22

- **The tray no longer uses CPU while idle.** It read every process in `/proc` five times a second to spot a scan, about 4% of a core. It now sleeps until `vinoauthface-auth` is started (#271).
- **vinoAuthFace in the app menu opens the settings window**, as in the other vino apps, and starts the tray if it isn't running. The separate *vinoAuthFace Settings* entry is gone from the menu.
- **Enrol face is gone from the app menu.** Enrol from the settings window's Face page or the tray menu.
- **The settings sliders are easier to drag** (vino-ui 0.8.1). The handle moves from where you grab it instead of jumping to the pointer, and the bar no longer shifts when the Default button appears.
- **The settings window installs by default.** `--no-settings` skips it. An existing install that has the tray but no settings window stays that way; pass `--with-settings` once to add it.
- **`vinoauthface-pin-camera` works with no camera configured.** It pins the IR camera it detects, and the settings window no longer calls a pinned camera "not connected".
- **The release page has one archive of binaries** instead of ten loose files. The installer, `vinoauthface-upgrade` and the packages work as before. Installing from the archive needs `xz`.

## [v20] - 2026-12-10

- **Dependency updates**, including egui 0.38 for the settings window, and shorter text in the docs and the window.

## [v19] - 2026-12-05

- **When the NPU can't be used, scans run on the CPU instead of failing.** An NPU the greeter can't open (a stale SELinux label, a driver update, another process holding it) used to fail every scan. The models now compile for the CPU: same models and templates, only slower. The PAM binary logs the fallback to authpriv, and `doctor` checks each `/dev/accel` node's label.
- **In `both` login mode, the password alone logs in when face auth can't run at all.** If the models won't load on any device, `vinoauthface-auth` exits successfully and logs it, so a broken NPU or driver no longer locks you out of the desktop. A scan that runs and doesn't match, no face, a lockout or a pin mismatch still fail. Only plasmalogin and sddm honour it.
- **selinux-policy 45.27 (Fedora family):** the policy module loads again, the NPU node gets its label at boot, and systemd, udev and the greeters can reach `/dev/accel`. `deploy.sh` warms the NPU cache after the policy is loaded and finds ovfetch in `~/.local/bin` under sudo.
- **Reinstalling over kept templates installs the recognition model they were enrolled with.** Before, a kept store was assumed to use the default model, so templates enrolled with the other one were refused for a model mismatch.
- **The settings window shows notices as floating toasts** (vino-ui 0.6.2), and long status text no longer overlaps the apply bar's buttons.

## [v18] - 2026-11-27

- **The settings window has the refreshed look.** Controls and layout follow vino-ui 0.6.1 (expressive controls, responsive layout), and text across the window is shorter.
- **The release notes say which asset to download** at the top.

## [v17] - 2026-11-23

- **deb and rpm packages.** Each release now ships `.deb` and `.rpm` packages, so on Debian, Ubuntu, Fedora and their relatives you install with your package manager instead of the script, and vinoPilot can update it the same way. Removing the package cleans up after itself.
- **With `require_confirmation_elevation` on, sudo, su and doas need a terminal to confirm on.** Without one (a GUI tool using `SUDO_ASKPASS`, or a background `setsid sudo`) the face no longer counts and the password is asked; before, a missing terminal skipped the confirmation. polkit dialogs are unchanged.
- **Only frames that match your face count towards liveness**, so motion from another person's face can't carry over to a photo of you.
- **The settings window refuses a model or template path that goes through a symlink or directory you could change**, not just one whose target is yours.

## [v16] - 2026-11-17

- **A new icon: the IR camera.** The app and tray icons now show what does the work, a camera module with its lens and the IR emitter dot beside it, instead of a face. The tray icon sits in the same rounded frame as vinoWhisper's and vinoWatch's, with the emitter as its one colour: green when ready, amber while a scan runs, and off until setup is finished.
- **A wide settings window puts a page's groups in two columns**, and the sidebar and page inset grow with the window.

## [v15] - 2026-11-14

- **The settings window draws its own title bar**, as the other vino apps now do (vino-ui 0.5.0). Wide, the page title sits in a bar beside the sidebar with minimise, maximise and close in its top right corner; narrow, the buttons end the header's first row. The bar, the header and the sidebar's name drag the window and the edges resize it. On sway and other tiling desktops, or with `VINO_UI_TITLE_BAR=system`, the window is as it was. A two-finger touchpad swipe scrolls three times as far as before.
- **vinoAuthFace's logo beside its name** in the settings window's sidebar and narrow header, as vinoSearch and vinoWhisper show theirs.
- **A heavier tray icon.** The viewfinder, eyes and smile are drawn thicker, matching the other vino trays, and while scanning a scan bar takes the face's place instead of crossing it.
- **The app icon matches the other vino apps.** The viewfinder is a grey frame of the family's thick pills, round a face with white eyes and a green smile. The tray's larger pixmaps follow; the symbolic tray icon is unchanged.

## [v14] - 2026-11-11

- **Delete unused models and the compiled cache from the settings window.** The Models page lists the `.onnx` files in `/usr/local/share/face-auth` that `/etc/face-auth.toml` doesn't use (the model left behind after switching between mbf and r50, say) with their size, and deletes them after a confirmation; it also clears `/var/cache/face-auth`. Both run through two new helper verbs, `delete-unused-models` and `clear-cache`, which take no path and work out what to remove themselves. The models in use are still removed only by uninstalling.

## [v13] - 2026-11-08

- **The tray doesn't list the other vinoPilot apps.** The settings window's About
  page links to vinopilot.ca and the rest of the family; the tray menu is for
  this app alone, whether or not that window is installed.

## [v11] - 2026-11-04

- **Check for updates on the settings window's About page.** One click asks GitHub; a newer release gets an Update to vN button, which runs the tray helper's `upgrade` through polkit. A build from source is stamped `dev` and is never offered one: that's why the tray's "Update to vN" never shows on a source build. `update_check = false` hides the row.
- **One-line install, no build.** `curl -fsSL
  https://github.com/karanshukla/vinoAuthFace/releases/latest/download/install.sh
  | sudo bash` verifies a release's source bundle and runs its `deploy.sh
  --prebuilt`, which installs the release binaries even where Rust is
  installed. `vinoauthface-upgrade` does the same for CPU installs, so they no
  longer compile on upgrade; OpenVINO installs still build. Releases now ship
  the settings window too (glibc 2.35 and newer). PAM, the login screen,
  Bitwarden and SELinux moved into `setup.sh`, installed as
  `vinoauthface-setup` to re-apply them after an update resets `/etc/pam.d`.
  `pin-camera.sh` and `uninstall.sh` are installed as
  `vinoauthface-pin-camera` and `vinoauthface-uninstall`, so nothing needs the
  repo after installing.
- **The NPU build installs from releases too.** The `npu` feature now loads
  OpenVINO when the backend starts (`openvino`'s runtime linking) from fixed
  paths, `/usr/local/lib/face-auth/openvino` first, instead of linking the
  exact `libopenvino_c.so.<version>` ovfetch had installed. So CI builds it
  with no OpenVINO, releases ship it, and one binary runs against whichever
  OpenVINO ovfetch picks for the machine. With ovfetch on the PATH, the
  installer and `vinoauthface-upgrade` install it and nothing compiles; the
  tray can upgrade an NPU install now, keeping its runtime as long as it
  matches its `SHA256SUMS`. Without OpenVINO, the npu build runs the same
  models on tract (slower, same templates) instead of failing every scan, and
  `doctor` warns. New: `vinoauthface-auth --build` (which backend it has) and
  `--openvino-devices` (load OpenVINO, list devices).
- **Detector formats are modular.** The detector is now picked by its outputs'
  names and shapes, not only their count, and a third format is supported: a
  BlazeFace-style detector with the five alignment points (896 anchors,
  128x128 input, two passes). SCRFD and the slim detector are unchanged.
- **Settings window.** `vinoauthface-settings` (optional, `deploy.sh
  --with-settings`) covers every config key on vino-ui. System changes wait
  for one Apply and one admin prompt, through a new helper verb,
  `write-config`, which validates the file and refuses model or template
  paths that anyone but root can write. Check loads a model before anyone
  re-enrols with it. Its Face page runs guided enrolment (`vinoauthface
  enroll --guided`, #19): six steps, poses measured from the detector's landmarks,
  about ten templates. See `docs/settings.md`. The model paths are shown
  read-only for now; edit `/etc/face-auth.toml` to change them.
- **A shorter tray menu.** Uninstall (and its helper verb and polkit action),
  "Enrol again from scratch", and the update's "What's new" and "Installed"
  lines are gone. With the settings window installed, Settings opens it
  instead of the tray's submenu.
- **SCRFD matches the face nearest the camera.** It took the most confident
  face in the frame, which can be someone standing behind you: on CBSR NIR it
  picked a person in the background in 11 of 3,940 images. It now takes the
  largest face over `detector_threshold`. Frames with one face are unchanged,
  so no re-enrolment.

## [v10] - 2026-11-01

- **KDE lock screen on Plasma 6.8.** Plasma 6.8 only runs `kde-fingerprint`
  beside the password field; `kde-smartcard` runs only when picked instead of
  it. With fprintd in the fingerprint stack (authselect's `with-fingerprint`, reader or not),
  `deploy.sh` put face in `kde-smartcard`, so the lock screen never scanned.
  When `kscreenlocker_worker` is installed, face now goes in `kde-fingerprint`
  ahead of fprintd. Re-run `deploy.sh` to move it. Older Plasma is unchanged.
- **The camera fd no longer leaks into child processes.** It was opened without
  `O_CLOEXEC`, so `vinoauthface-unseal` could inherit it. SELinux blocked that
  on greeter logins and logged a `/dev/video*` denial; the login still worked.
- **A `PAM_RHOST` that isn't UTF-8 is a remote session.** It was read as
  unset, so the remote-session check let it through to the camera.
- **NPU compiler from ovfetch 0.6.0.** When the NPU driver has no compiler
  (Fedora's 1.32.0 rpm), `deploy.sh` used to fall back to the CPU backend. It
  now runs `ovfetch npu install` as you, mirrors the resulting
  `~/.local/lib/ovfetch-npu` to `/usr/local/lib/face-auth/npu` (root-owned,
  checked against its `SHA256SUMS`, removed again when there is no prefix), and
  `vinoauthface-auth` loads those libraries before opening the NPU, with the
  preload list's paths re-rooted to the copy so nothing outside it can be
  loaded. `vinoauthface doctor` looks there for the compiler too, under either
  driver generation's name. Needs ovfetch 0.6.0.

## [v2] to [v9] - 2026-09-30 to 2026-10-22

The fork was rebuilt on top of upstream's security pass (below) instead of
merging, so upstream's fixes all apply. Fork features replayed on top:

- **Commands renamed** (#76). `face-enroll` is now `vinoauthface enroll` and
  `vinoauthface improve` (was `--improve`); `face-auth` is `vinoauthface-auth`;
  the tray, its helper and the two debug tools are `vinoauthface-tray`,
  `vinoauthface-helper`, `vinoauthface-camera-diag` and
  `vinoauthface-similarity-check`. Config files, `FACE_AUTH_*` variables,
  `/var/lib/face-auth` and the `face-auth` group keep their names. `deploy.sh`
  removes the old binaries and rewrites the PAM lines; `uninstall.sh` removes
  both generations.
- `vinoauthface doctor` (#18) checks the install in one command: PAM hooks and
  their ordering, config and store ownership, model files, a backend this
  build can run, enrolment and templates' model tag, camera format, camera pin
  and TPM sealing. Exits 1 if anything fails. Installed models are checked
  against the SHA-256 pins in `config/models.sha256`, which `deploy.sh` reads
  too. It also reports accounts in a face cooldown, sudo's `targetpw`/`rootpw`
  (sudo then matches root's face, not yours), an enforcing SELinux without the
  `face_auth` module, and on npu builds a missing `/dev/accel` node or driver
  compiler. `doctor --report` prints a Markdown summary for issues, without
  usernames, paths or hostnames.
- Motion liveness now compares a normalised patch of the face, not the whole
  frame, so a hand moving beside a photo or an exposure change no longer
  passes it (#17, #28). An opt-in check for motion a rigid shift can't explain
  (`liveness_residual_motion_threshold`, default 0 = off) also stops a photo
  moved by hand. It measures the most-changed eye-sized block after a
  quarter-pixel alignment, so a blink counts; 0.3 is the value to try. Off by
  default because a still face may not blink within one scan.
- A scan whose face matched but hasn't passed motion liveness yet runs up to
  `liveness_grace_ms` (default 4000) longer, once, instead of failing someone
  holding still. A scan that never matched still ends on time.
- Faces are aligned before matching (#27). The detector is now InsightFace's
  SCRFD (`det_500m.onnx`, from the same pack as `w600k_mbf`), whose five
  landmarks let the face be warped onto the template the recognition model was
  trained on. On recorded IR clips, same-person similarity rose from a median
  of 0.66 to 0.86 (0.29 to 0.71 in glasses). **Re-enrol after `deploy.sh`**:
  templates from the old detector no longer match, and are refused by model
  tag. Without `det_500m.onnx` installed, the old detector is still used.
- Camera binding (`bind_camera`, default on): enrolment records the camera's
  USB vendor:product ID, and a scan from any other camera is refused, so a
  swapped-in webcam or loopback can't stand in for the IR sensor. Existing
  enrolments accept any camera until re-enrolled. `doctor` reports it.
- The tray's camera, enrolment and backend lines are back, folded into a
  Status submenu whose label names the problem when unlock isn't ready (#112).
- Releases are consecutive numbers (`v2`, `v3`, ...), tagged with
  `scripts/release.sh`; `vinoauthface --version` and `doctor` show the tag
  (#98). `deploy.sh` without a Rust toolchain now finds the newest release:
  it asked for GitHub's "latest", which skips pre-releases, and 404'd.
- Lock screens, login screens and polkit agents now show `Looking for your
  face...` while scanning (#20). The PAM line gains `stdout`, which has
  `pam_exec` relay it as a PAM info message; stderr is silenced in that mode
  so errors (in syslog) don't reach the screen. Re-run `deploy.sh` to update
  the line.
- Motion liveness compares each face frame with the oldest one up to
  `liveness_window_ms` (default 1000) back, not just the previous one, so a
  face held deliberately still passes: on a still clip, first pass went from
  4.0 s to 0.9 s. The moved-photo check stays on consecutive frames (#96).
- Motion liveness gate, failed-match lockout (`lockout.bin` in the root-owned
  store), camera pinning (`pin-camera.sh`).
- Detector box decode with face crop before encoding, and the detector's
  trained `(px - 127) / 128` input normalisation.
- Model-tagged template format (v2, v1 still loads) with mbf/r50 selection.
  `deploy.sh` defaults an NPU build to r50 (mbf stays the CPU default); an
  install with a model already set or faces enrolled keeps its model.
- Optional OpenVINO/NPU backend, YUYV/Y16 capture, IR auto-detect for sensors
  whose sysfs name does not say IR.
- Y16 from a 10- or 12-bit sensor that fills only the low bits is scaled up
  to the full range, so it no longer reads as too dark on every frame (#109).
  The depth is the highest bit seen in the scan so far and never drops, so a
  dark emitter frame isn't brightened once a lit one has been seen.
- polkit-1 and Bitwarden unlock, release-binary download in `deploy.sh`, CI.
- `face-camera-diag` and `face-similarity-check`; 30-frame enrolment default.

Dropped from upstream: the GTK settings GUI and the GNOME scan indicator.

Re-enrol after upgrading: the detector normalisation and CLAHE parameters
changed, so old templates may score lower.

## Upstream: SamVivan1 merge and security pass

Merges the improvements from the `SamVivan1/authFace` fork and follows them
with a security pass over the whole tree.

### Security

Three issues combined into a local privilege escalation on a deployed system.

- **Face templates are no longer writable by unprivileged users.**
  `deploy.sh` set `/var/lib/face-auth` to mode `1777` with user-owned
  per-account subdirectories. The sticky bit prevents deleting other people's
  entries but not creating new ones, so any local user could create a template
  directory for an account that had not enrolled yet — including `root` — and
  then authenticate as it at the login screen. Equally, because each user owned
  their own template, code running as them could substitute an attacker's face
  and escalate through their next `sudo`. The store is now root-owned `0700`
  with templates at `0600`; `deploy.sh` re-secures an existing store in place,
  so nobody has to enrol again.
- **The PAM path no longer trusts user-writable configuration.**
  `FaceAuthConfig::load_for_auth` reads only `/etc/face-auth.toml`, then applies
  the user's own config as a strictly narrowing overlay: `threshold` and
  `detector_threshold` are honoured only if at least as strict as the system
  value, `device` only if it is a real IR capture device on this machine, and
  `model_path` / `detector_model_path` / `embeddings_dir` not at all. The
  environment is ignored entirely. Previously a `~/.config/face-auth.toml` with
  `threshold = 0.1` and a redirected `embeddings_dir` turned the next `sudo`
  into root.
- **Identity comes from `PAM_USER` alone.** The `PAM_USER` → `USER` →
  `LOGNAME` → `id -un` fallback chain let environment strings decide which
  template was checked, and under `sudo` the `id -un` branch resolved to
  `root`. Usernames are now resolved through NSS and validated before becoming
  a path component, closing a path traversal into an arbitrary embeddings file.
- **Fixed an arbitrary file write as root** in the fork's new scan-indicator
  support. `write_status` wrote `/run/user/<uid>/face-auth-status` with
  `fs::write` while running as root; that directory belongs to the user, so
  symlinking the status file at, say, `/etc/shadow` had root truncate it on the
  next unlock. The write now uses `O_NOFOLLOW`.
- **Refuse face authentication for remote sessions.** If `PAM_RHOST` names a
  non-local host, `face-auth` declines rather than polling a camera that is
  physically next to someone else.
- **Bounded the embedding file.** `count` was read as a `u32` straight from
  disk and passed to `Vec::with_capacity`, so a crafted file requested ~96 GB.
  Loads now reject counts above 256, non-finite values, and trailing bytes.
- **Clamped `bytesused` against the mmap length** in `capture_frame`, the one
  place external data sizes an `unsafe` slice; an oversized value from a buggy
  or hostile driver read past the end of the buffer.
- **Models staged in `models/` are now checksum-verified too.** Only the
  download path checked, so a file placed there by hand — which the script
  prefers over downloading, and which the docs now suggest as a fallback —
  was installed unverified.
- **Verified the detector model.** `deploy.sh` downloaded it over `curl -sL`
  with no `-f`, no exit check and no checksum, so an error page could be
  installed as the model. The URL is now pinned to a commit rather than
  `master`, and the SHA-256 is checked.
- **Removed a `/tmp` staging race** in `deploy.sh`: the fixed
  `/tmp/face-auth-model` path could be pre-created and owned by another user,
  who could then swap the model between checksum verification and install.
  Staging now uses `mktemp -d`.

### Added

- `face-auth --verify USER` — verify a stored face without going through PAM
  (requires root). Used by the GUI's Test button.
- GUI Enroll / Improve / Test run through `pkexec`, so enrolment against a
  root-owned store stays a single click.
- `face_auth_core::user` module: NSS-backed lookup plus username validation.
- `cargo run --example detect-camera` — diagnostic listing every V4L2 node, why
  each is or is not treated as an IR sensor, and which one would be used.
- `cargo run --example frame-stats` — captures consecutive frames and prints
  per-frame mean, variance and min/max plus PNG dumps. This is what identified
  the strobing illuminator; keep it for diagnosing "no face detected".
- Tests covering the config trust boundary, username validation, embedding
  file parsing, verification edge cases, IR name matching and frame geometry.

### Fixed

- **The lock-screen indicator never appeared.** The extension tested
  `Main.sessionMode.currentMode === 'lock'`, but GNOME has no such mode — the
  shield is `lock-screen` and the unlock prompt is `unlock-dialog`. It also
  lacked `session-modes` in `metadata.json`, so it was disabled on the lock
  screen regardless. Both fixed, and the bubble is now actually centred rather
  than pinned to the left edge.
- **The documented device path was the wrong node.** `config` and the README
  named `/dev/video3` as the IR camera; on the reference ASUS FHD webcam that
  is the metadata node and `/dev/video2` is the capture node. Verified against
  the hardware: auto-detection now resolves `/dev/video2`, rejects `/dev/video3`
  (no capture format) and rejects `/dev/video0` (reports MJPG, not GREY).
- **The GUI preview flickered between a real IR image and a grey mess, and
  enrolment could never succeed.** The IR module strobes its illuminator,
  emitting a lit frame and a near-black one alternately at 15 fps (measured on
  the reference ASUS sensor: lit frames mean 48-96, dark 1.8-8). Two bugs
  compounded:
    - `raw_frame_has_content` required a variance above 100_000 in the u16
      domain, which is a variance of **1.5** in 8-bit units. Dark frames measure
      3.4-39, so they passed. `histogram_equalize` then stretched their 0-23
      range across the full scale, turning sensor noise into a high-contrast
      grey field that the detector searched in vain.
    - Enrolment's 400 ms interval is almost exactly 6 frames at 14.98 fps. Six
      is even, so it could lock onto the dark phase and see *only* unusable
      frames for every attempt.
  Frames are now captured in pairs, keeping the brighter — which needs no
  assumption that a strobe exists, since on a steady camera the two are alike.
  The quality gate checks mean brightness as well as variance, in documented
  8-bit units, and reports which check failed rather than a bare "no face".
- **Face detection failed on nearly every frame, because global histogram
  equalisation was destroying the image.** A dark IR frame has almost all its
  samples in a narrow band; mapping one CDF over the whole frame stretched that
  band across the full range and turned sensor noise into hard posterised
  contours. Measured on the reference camera with the detector's 0.5 threshold:

  | preprocessing | detector score |
  |---------------|----------------|
  | raw | 0.11 - 0.22 |
  | global equalisation (old) | **0.11 - 0.13** |
  | CLAHE clip 2.0 | 0.60 - 0.96 |
  | CLAHE clip 3.0 (new default) | **0.76 - 0.98** |

  Live burst before: 0/24 frames detected. After: 16/16 at ~0.99.

  Replaced with contrast-limited adaptive histogram equalisation — equalise per
  tile with a ceiling on amplification, bilinearly interpolated between tiles.
  This is what Howdy does (`cv2.createCLAHE`), and comparing against Howdy is
  what identified the cause.

  **This changes what an embedding means, so existing enrolments must be
  redone.** Since enrolment was failing anyway, nothing is lost.
- **The GUI enrolled the wrong account when started with `sudo`.** It picked
  its target user from `getuid()`, so `sudo face-auth-gtk` ran as root and its
  Enroll, Improve and Test buttons all operated on **root's** template. All
  three agreed with each other and appeared to work, while PAM authenticated
  the desktop user against a template that was never written — "works in the
  GUI, fails at the lock screen". The GUI now resolves the invoking user via
  `SUDO_UID`/`PKEXEC_UID` before falling back to the process UID, and shows an
  **Account** row naming exactly whose face the buttons apply to, with a
  warning when that resolves to root.
- **`"ir"` was matched as a substring** when detecting IR cameras, so
  "Virtual Camera" (v4l2loopback) and "Logitech BRIO" both registered as IR
  sensors. Matching is now on word boundaries.
- **The capture pipeline assumed 8-bit GREY without checking.** Pointed at an
  RGB webcam it reinterpreted YUYV or MJPEG bytes as greyscale and compared the
  noise against a real template. `Camera::open` now validates the pixel format
  and frame geometry and explains the mismatch.
- `cosine_similarity` silently compared a prefix when the stored and probe
  embeddings differed in length; the seed of `0.0` also made anti-correlated
  matches indistinguishable from orthogonal ones.
- `detect()` panicked on an unexpected detector output shape instead of
  returning an error — inside PAM.
- `enroll_append` treated *any* load failure as "nothing enrolled yet" and
  would overwrite an existing, merely-unreadable template file.
- `face-enroll --user 0` passed `getent` validation and enrolled into a
  directory named `0` that authentication never reads. Names now resolve to
  their canonical form.
- A failed `VIDIOC_DQBUF` left no queued buffer, so every later poll in a scan
  window timed out.
- Frames shorter than `width * height` were zero-padded into a half-black image
  rather than rejected.
- `raw_frame_has_content` accumulated variance in `f32` over ~256k large terms,
  well past its precision; it now uses `f64`.
- Embedding writes are `fsync`ed before the rename, so a crash cannot leave a
  present-but-empty template file.
- GUI config writes are atomic and no longer clobber `detector_threshold` when
  saving `threshold`.
- `uninstall.sh` deleted any PAM line containing `face-auth`; it is now
  anchored to the `pam_exec.so` stanza.
- `deploy.sh` reports a warning instead of silent success when it cannot find
  a PAM insertion point, and refuses to run as non-root.
- **Model downloads retry.** GitHub release downloads redirect to a CDN that
  intermittently resets the connection mid-handshake ("TLS connect error:
  unexpected eof while reading"), which aborted the install halfway through.
  `curl` now retries with `--retry-all-errors`, and on persistent failure the
  script prints the exact commands to stage the file in `models/` by hand.
- **`deploy.sh` could not build on a machine without a toolchain**, and its
  error pointed at a `face-auth-dev` distrobox that only existed on the
  original development machine. It now:
  - finds `cargo` in the invoking user's `~/.cargo/bin`, which root's `PATH`
    does not include, so `sudo ./deploy.sh` works after a rustup install;
  - runs the build as that user rather than as root, so cargo does not fetch
    crates and run build scripts as root or leave root-owned files in `target/`;
  - offers to build in a `rust:alpine` container when no toolchain is present;
  - gives distro-specific install commands instead of naming a container that
    may not exist;
  - verifies the expected binaries exist before trying to install them.
  `deploy-gui.sh` gets the same cargo discovery and non-root build (no container
  fallback — the GUI links against the host's GTK4).
- **All three scripts aborted with "USER: unbound variable"** under `set -u`
  wherever the environment does not define `USER`/`HOME` (containers, cron,
  some sudo configurations). They now fall back to the real uid via `id -un`
  and `getent`.
- `face-auth` exited silently on a misconfiguration, because setup failures and
  routine auth outcomes both logged below the default level. Setup failures
  (no `PAM_USER`, bad config, missing model, unusable camera) now log at
  `error` so they are visible without setting `RUST_LOG`; "no match" and
  declined remote sessions stay quiet, so `pam_exec` does not print on every
  failed sudo.

### Performance

- **Unlock is ~2.6x faster per scan attempt.** Neither ONNX model was ever run
  through `into_optimized()`, so tract executed both graphs op-by-op as written;
  the detector had no input fact either, leaving its shapes symbolic and
  optimisation impossible. Measured on the reference machine:

  | stage | before | after |
  |-------|--------|-------|
  | encode | 398 ms | 112 ms |
  | detect | 177 ms | 75 ms |
  | per attempt | 622 ms | 235 ms |

  Model loading rises from 25 ms to 313 ms, since the optimisation pass now runs
  at load. That is paid once per unlock and repaid within the first attempt.

  Verified numerically equivalent: encoding a fixed input before and after gives
  cosine similarity 1.0000000000, max element difference 2.4e-7. **Existing
  enrolled templates remain valid.**
- **`scan_interval_ms` now defaults to 0** (was 200). It was pure sleep between
  attempts. The loop cannot spin — the camera delivers 15 fps and one attempt
  costs ~235 ms of inference — so the delay bought nothing and cost most of a
  second across a handful of attempts.
- Added `cargo run --example bench`, which reports model-load cost and a
  per-stage breakdown of each scan attempt.

### Changed

- **Enrolment now requires root** (`sudo face-enroll`), a direct consequence of
  the template store no longer being world-writable. The GUI hides this behind
  `pkexec`.
- **The GUI threshold slider starts at the system value**, since a lower one
  would be ignored at the login prompt.
- The GUI preview holds the camera open instead of reopening it — full
  `open`/`G_FMT`/`REQBUFS`/`QUERYBUF`/`mmap`/`STREAMON` — for every frame, and
  no longer runs the 512-d encoder on each frame only to discard the result.
  Detection is paced at ~7 Hz while the preview streams at camera rate.
- GUI helper invocations run off the main loop, so the window no longer freezes
  for the several seconds an enrolment takes. The preview channel is bounded
  and drained, so it cannot grow without limit or drift behind.
- `TIMING`/`SCAN` output on every authentication now goes through `tracing` at
  debug level instead of `eprintln!` to stderr, where `pam_exec` put it on the
  terminal for every `sudo`.
- Config values are range-checked; a `threshold` at or below zero is rejected
  rather than silently accepting every face.
- Histogram equalisation tables moved off the stack (512 KB per call).
- GNOME extension strings are in English and the status file is watched with a
  `Gio.FileMonitor` rather than polled every 100 ms for the whole session.
- `README.md` documents the trust model, the narrowing overlay, and the
  residual risks (no liveness detection, no rate limiting).

### Merged from SamVivan1/authFace

- Open-probe IR camera detection — try each candidate and use the first that
  actually opens, rather than the first name that matches.
- Distro-aware `gdm-password` patching for Ubuntu/Debian.
- `quiet` on the `pam_exec` stanzas.
- GNOME Shell lock-screen scan indicator.


## [Earlier]

### Fixed
- Removed `timeout=10` from PAM stanzas (causes pam_exec to block on stdin; face-auth reads the camera, not stdin)
- `deploy.sh` no longer wipes `/var/lib/face-auth/` on redeploy (preserves enrolled users)
- Model checksum mismatch now aborts deployment instead of continuing with potentially corrupted model
- User config (`~/.config/face-auth.toml`) now correctly overrides system config (`/etc/face-auth.toml`)
- `face-enroll` validates that the target user exists before attempting enrollment
- Camera buffer mmap changed to `PROT_READ` only (principle of least privilege)

### Added
- `uninstall.sh --purge` flag to optionally remove user embeddings
- Architecture and security limitation documentation in README
- CHANGELOG.md

### Performance

- **Unlock is ~2.6x faster per scan attempt.** Neither ONNX model was ever run
  through `into_optimized()`, so tract executed both graphs op-by-op as written;
  the detector had no input fact either, leaving its shapes symbolic and
  optimisation impossible. Measured on the reference machine:

  | stage | before | after |
  |-------|--------|-------|
  | encode | 398 ms | 112 ms |
  | detect | 177 ms | 75 ms |
  | per attempt | 622 ms | 235 ms |

  Model loading rises from 25 ms to 313 ms, since the optimisation pass now runs
  at load. That is paid once per unlock and repaid within the first attempt.

  Verified numerically equivalent: encoding a fixed input before and after gives
  cosine similarity 1.0000000000, max element difference 2.4e-7. **Existing
  enrolled templates remain valid.**
- **`scan_interval_ms` now defaults to 0** (was 200). It was pure sleep between
  attempts. The loop cannot spin — the camera delivers 15 fps and one attempt
  costs ~235 ms of inference — so the delay bought nothing and cost most of a
  second across a handful of attempts.
- Added `cargo run --example bench`, which reports model-load cost and a
  per-stage breakdown of each scan attempt.

### Changed
- Clarified SELinux policy scope and trade-offs in documentation
- Added x86_64-only architecture warning to V4L2 capture module
