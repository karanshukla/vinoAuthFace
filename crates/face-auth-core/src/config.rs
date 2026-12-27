use crate::user;
use anyhow::{bail, Context, Result};
use config::{Config, Environment, File};
use serde::Deserialize;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

pub const SYSTEM_CONFIG_PATH: &str = "/etc/face-auth.toml";

const MODEL_DIR: &str = crate::model_files::SHARE_DIR;
/// SCRFD with landmarks, from InsightFace's buffalo_sc pack.
pub const DEFAULT_DETECTOR: &str = "det_500m.onnx";
/// The box-only detector installs had before SCRFD.
pub const LEGACY_DETECTOR: &str = "version-slim-320.onnx";

/// Default embeddings location. Must stay root-owned (`root:face-auth`
/// `2750`) — see deploy.sh.
pub const DEFAULT_EMBEDDINGS_DIR: &str = "/var/lib/face-auth";

/// Enforced for every config source: near zero, any face matches.
pub const THRESHOLD_RANGE: std::ops::RangeInclusive<f32> = 0.3..=1.0;
pub const DETECTOR_THRESHOLD_RANGE: std::ops::RangeInclusive<f32> = 0.05..=1.0;
pub const CAPTURE_TIMEOUT_RANGE: std::ops::RangeInclusive<u64> = 100..=30_000;
pub const SCAN_DURATION_RANGE: std::ops::RangeInclusive<u64> = 500..=30_000;
pub const LIVENESS_GRACE_RANGE: std::ops::RangeInclusive<u64> = 0..=10_000;
pub const LIVENESS_WINDOW_RANGE: std::ops::RangeInclusive<u64> = 0..=2_000;
pub const SCAN_INTERVAL_RANGE: std::ops::RangeInclusive<u64> = 0..=5_000;
pub const LIVENESS_MOTION_RANGE: std::ops::RangeInclusive<f32> = 0.0..=1.0;
pub const START_DELAY_RANGE: std::ops::RangeInclusive<u64> = 0..=10_000;
pub const MIN_FACE_SIZE_RANGE: std::ops::RangeInclusive<f32> = 0.0..=0.75;

/// A user value that is finite, in `range` and no looser than the system's.
fn tightens(requested: f32, current: f32, range: &std::ops::RangeInclusive<f32>) -> bool {
    requested.is_finite() && requested >= current && range.contains(&requested)
}

fn tightened(requested: Option<f32>, current: f32, range: &std::ops::RangeInclusive<f32>) -> Option<f32> {
    requested.filter(|&t| tightens(t, current, range))
}

fn within(requested: Option<u64>, range: &std::ops::RangeInclusive<u64>) -> Option<u64> {
    requested.filter(|v| range.contains(v))
}

/// `[liveness]` (or `liveness.key = ...`): the motion-liveness settings as one
/// group. Each key is the flat `liveness_<key>` field under a shorter name.
#[derive(Debug, Deserialize, Clone, Default)]
pub struct LivenessSection {
    /// `off`, `standard` or `strict`; fills whichever thresholds aren't set.
    pub preset: Option<String>,
    pub motion_threshold: Option<f32>,
    pub residual_motion_threshold: Option<f32>,
    pub window_ms: Option<u64>,
    pub grace_ms: Option<u64>,
}

/// `[lockout]`: the flat `lockout_<key>` fields.
#[derive(Debug, Deserialize, Clone, Default)]
pub struct LockoutSection {
    pub threshold: Option<u32>,
    pub base_delay_ms: Option<u64>,
    pub max_delay_ms: Option<u64>,
}

/// `[guards]`: when a face scan runs at all. Keys keep their flat names.
#[derive(Debug, Deserialize, Clone, Default)]
pub struct GuardsSection {
    pub seat_check: Option<bool>,
    pub abort_if_ssh: Option<bool>,
    pub abort_if_lid_closed: Option<bool>,
    pub start_delay_ms: Option<u64>,
    pub start_delay_scope: Option<String>,
    pub require_confirmation_elevation: Option<bool>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct FaceAuthConfig {
    /// Grouped spellings of the flat fields below. Folded into them by
    /// [`FaceAuthConfig::fold_sections`] straight after parsing, so everything
    /// downstream (accessors, the user overlay, validation) only sees flat fields.
    pub liveness: Option<LivenessSection>,
    pub lockout: Option<LockoutSection>,
    pub guards: Option<GuardsSection>,
    pub device: Option<String>,
    pub threshold: Option<f32>,
    pub model_path: Option<String>,
    pub embeddings_dir: Option<String>,
    pub capture_timeout_ms: Option<u64>,
    pub detector_model_path: Option<String>,
    pub detector_threshold: Option<f32>,
    pub scan_duration_ms: Option<u64>,
    pub liveness_grace_ms: Option<u64>,
    pub liveness_window_ms: Option<u64>,
    pub scan_interval_ms: Option<u64>,
    pub backend: Option<String>,
    pub npu_device: Option<String>,
    pub liveness_motion_threshold: Option<f32>,
    pub liveness_residual_motion_threshold: Option<f32>,
    pub min_face_size_ratio: Option<f32>,
    pub pinned_camera_path: Option<String>,
    pub pinned_camera_index: Option<u32>,
    pub lockout_threshold: Option<u32>,
    pub lockout_base_delay_ms: Option<u64>,
    pub lockout_max_delay_ms: Option<u64>,
    pub seal_embeddings: Option<bool>,
    pub bind_camera: Option<bool>,
    pub seat_check: Option<bool>,
    pub abort_if_ssh: Option<bool>,
    pub abort_if_lid_closed: Option<bool>,
    pub start_delay_ms: Option<u64>,
    pub start_delay_scope: Option<String>,
    pub require_confirmation_elevation: Option<bool>,
    pub update_check: Option<bool>,
    pub tray_idle_minutes: Option<u64>,
}

impl Default for FaceAuthConfig {
    fn default() -> Self {
        Self {
            liveness: None,
            lockout: None,
            guards: None,
            device: None,
            threshold: Some(0.6),
            model_path: None,
            embeddings_dir: None,
            capture_timeout_ms: Some(5000),
            detector_model_path: None,
            detector_threshold: Some(0.5),
            scan_duration_ms: Some(5000),
            liveness_grace_ms: None,
            liveness_window_ms: None,
            scan_interval_ms: Some(0),
            backend: None,
            npu_device: None,
            liveness_motion_threshold: None,
            liveness_residual_motion_threshold: None,
            min_face_size_ratio: None,
            pinned_camera_path: None,
            pinned_camera_index: None,
            lockout_threshold: None,
            lockout_base_delay_ms: None,
            lockout_max_delay_ms: None,
            seal_embeddings: None,
            bind_camera: None,
            seat_check: None,
            abort_if_ssh: None,
            abort_if_lid_closed: None,
            start_delay_ms: None,
            start_delay_scope: None,
            require_confirmation_elevation: None,
            update_check: None,
            tray_idle_minutes: None,
        }
    }
}

const USER_CONFIG_MAX_BYTES: u64 = 64 * 1024;

/// Read a file in a user's home as root, without letting a symlink aim the
/// read at a file the user can't open. `O_NOFOLLOW` covers the last component
/// only; the owner check catches a symlinked parent. `O_NONBLOCK` keeps a FIFO
/// from hanging PAM (pinned by
/// `tests::user_file_must_be_owned_by_the_user_and_not_a_symlink`).
fn read_user_file(path: &Path, owner_uid: u32) -> std::io::Result<String> {
    use std::io::{Error, ErrorKind, Read};
    use std::os::unix::fs::MetadataExt;
    let file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() {
        return Err(Error::new(ErrorKind::InvalidInput, "not a regular file"));
    }
    if meta.uid() != owner_uid {
        return Err(Error::new(ErrorKind::PermissionDenied, "not owned by the user"));
    }
    if meta.len() > USER_CONFIG_MAX_BYTES {
        return Err(Error::new(ErrorKind::InvalidData, "too large"));
    }
    let mut buf = String::new();
    file.take(USER_CONFIG_MAX_BYTES).read_to_string(&mut buf)?;
    Ok(buf)
}

/// Set `flat` from the grouped spelling unless it already has a value.
macro_rules! fold {
    ($section:expr, $($from:ident => $to:expr),+ $(,)?) => {
        $(if $to.is_none() { $to = $section.$from.take(); })+
    };
}

impl FaceAuthConfig {
    /// Move `[liveness]`, `[lockout]` and `[guards]` values into the flat
    /// fields. A flat key wins over its grouped spelling, so a `FACE_AUTH_*`
    /// variable or an older line still overrides the group. Within
    /// `[liveness]`, an explicit value wins over `preset`.
    ///
    /// Must run on every parsed config, the user's included: the overlay
    /// whitelist only looks at flat fields (pinned by
    /// `tests::grouped_user_keys_cannot_bypass_the_overlay`).
    pub fn fold_sections(&mut self) -> Result<()> {
        if let Some(mut s) = self.liveness.take() {
            fold!(s,
                motion_threshold => self.liveness_motion_threshold,
                residual_motion_threshold => self.liveness_residual_motion_threshold,
                window_ms => self.liveness_window_ms,
                grace_ms => self.liveness_grace_ms,
            );
            let (motion, residual) = match s.preset.as_deref() {
                None | Some("standard") => (0.01, 0.0),
                Some("off") => (0.0, 0.0),
                Some("strict") => (0.01, 0.3),
                Some(other) => bail!(
                    "liveness preset must be \"off\", \"standard\" or \"strict\", not {:?}",
                    other
                ),
            };
            if s.preset.is_some() {
                self.liveness_motion_threshold.get_or_insert(motion);
                self.liveness_residual_motion_threshold.get_or_insert(residual);
            }
        }
        if let Some(mut s) = self.lockout.take() {
            fold!(s,
                threshold => self.lockout_threshold,
                base_delay_ms => self.lockout_base_delay_ms,
                max_delay_ms => self.lockout_max_delay_ms,
            );
        }
        if let Some(mut s) = self.guards.take() {
            fold!(s,
                seat_check => self.seat_check,
                abort_if_ssh => self.abort_if_ssh,
                abort_if_lid_closed => self.abort_if_lid_closed,
                start_delay_ms => self.start_delay_ms,
                start_delay_scope => self.start_delay_scope,
                require_confirmation_elevation => self.require_confirmation_elevation,
            );
        }
        Ok(())
    }

    /// Full layered load: system file, then the calling user's file, then
    /// `FACE_AUTH_*` environment overrides.
    ///
    /// Every source here is writable by whoever runs the process, so this is
    /// for unprivileged tools only: the offline tools, and `face-enroll` when
    /// not root. The authentication path must use
    /// [`FaceAuthConfig::load_for_auth`], and anything running as root
    /// [`FaceAuthConfig::load_system`].
    pub fn load() -> Result<Self> {
        let mut builder = Config::builder();

        let system_config = PathBuf::from(SYSTEM_CONFIG_PATH);
        if system_config.exists() {
            builder = builder.add_source(File::from(system_config));
        }

        if let Some(config_dir) = dirs::config_dir() {
            let user_config = config_dir.join("face-auth.toml");
            if user_config.exists() {
                builder = builder.add_source(File::from(user_config));
            }
        }

        // Env values are strings; try_parsing coerces the numeric keys.
        builder = builder.add_source(Environment::with_prefix("FACE_AUTH").try_parsing(true));

        let mut config: FaceAuthConfig = builder.build()?.try_deserialize()?;
        config.fold_sections()?;
        config.validate()?;
        Ok(config)
    }

    /// Configuration for the PAM authentication path. Only the root-owned
    /// system file decides *what* is checked (camera, models, store); the
    /// target user's file may adjust comfort settings and only tighten
    /// thresholds; the environment is ignored. Anything running as the user
    /// could otherwise write a `~/.config/face-auth.toml` that turns their
    /// next `sudo` into root.
    pub fn load_for_auth(username: &str) -> Result<Self> {
        let mut config = Self::load_system()?;
        if let Some(overlay) = load_user_overlay(username) {
            config.apply_user_overlay(&overlay);
        }

        Ok(config)
    }

    /// `/etc/face-auth.toml` alone: no user file, no environment. What
    /// [`FaceAuthConfig::load_for_auth`] starts from before the user overlay.
    pub fn load_system() -> Result<Self> {
        let mut builder = Config::builder();
        let system_config = PathBuf::from(SYSTEM_CONFIG_PATH);
        if system_config.exists() {
            builder = builder.add_source(File::from(system_config));
        }
        let mut config: FaceAuthConfig = builder.build()?.try_deserialize()?;
        config.fold_sections().context("invalid system config")?;
        config.validate().context("invalid system config")?;
        Ok(config)
    }

    /// The text of a system config, parsed, folded and validated exactly as
    /// [`FaceAuthConfig::load_system`] reads the file. What the settings
    /// window's root helper checks a new `/etc/face-auth.toml` with.
    pub fn parse_system(text: &str) -> Result<Self> {
        let config = Self::from_toml(text)?;
        config.validate().context("invalid system config")?;
        Ok(config)
    }

    /// Parsed and folded, not validated: for showing a file's values, even
    /// one [`FaceAuthConfig::validate`] would refuse.
    pub fn from_toml(text: &str) -> Result<Self> {
        let mut config: FaceAuthConfig = Config::builder()
            .add_source(File::from_str(text, config::FileFormat::Toml))
            .build()?
            .try_deserialize()?;
        config.fold_sections().context("invalid system config")?;
        Ok(config)
    }

    /// What authentication uses for a user whose own file is `overlay`: the
    /// settings window shows it beside a user's values.
    pub fn with_user_overlay(mut self, overlay: &FaceAuthConfig) -> Self {
        self.apply_user_overlay(overlay);
        self
    }

    /// Merge the safe subset of a user's config over a system baseline:
    /// thresholds may only tighten, timing moves within bounds, and the camera
    /// must be an IR sensor. Everything else (models, store, camera pin,
    /// lockout, backend) is system policy (pinned by
    /// `tests::user_overlay_cannot_redirect_lookups`,
    /// `tests::user_overlay_cannot_weaken_threshold`,
    /// `tests::user_overlay_may_tighten_threshold`).
    fn apply_user_overlay(&mut self, overlay: &FaceAuthConfig) {
        if let Some(t) = overlay.threshold {
            if tightens(t, self.threshold(), &THRESHOLD_RANGE) {
                self.threshold = Some(t);
            } else {
                tracing::debug!(
                    requested = t,
                    floor = self.threshold(),
                    "ignoring user threshold: would weaken authentication"
                );
            }
        }
        self.detector_threshold =
            tightened(overlay.detector_threshold, self.detector_threshold(), &DETECTOR_THRESHOLD_RANGE)
                .or(self.detector_threshold);
        self.liveness_motion_threshold =
            tightened(overlay.liveness_motion_threshold, self.liveness_motion_threshold(), &LIVENESS_MOTION_RANGE)
                .or(self.liveness_motion_threshold);
        self.liveness_residual_motion_threshold = tightened(
            overlay.liveness_residual_motion_threshold,
            self.liveness_residual_motion_threshold(),
            &LIVENESS_MOTION_RANGE,
        )
        .or(self.liveness_residual_motion_threshold);
        self.min_face_size_ratio =
            tightened(overlay.min_face_size_ratio, self.min_face_size_ratio(), &MIN_FACE_SIZE_RANGE)
                .or(self.min_face_size_ratio);

        // Timing can't weaken a match decision.
        self.capture_timeout_ms = within(overlay.capture_timeout_ms, &CAPTURE_TIMEOUT_RANGE).or(self.capture_timeout_ms);
        self.scan_duration_ms = within(overlay.scan_duration_ms, &SCAN_DURATION_RANGE).or(self.scan_duration_ms);
        self.liveness_grace_ms = within(overlay.liveness_grace_ms, &LIVENESS_GRACE_RANGE).or(self.liveness_grace_ms);
        self.scan_interval_ms = within(overlay.scan_interval_ms, &SCAN_INTERVAL_RANGE).or(self.scan_interval_ms);

        // Only a real IR sensor here: unchecked, the setting could aim
        // authentication at any video source (pinned by
        // `tests::user_overlay_rejects_a_camera_that_is_not_an_ir_device`).
        if let Some(dev) = overlay.device.as_deref() {
            if crate::capture::is_ir_capture_device(dev) {
                self.device = Some(dev.to_string());
            } else {
                tracing::warn!(device = dev, "ignoring user camera: not an IR capture device");
            }
        }
    }

    pub fn validate(&self) -> Result<()> {
        let t = self.threshold();
        if !t.is_finite() || !THRESHOLD_RANGE.contains(&t) {
            bail!(
                "threshold {} outside safe range {}..={}",
                t,
                THRESHOLD_RANGE.start(),
                THRESHOLD_RANGE.end()
            );
        }
        let d = self.detector_threshold();
        if !d.is_finite() || !DETECTOR_THRESHOLD_RANGE.contains(&d) {
            bail!("detector_threshold {} outside safe range", d);
        }
        if !matches!(self.backend().as_str(), "tract" | "openvino") {
            bail!("backend must be \"tract\" or \"openvino\", not {:?}", self.backend());
        }
        if !is_valid_openvino_device(&self.npu_device()) {
            bail!(
                "npu_device must be \"auto\", \"NPU\", \"GPU\" (or \"GPU.N\") or \"CPU\", not {:?}",
                self.npu_device()
            );
        }
        let m = self.liveness_motion_threshold();
        if !m.is_finite() || !LIVENESS_MOTION_RANGE.contains(&m) {
            bail!("liveness_motion_threshold {} outside 0.0..=1.0", m);
        }
        let m = self.liveness_residual_motion_threshold();
        if !m.is_finite() || !LIVENESS_MOTION_RANGE.contains(&m) {
            bail!("liveness_residual_motion_threshold {} outside 0.0..=1.0", m);
        }
        let r = self.min_face_size_ratio();
        if !r.is_finite() || !MIN_FACE_SIZE_RANGE.contains(&r) {
            bail!("min_face_size_ratio {} outside 0.0..=0.75", r);
        }
        if !matches!(self.start_delay_scope().as_str(), "screen_lock" | "all") {
            bail!("start_delay_scope must be \"screen_lock\" or \"all\", not {:?}", self.start_delay_scope());
        }
        if !self.embeddings_dir().is_absolute() {
            bail!("embeddings_dir must be an absolute path");
        }
        Ok(())
    }

    /// The configured camera, else the best auto-detected IR sensor. No
    /// guess beyond that: the next node along is usually the RGB webcam, and
    /// capture accepts its YUYV, so an IR enrolment would be matched against
    /// colour frames. Failing here sends PAM straight to the password.
    pub fn device(&self) -> Result<String> {
        resolve_device(self.device.clone(), crate::capture::detect_ir_camera)
    }

    pub fn threshold(&self) -> f32 {
        self.threshold.unwrap_or(0.6)
    }

    pub fn model_path(&self) -> String {
        self.model_path
            .clone()
            .unwrap_or_else(|| crate::paths::DEFAULT_MODEL.to_string())
    }

    /// Identity stored with saved embeddings, so a changed `model_path` is a
    /// clear error rather than a comparison across two embedding spaces. File
    /// names only: the same model at another path is the same model. The
    /// detector is part of it, except `version-slim-320.onnx`: aligned faces
    /// give different embeddings (pinned by `tests::model_tag_is_the_file_name`).
    pub fn model_tag(&self) -> String {
        let name = |path: String| {
            Path::new(&path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(path)
        };
        let (model, detector) = (name(self.model_path()), name(self.detector_model_path()));
        if detector == LEGACY_DETECTOR {
            model
        } else {
            format!("{model}+{detector}")
        }
    }

    pub fn capture_timeout_ms(&self) -> i32 {
        self.capture_timeout_ms
            .unwrap_or(5000)
            .clamp(*CAPTURE_TIMEOUT_RANGE.start(), *CAPTURE_TIMEOUT_RANGE.end()) as i32
    }

    pub fn embeddings_dir(&self) -> PathBuf {
        self.embeddings_dir
            .clone()
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(DEFAULT_EMBEDDINGS_DIR))
    }

    /// SCRFD (`det_500m.onnx`) when installed, otherwise the original
    /// detector: an install that updated its binaries (`update.sh`) but not
    /// its models (`deploy.sh`) keeps working, and keeps its templates.
    pub fn detector_model_path(&self) -> String {
        self.detector_model_path.clone().unwrap_or_else(|| {
            let scrfd = format!("{MODEL_DIR}/{DEFAULT_DETECTOR}");
            if Path::new(&scrfd).exists() {
                scrfd
            } else {
                format!("{MODEL_DIR}/{LEGACY_DETECTOR}")
            }
        })
    }

    pub fn detector_threshold(&self) -> f32 {
        self.detector_threshold.unwrap_or(0.5)
    }

    pub fn scan_duration_ms(&self) -> u64 {
        self.scan_duration_ms
            .unwrap_or(5000)
            .clamp(*SCAN_DURATION_RANGE.start(), *SCAN_DURATION_RANGE.end())
    }

    /// How much longer a scan keeps going, once, when a face has matched but
    /// hasn't yet moved enough for motion liveness. Never applies to a scan
    /// that didn't match, so an unattended `sudo` still ends on time. Zero
    /// disables it.
    pub fn liveness_grace_ms(&self) -> u64 {
        self.liveness_grace_ms
            .unwrap_or(4000)
            .clamp(*LIVENESS_GRACE_RANGE.start(), *LIVENESS_GRACE_RANGE.end())
    }

    /// How far back, at most, `liveness_motion_threshold` looks for the
    /// frame it compares against: the oldest face frame of the scan within
    /// this window. A face held still barely changes between consecutive
    /// frames (~130 ms apart) but drifts measurably over a second; a mounted
    /// photo doesn't change against any frame. Zero compares consecutive
    /// frames only. System policy: a longer window is a looser gate.
    pub fn liveness_window_ms(&self) -> u64 {
        self.liveness_window_ms
            .unwrap_or(1000)
            .clamp(*LIVENESS_WINDOW_RANGE.start(), *LIVENESS_WINDOW_RANGE.end())
    }

    /// Extra delay between scan attempts. Zero because the camera already
    /// paces the loop.
    pub fn scan_interval_ms(&self) -> u64 {
        self.scan_interval_ms
            .unwrap_or(0)
            .clamp(*SCAN_INTERVAL_RANGE.start(), *SCAN_INTERVAL_RANGE.end())
    }
}

impl FaceAuthConfig {
    /// Inference backend: "tract" (default, pure-Rust CPU) or "openvino"
    /// (needs a build with the `npu` feature; runs on `npu_device()`).
    pub fn backend(&self) -> String {
        self.backend.clone().unwrap_or_else(|| "tract".to_string())
    }

    /// OpenVINO device when `backend() == "openvino"`: "auto" (default; picks
    /// NPU, then GPU, then CPU), "NPU", "GPU" (or "GPU.N"), or "CPU".
    pub fn npu_device(&self) -> String {
        self.npu_device.clone().unwrap_or_else(|| "auto".to_string())
    }

    /// Minimum fraction of face-patch pixels that must change between a face
    /// frame and the oldest one within `liveness_window_ms` before a match is
    /// accepted. See `preprocess::motion_profile`'s `total`. Zero disables it.
    pub fn liveness_motion_threshold(&self) -> f32 {
        self.liveness_motion_threshold.unwrap_or(0.01)
    }

    /// Minimum `local` motion (`preprocess::MotionProfile`) on the frame that
    /// passes `liveness_motion_threshold`: stops a photo moved by hand. Off
    /// (zero) by default: a still face may not blink within one scan,
    /// especially behind glasses glare.
    pub fn liveness_residual_motion_threshold(&self) -> f32 {
        self.liveness_residual_motion_threshold.unwrap_or(0.0)
    }

    /// Smallest accepted face, as the larger side of its box over the same
    /// side of the frame. Zero disables the check.
    pub fn min_face_size_ratio(&self) -> f32 {
        self.min_face_size_ratio.unwrap_or(0.0)
    }

    /// How long a screen locker must have been running before face-auth scans.
    /// Zero disables it.
    pub fn start_delay_ms(&self) -> u64 {
        self.start_delay_ms
            .unwrap_or(2000)
            .clamp(*START_DELAY_RANGE.start(), *START_DELAY_RANGE.end())
    }

    /// `"screen_lock"` (default) delays only lockers; `"all"` also delays
    /// login and elevation.
    pub fn start_delay_scope(&self) -> String {
        self.start_delay_scope.clone().unwrap_or_else(|| "screen_lock".to_string())
    }

    /// The start delay that applies to `surface`.
    pub fn start_delay_for(&self, surface: crate::environment::Surface) -> std::time::Duration {
        let applies = self.start_delay_scope() == "all"
            || surface == crate::environment::Surface::ScreenLock;
        std::time::Duration::from_millis(if applies { self.start_delay_ms() } else { 0 })
    }

    /// Whether a face match for sudo, su or polkit must be confirmed with Enter
    /// on the terminal before it counts. Default off.
    pub fn require_confirmation_for(&self, surface: crate::environment::Surface) -> bool {
        surface == crate::environment::Surface::Elevation
            && self.require_confirmation_elevation.unwrap_or(false)
    }

    /// If `pin-camera.sh` has pinned a camera, check that `device()` still
    /// resolves to that exact bus path and V4L2 index before trusting a frame.
    ///
    /// This is the enforcement point. The udev rule keeps `/dev/face-auth-ir`
    /// pointed at the right hardware, but this re-derives the identity from
    /// sysfs on every call and fails closed on any mismatch, independent of
    /// that rule. VID/PID is deliberately not compared: any device can claim
    /// it. A no-op until a camera is pinned.
    pub fn verify_pinned_camera(&self) -> Result<()> {
        if !self.has_camera_pin() {
            return Ok(());
        }
        self.verify_pinned_device(&self.device()?)
    }

    /// Whether either half of the pin is set. Half a pin still counts, so a
    /// lost line in the file fails closed rather than unpinning.
    pub fn has_camera_pin(&self) -> bool {
        self.pinned_camera_path.is_some() || self.pinned_camera_index.is_some()
    }

    /// [`FaceAuthConfig::verify_pinned_camera`] for a `device()` already
    /// resolved: auto-detection opens every candidate camera (pinned by
    /// `tests::half_a_camera_pin_is_refused`).
    pub fn verify_pinned_device(&self, device: &str) -> Result<()> {
        if !self.has_camera_pin() {
            return Ok(());
        }
        let (Some(pinned_path), Some(pinned_index)) =
            (self.pinned_camera_path.as_deref(), self.pinned_camera_index)
        else {
            bail!(
                "the camera pin needs both pinned_camera_path and pinned_camera_index; re-run \
                 vinoauthface-pin-camera, or remove both to unpin"
            );
        };

        let path = crate::capture::device_bus_path(device)?;
        let index = crate::capture::device_capture_index(device)?;
        if path != pinned_path || index != pinned_index {
            bail!(
                "camera identity mismatch: pinned to {pinned_path} (index {pinned_index}), but \
                 {device} resolves to {path} (index {index}); refusing to trust its frames. \
                 If you replaced or moved the hardware on purpose, re-run vinoauthface-pin-camera."
            );
        }
        Ok(())
    }

    /// Refuse to authenticate from a camera the user didn't enrol on, by USB
    /// vendor:product ID. See `cameras`. System policy: a user must not be
    /// able to switch it off.
    pub fn bind_camera(&self) -> bool {
        self.bind_camera.unwrap_or(true)
    }

    /// Whether `vinoauthface doctor` and the tray may ask GitHub for the newest
    /// release. Default off; never consulted by the authentication path.
    pub fn update_check(&self) -> bool {
        self.update_check.unwrap_or(false)
    }

    /// Minutes with nothing happening before the tray icon hides itself;
    /// 0 keeps it in view. Default 30. Read by the tray only, from the merged
    /// system and user config.
    pub fn tray_idle_minutes(&self) -> u64 {
        self.tray_idle_minutes.unwrap_or(30)
    }

    /// Only authenticate the user who owns the active seat0 session. See
    /// `seat::check`. Default off: it refuses root as the target (sudo's
    /// `targetpw`, polkit set to ask for root), which some installs rely on.
    pub fn seat_check(&self) -> bool {
        self.seat_check.unwrap_or(false)
    }

    /// Skip the scan when face-auth runs under an SSH session. See
    /// `environment::under_ssh`. Default on: sudo doesn't set `PAM_RHOST`, so
    /// without this a `sudo` typed over SSH scans the camera at the desk.
    pub fn abort_if_ssh(&self) -> bool {
        self.abort_if_ssh.unwrap_or(true)
    }

    /// Skip the scan when the lid is closed and the camera is built in. See
    /// `environment::lid_closed`.
    pub fn abort_if_lid_closed(&self) -> bool {
        self.abort_if_lid_closed.unwrap_or(false)
    }

    /// Seal new templates to the TPM, and refuse plaintext ones on load (the
    /// downgrade guard). Off by default: the unseal sits on the auth path and
    /// needs systemd 256+. System policy only.
    pub fn seal_embeddings(&self) -> bool {
        self.seal_embeddings.unwrap_or(false)
    }

    pub fn lockout_policy(&self) -> crate::lockout::LockoutPolicy {
        let d = crate::lockout::LockoutPolicy::default();
        crate::lockout::LockoutPolicy {
            threshold: self.lockout_threshold.unwrap_or(d.threshold).max(1),
            base_delay_ms: self.lockout_base_delay_ms.unwrap_or(d.base_delay_ms),
            max_delay_ms: self.lockout_max_delay_ms.unwrap_or(d.max_delay_ms),
            max_tarpit_ms: d.max_tarpit_ms,
        }
    }
}

fn is_valid_openvino_device(device: &str) -> bool {
    if device.eq_ignore_ascii_case("auto")
        || device.eq_ignore_ascii_case("NPU")
        || device.eq_ignore_ascii_case("GPU")
        || device.eq_ignore_ascii_case("CPU")
    {
        return true;
    }
    if let Some((prefix, idx)) = device.split_once('.') {
        return prefix.eq_ignore_ascii_case("GPU")
            && !idx.is_empty()
            && idx.bytes().all(|b| b.is_ascii_digit());
    }
    false
}

fn resolve_device(configured: Option<String>, detect: impl FnOnce() -> Option<String>) -> Result<String> {
    configured
        .or_else(detect)
        .ok_or_else(|| crate::error::FaceAuthError::NoCamera.into())
}

/// Read `~/.config/face-auth.toml` for the account being authenticated.
///
/// Resolved through NSS rather than `$HOME`, which under `pam_exec` belongs to
/// whoever invoked the stack rather than to the target user. Any failure is
/// non-fatal: the system configuration alone is a valid setup.
fn load_user_overlay(username: &str) -> Option<FaceAuthConfig> {
    let info = user::lookup(username)
        .map_err(|e| tracing::debug!("no passwd entry for '{username}': {e}"))
        .ok()?;

    let path = info.home.join(".config/face-auth.toml");
    let contents = read_user_file(&path, info.uid)
        .map_err(|e| tracing::debug!("no usable user config at {}: {e}", path.display()))
        .ok()?;

    // Not the parse error: it quotes the line, and on the set-group-ID
    // lock-screen path the caller reads our stderr.
    match toml::from_str::<FaceAuthConfig>(&contents)
        .map_err(anyhow::Error::from)
        .and_then(|mut cfg| cfg.fold_sections().map(|()| cfg))
    {
        Ok(cfg) => Some(cfg),
        Err(_) => {
            tracing::warn!("ignoring malformed user config {}", path.display());
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_file_must_be_owned_by_the_user_and_not_a_symlink() {
        let dir = std::env::temp_dir().join(format!("face-auth-cfg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("face-auth.toml");
        std::fs::write(&file, "threshold = 0.7\n").unwrap();
        let link = dir.join("link.toml");
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink(&file, &link).unwrap();
        let me = unsafe { libc::getuid() };

        assert!(read_user_file(&file, me).is_ok());
        assert_eq!(
            read_user_file(&file, me.wrapping_add(1)).unwrap_err().kind(),
            std::io::ErrorKind::PermissionDenied,
            "a file owned by someone else must not be read on the user's behalf"
        );
        assert!(read_user_file(&link, me).is_err(), "symlink must not be followed");

        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn no_camera_is_an_error_not_a_guess() {
        assert!(resolve_device(None, || None).is_err(), "must not fall back to /dev/video0");
        assert_eq!(resolve_device(None, || Some("/dev/video2".into())).unwrap(), "/dev/video2");
        let set = resolve_device(Some("/dev/face-auth-ir".into()), || panic!("set device skips detection"));
        assert_eq!(set.unwrap(), "/dev/face-auth-ir");
    }

    fn system_baseline() -> FaceAuthConfig {
        FaceAuthConfig {
            threshold: Some(0.6),
            detector_threshold: Some(0.5),
            embeddings_dir: Some(DEFAULT_EMBEDDINGS_DIR.to_string()),
            device: Some("/dev/video3".to_string()),
            model_path: Some(crate::paths::DEFAULT_MODEL.to_string()),
            ..FaceAuthConfig::default()
        }
    }

    #[test]
    fn user_overlay_cannot_weaken_threshold() {
        let mut cfg = system_baseline();
        let overlay = FaceAuthConfig {
            threshold: Some(0.1),
            ..FaceAuthConfig::default()
        };
        cfg.apply_user_overlay(&overlay);
        assert_eq!(
            cfg.threshold(),
            0.6,
            "user must not be able to relax matching"
        );
    }

    #[test]
    fn user_overlay_may_only_raise_liveness_threshold() {
        let mut cfg = system_baseline();
        cfg.apply_user_overlay(&FaceAuthConfig {
            liveness_motion_threshold: Some(0.0),
            ..FaceAuthConfig::default()
        });
        assert_eq!(cfg.liveness_motion_threshold(), 0.01);

        cfg.apply_user_overlay(&FaceAuthConfig {
            liveness_motion_threshold: Some(0.05),
            ..FaceAuthConfig::default()
        });
        assert_eq!(cfg.liveness_motion_threshold(), 0.05);
    }

    #[test]
    fn user_overlay_may_only_raise_residual_motion_threshold() {
        let mut cfg = FaceAuthConfig {
            liveness_residual_motion_threshold: Some(0.2),
            ..system_baseline()
        };
        cfg.apply_user_overlay(&FaceAuthConfig {
            liveness_residual_motion_threshold: Some(0.0),
            ..FaceAuthConfig::default()
        });
        assert_eq!(cfg.liveness_residual_motion_threshold(), 0.2);

        cfg.apply_user_overlay(&FaceAuthConfig {
            liveness_residual_motion_threshold: Some(0.3),
            ..FaceAuthConfig::default()
        });
        assert_eq!(cfg.liveness_residual_motion_threshold(), 0.3);
    }

    fn parse(toml_src: &str) -> FaceAuthConfig {
        let mut cfg: FaceAuthConfig = toml::from_str(toml_src).unwrap();
        cfg.fold_sections().unwrap();
        cfg
    }

    #[test]
    fn ssh_guard_is_on_by_default() {
        assert!(FaceAuthConfig::default().abort_if_ssh());
        assert!(!parse("guards.abort_if_ssh = false\n").abort_if_ssh());
    }

    #[test]
    fn grouped_keys_fold_into_the_flat_fields() {
        let cfg = parse(
            "liveness.motion_threshold = 0.05\n\
             liveness.grace_ms = 1234\n\
             lockout.threshold = 3\n\
             guards.start_delay_ms = 100\n\
             guards.seat_check = true\n",
        );
        assert_eq!(cfg.liveness_motion_threshold(), 0.05);
        assert_eq!(cfg.liveness_grace_ms(), 1234);
        assert_eq!(cfg.lockout_threshold, Some(3));
        assert_eq!(cfg.start_delay_ms, Some(100));
        assert!(cfg.seat_check());
    }

    #[test]
    fn table_headers_and_dotted_keys_are_the_same() {
        let cfg = parse("[liveness]\nmotion_threshold = 0.05\n");
        assert_eq!(cfg.liveness_motion_threshold(), 0.05);
    }

    #[test]
    fn a_flat_key_wins_over_its_group() {
        let cfg = parse("liveness_motion_threshold = 0.2\nliveness.motion_threshold = 0.05\n");
        assert_eq!(cfg.liveness_motion_threshold(), 0.2);
    }

    #[test]
    fn liveness_presets() {
        let of = |p: &str| {
            let c = parse(&format!("liveness.preset = \"{p}\"\n"));
            (c.liveness_motion_threshold(), c.liveness_residual_motion_threshold())
        };
        assert_eq!(of("off"), (0.0, 0.0));
        assert_eq!(of("standard"), (0.01, 0.0));
        assert_eq!(of("strict"), (0.01, 0.3));
    }

    #[test]
    fn an_explicit_liveness_value_beats_the_preset() {
        let cfg = parse("liveness.preset = \"strict\"\nliveness.residual_motion_threshold = 0.1\n");
        assert_eq!(cfg.liveness_residual_motion_threshold(), 0.1);
        assert_eq!(cfg.liveness_motion_threshold(), 0.01);
    }

    #[test]
    fn unknown_liveness_preset_is_an_error() {
        let mut cfg: FaceAuthConfig = toml::from_str("liveness.preset = \"lax\"\n").unwrap();
        assert!(cfg.fold_sections().is_err());
    }

    #[test]
    fn grouped_user_keys_cannot_bypass_the_overlay() {
        let mut cfg = FaceAuthConfig {
            liveness_motion_threshold: Some(0.05),
            ..system_baseline()
        };
        cfg.apply_user_overlay(&parse("liveness.preset = \"off\"\n"));
        assert_eq!(cfg.liveness_motion_threshold(), 0.05, "preset off must not relax the system value");
        assert_eq!(cfg.liveness_residual_motion_threshold(), 0.0);

        cfg.apply_user_overlay(&parse("liveness.preset = \"strict\"\n"));
        assert_eq!(cfg.liveness_residual_motion_threshold(), 0.3, "a user may tighten through a preset");

        let before = (cfg.lockout_threshold, cfg.seat_check, cfg.start_delay_ms);
        cfg.apply_user_overlay(&parse(
            "lockout.threshold = 999\nguards.seat_check = false\nguards.start_delay_ms = 0\n",
        ));
        assert_eq!(before, (cfg.lockout_threshold, cfg.seat_check, cfg.start_delay_ms));
    }

    #[test]
    fn user_overlay_may_only_raise_min_face_size() {
        let mut cfg = system_baseline();
        cfg.min_face_size_ratio = Some(0.2);
        cfg.apply_user_overlay(&FaceAuthConfig {
            min_face_size_ratio: Some(0.1),
            ..FaceAuthConfig::default()
        });
        assert_eq!(cfg.min_face_size_ratio(), 0.2);

        cfg.apply_user_overlay(&FaceAuthConfig {
            min_face_size_ratio: Some(0.3),
            ..FaceAuthConfig::default()
        });
        assert_eq!(cfg.min_face_size_ratio(), 0.3);
    }

    #[test]
    fn start_delay_applies_to_lockers_by_default() {
        use crate::environment::Surface;
        let cfg = FaceAuthConfig::default();
        assert_eq!(cfg.start_delay_for(Surface::ScreenLock).as_millis(), 2000);
        assert_eq!(cfg.start_delay_for(Surface::Elevation).as_millis(), 0);
        assert_eq!(cfg.start_delay_for(Surface::Login).as_millis(), 0);
    }

    #[test]
    fn start_delay_scope_all_covers_every_surface() {
        use crate::environment::Surface;
        let cfg = FaceAuthConfig {
            start_delay_scope: Some("all".into()),
            ..FaceAuthConfig::default()
        };
        assert_eq!(cfg.start_delay_for(Surface::Elevation).as_millis(), 2000);
    }

    #[test]
    fn start_delay_zero_disables_and_is_bounded() {
        use crate::environment::Surface;
        let off = FaceAuthConfig { start_delay_ms: Some(0), ..FaceAuthConfig::default() };
        assert_eq!(off.start_delay_for(Surface::ScreenLock).as_millis(), 0);
        let huge = FaceAuthConfig { start_delay_ms: Some(999_999), ..FaceAuthConfig::default() };
        assert_eq!(huge.start_delay_ms(), 10_000);
    }

    #[test]
    fn confirmation_is_opt_in_for_elevation_and_system_policy() {
        use crate::environment::Surface;
        let mut cfg = system_baseline();
        assert!(!cfg.require_confirmation_for(Surface::Elevation));
        cfg.require_confirmation_elevation = Some(true);
        assert!(cfg.require_confirmation_for(Surface::Elevation));
        assert!(!cfg.require_confirmation_for(Surface::ScreenLock));
        assert!(!cfg.require_confirmation_for(Surface::Login));
        cfg.apply_user_overlay(&FaceAuthConfig {
            require_confirmation_elevation: Some(false),
            ..FaceAuthConfig::default()
        });
        assert!(cfg.require_confirmation_for(Surface::Elevation));
    }

    #[test]
    fn user_overlay_cannot_change_start_delay() {
        let mut cfg = system_baseline();
        cfg.apply_user_overlay(&FaceAuthConfig {
            start_delay_ms: Some(0),
            start_delay_scope: Some("all".into()),
            ..FaceAuthConfig::default()
        });
        assert_eq!(cfg.start_delay_ms(), 2000);
        assert_eq!(cfg.start_delay_scope(), "screen_lock");
    }

    #[test]
    fn user_overlay_may_tighten_threshold() {
        let mut cfg = system_baseline();
        let overlay = FaceAuthConfig {
            threshold: Some(0.8),
            ..FaceAuthConfig::default()
        };
        cfg.apply_user_overlay(&overlay);
        assert_eq!(cfg.threshold(), 0.8);
    }

    #[test]
    fn user_overlay_cannot_redirect_lookups() {
        let mut cfg = system_baseline();
        let overlay = FaceAuthConfig {
            embeddings_dir: Some("/home/mallory/faces".to_string()),
            model_path: Some("/home/mallory/evil.onnx".to_string()),
            detector_model_path: Some("/home/mallory/evil2.onnx".to_string()),
            lockout_threshold: Some(u32::MAX),
            pinned_camera_path: Some("/sys/devices/evil".to_string()),
            pinned_camera_index: Some(9),
            seal_embeddings: Some(false),
            liveness_window_ms: Some(2000),
            bind_camera: Some(false),
            ..FaceAuthConfig::default()
        };
        cfg.seal_embeddings = Some(true);
        cfg.apply_user_overlay(&overlay);
        assert!(cfg.seal_embeddings(), "a user must not lift the downgrade guard");
        assert_eq!(cfg.embeddings_dir(), PathBuf::from(DEFAULT_EMBEDDINGS_DIR));
        assert!(cfg.model_path().starts_with(crate::paths::SHARE_DIR));
        assert!(cfg.detector_model_path().starts_with(crate::paths::SHARE_DIR));
        assert_eq!(cfg.lockout_policy().threshold, 5);
        assert!(cfg.pinned_camera_path.is_none() && cfg.pinned_camera_index.is_none());
        assert_eq!(cfg.liveness_window_ms(), 1000, "a longer window is a looser liveness gate");
        assert!(cfg.bind_camera(), "a user must not unbind their camera");
    }

    #[test]
    fn user_overlay_rejects_a_camera_that_is_not_an_ir_device() {
        let mut cfg = system_baseline();
        let overlay = FaceAuthConfig {
            device: Some("/dev/video99".to_string()),
            ..FaceAuthConfig::default()
        };
        cfg.apply_user_overlay(&overlay);
        assert_eq!(cfg.device, Some("/dev/video3".to_string()));

        for bogus in ["/etc/passwd", "../dev/video0", "/dev/../etc/passwd", "video0"] {
            let mut cfg = system_baseline();
            cfg.apply_user_overlay(&FaceAuthConfig {
                device: Some(bogus.to_string()),
                ..FaceAuthConfig::default()
            });
            assert_eq!(cfg.device, Some("/dev/video3".to_string()), "accepted {bogus}");
        }
    }

    #[test]
    fn user_overlay_honours_timing_within_bounds() {
        let mut cfg = system_baseline();
        let overlay = FaceAuthConfig {
            scan_duration_ms: Some(8000),
            scan_interval_ms: Some(999_999),
            liveness_grace_ms: Some(2000),
            ..FaceAuthConfig::default()
        };
        cfg.apply_user_overlay(&overlay);
        assert_eq!(cfg.scan_duration_ms(), 8000);
        assert_eq!(cfg.scan_interval_ms(), 0, "out-of-range value ignored");
        assert_eq!(cfg.liveness_grace_ms(), 2000);

        cfg.apply_user_overlay(&FaceAuthConfig {
            liveness_grace_ms: Some(60_000),
            ..FaceAuthConfig::default()
        });
        assert_eq!(cfg.liveness_grace_ms(), 2000, "out-of-range value ignored");
    }

    #[test]
    fn user_overlay_may_only_raise_detector_threshold() {
        let mut cfg = system_baseline();
        cfg.apply_user_overlay(&FaceAuthConfig {
            detector_threshold: Some(0.1),
            ..FaceAuthConfig::default()
        });
        assert_eq!(cfg.detector_threshold(), 0.5);

        cfg.apply_user_overlay(&FaceAuthConfig {
            detector_threshold: Some(0.7),
            ..FaceAuthConfig::default()
        });
        assert_eq!(cfg.detector_threshold(), 0.7);
    }

    #[test]
    fn user_overlay_capture_timeout_must_be_within_bounds() {
        let mut cfg = system_baseline();
        let before = cfg.capture_timeout_ms();
        cfg.apply_user_overlay(&FaceAuthConfig {
            capture_timeout_ms: Some(50),
            ..FaceAuthConfig::default()
        });
        assert_eq!(cfg.capture_timeout_ms(), before, "below the range is ignored");

        cfg.apply_user_overlay(&FaceAuthConfig {
            capture_timeout_ms: Some(5000),
            ..FaceAuthConfig::default()
        });
        assert_eq!(cfg.capture_timeout_ms(), 5000);
    }

    #[test]
    fn tightens_accepts_equal_or_stricter_values_in_range() {
        assert!(tightens(0.6, 0.6, &THRESHOLD_RANGE));
        assert!(tightens(0.9, 0.6, &THRESHOLD_RANGE));
        assert!(tightens(1.0, 0.6, &THRESHOLD_RANGE));
    }

    #[test]
    fn tightens_rejects_looser_out_of_range_and_non_finite_values() {
        assert!(!tightens(0.59, 0.6, &THRESHOLD_RANGE));
        assert!(!tightens(1.1, 0.6, &THRESHOLD_RANGE));
        assert!(!tightens(f32::NAN, 0.6, &THRESHOLD_RANGE));
        assert!(!tightens(f32::INFINITY, 0.6, &THRESHOLD_RANGE));
    }

    #[test]
    fn tightened_and_within_pass_none_through_as_none() {
        assert_eq!(tightened(None, 0.6, &THRESHOLD_RANGE), None);
        assert_eq!(tightened(Some(0.7), 0.6, &THRESHOLD_RANGE), Some(0.7));
        assert_eq!(tightened(Some(0.5), 0.6, &THRESHOLD_RANGE), None);
        assert_eq!(within(None, &SCAN_INTERVAL_RANGE), None);
        assert_eq!(within(Some(5000), &SCAN_INTERVAL_RANGE), Some(5000));
        assert_eq!(within(Some(5001), &SCAN_INTERVAL_RANGE), None);
    }

    #[test]
    fn validate_rejects_permissive_threshold() {
        let cfg = FaceAuthConfig {
            threshold: Some(0.0),
            ..FaceAuthConfig::default()
        };
        assert!(cfg.validate().is_err());

        let cfg = FaceAuthConfig {
            threshold: Some(f32::NAN),
            ..FaceAuthConfig::default()
        };
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn validate_rejects_relative_embeddings_dir() {
        let cfg = FaceAuthConfig {
            embeddings_dir: Some("relative/path".to_string()),
            ..FaceAuthConfig::default()
        };
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn empty_config_deserialises_to_all_defaults() {
        // What load_for_auth builds with no /etc/face-auth.toml.
        let cfg: FaceAuthConfig = Config::builder().build().unwrap().try_deserialize().unwrap();
        assert!(cfg.validate().is_ok());
        assert_eq!(cfg.threshold(), 0.6);
        assert_eq!(cfg.embeddings_dir(), PathBuf::from(DEFAULT_EMBEDDINGS_DIR));
    }

    #[test]
    fn model_tag_is_the_file_name() {
        let cfg = FaceAuthConfig {
            model_path: Some("/opt/models/w600k_r50.onnx".to_string()),
            ..FaceAuthConfig::default()
        };
        let slim = |model: &str| FaceAuthConfig {
            model_path: Some(model.to_string()),
            detector_model_path: Some(format!("/opt/models/{LEGACY_DETECTOR}")),
            ..FaceAuthConfig::default()
        };
        assert_eq!(slim("/opt/models/w600k_r50.onnx").model_tag(), "w600k_r50.onnx");
        assert_eq!(slim("/usr/local/share/face-auth/w600k_mbf.onnx").model_tag(), "w600k_mbf.onnx");
        let scrfd = FaceAuthConfig {
            detector_model_path: Some(format!("/opt/models/{DEFAULT_DETECTOR}")),
            ..cfg
        };
        assert_eq!(scrfd.model_tag(), "w600k_r50.onnx+det_500m.onnx", "aligned embeddings differ");
    }

    #[test]
    fn unpinned_camera_is_not_checked() {
        assert!(FaceAuthConfig::default().verify_pinned_camera().is_ok());
    }

    #[test]
    fn half_a_camera_pin_is_refused() {
        let path_only = FaceAuthConfig {
            pinned_camera_path: Some("/sys/devices/pci0000:00/usb3/3-7/3-7:1.2".to_string()),
            ..FaceAuthConfig::default()
        };
        let index_only = FaceAuthConfig { pinned_camera_index: Some(0), ..FaceAuthConfig::default() };
        for cfg in [path_only, index_only] {
            let err = cfg.verify_pinned_device("/dev/video0").unwrap_err();
            assert!(err.to_string().contains("needs both"), "{err}");
        }
    }

    #[test]
    fn pinned_camera_fails_closed_when_it_cannot_be_resolved() {
        let cfg = FaceAuthConfig {
            device: Some("/dev/video-does-not-exist".to_string()),
            pinned_camera_path: Some("/sys/devices/pci0000:00/usb3/3-7/3-7:1.2".to_string()),
            pinned_camera_index: Some(0),
            ..FaceAuthConfig::default()
        };
        assert!(cfg.verify_pinned_camera().is_err());
    }

    #[test]
    fn validate_rejects_unknown_backend() {
        let cfg = FaceAuthConfig { backend: Some("cuda".to_string()), ..FaceAuthConfig::default() };
        assert!(cfg.validate().is_err());
        let cfg = FaceAuthConfig { backend: Some("openvino".to_string()), ..FaceAuthConfig::default() };
        assert!(cfg.validate().is_ok());
    }

    #[test]
    fn validate_checks_npu_device_and_defaults_to_auto() {
        assert_eq!(FaceAuthConfig::default().npu_device(), "auto");
        for valid in ["auto", "AUTO", "NPU", "npu", "GPU", "gpu", "GPU.0", "GPU.1", "CPU", "cpu"] {
            let cfg = FaceAuthConfig { npu_device: Some(valid.to_string()), ..FaceAuthConfig::default() };
            assert!(cfg.validate().is_ok(), "expected {valid:?} to be valid");
        }
        for invalid in ["", "cuda", "TPU", "GPU.", "GPU.abc", "NPU.0"] {
            let cfg = FaceAuthConfig { npu_device: Some(invalid.to_string()), ..FaceAuthConfig::default() };
            assert!(cfg.validate().is_err(), "expected {invalid:?} to be rejected");
        }
    }

    /// Every key the shipped example sets or documents must parse, through
    /// both paths that read TOML: the `toml` crate (the PAM user overlay) and
    /// the `config` crate (face-enroll and the tools). Uncommenting the
    /// documented keys also catches the example drifting from the struct.
    #[test]
    fn example_config_parses_through_both_loaders() {
        let raw = include_str!("../../../config/face-auth.toml.example");
        let uncommented: String = raw
            .lines()
            .map(|l| match l.strip_prefix("# ") {
                Some(rest) if rest.split_once(" = ").is_some_and(|(k, _)| {
                    !k.is_empty() && k.chars().all(|c| c.is_ascii_lowercase() || c == '_' || c == '.')
                }) => rest.split(" #").next().unwrap_or(rest).to_string(),
                _ => l.to_string(),
            })
            .collect::<Vec<_>>()
            .join("\n");

        for text in [raw, uncommented.as_str()] {
            let mut via_toml: FaceAuthConfig = toml::from_str(text).expect("toml crate parses example");
            via_toml.fold_sections().expect("example groups fold");
            via_toml.validate().expect("example is valid");
            let mut via_config: FaceAuthConfig = Config::builder()
                .add_source(config::File::from_str(text, config::FileFormat::Toml))
                .build()
                .unwrap()
                .try_deserialize()
                .expect("config crate parses example");
            via_config.fold_sections().expect("example groups fold");
            assert_eq!(via_config.threshold(), via_toml.threshold());
            assert_eq!(
                via_config.liveness_motion_threshold(),
                via_toml.liveness_motion_threshold()
            );
        }

        let mut full: FaceAuthConfig = toml::from_str(&uncommented).unwrap();
        full.fold_sections().unwrap();
        assert!(full.pinned_camera_index.is_some() && full.lockout_threshold.is_some());
        assert_eq!(full.backend(), "tract");
    }

    #[test]
    fn defaults_are_valid() {
        assert!(FaceAuthConfig::default().validate().is_ok());
    }
}
