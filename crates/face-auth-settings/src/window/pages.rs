//! The pages, one method each.

use super::*;

// What the sliders offer: narrower than what the config accepts, whose far ends
// stop face unlock from working.
const DETECTION: RangeInclusive<f64> = 0.3..=0.8;
const FACE_SIZE: RangeInclusive<f64> = 0.0..=50.0;
const MOTION: RangeInclusive<f64> = 0.0..=0.1;
const SCAN_TIME: RangeInclusive<f64> = 2.0..=15.0;
const CAMERA_TIMEOUT: RangeInclusive<f64> = 1.0..=10.0;
const PAUSE: RangeInclusive<f64> = 0.0..=1.0;
const FAILURES: RangeInclusive<f64> = 1.0..=10.0;
const COOLDOWN: RangeInclusive<f64> = 1.0..=30.0;

/// Between what strangers and photos score (under 0.6) and what an enrolled
/// face does (from about 0.76 with `mbf`, 0.83 with `r50`).
const MATCHES: [(f64, &str); 3] = [(0.6, "Standard"), (0.65, "Strict"), (0.7, "Very strict")];

/// The strict preset's: moved photos peak around 0.2, blinks reach 0.3 to 0.6.
const NON_RIGID: f64 = 0.3;

/// Each page's drawer, with what the keys mean unset.
const MATCHING_DRAWER: [(Key, f64); 5] = [
    (keys::MIN_FACE_SIZE_RATIO, 0.0),
    (keys::DETECTOR_THRESHOLD, 0.5),
    (keys::LIVENESS_GRACE_MS, 4000.0),
    (keys::CAPTURE_TIMEOUT_MS, 5000.0),
    (keys::SCAN_INTERVAL_MS, 0.0),
];
const LIVENESS_DRAWER: [(Key, f64); 3] = [
    (keys::LIVENESS_MOTION, 0.01),
    (keys::LIVENESS_RESIDUAL, 0.0),
    (keys::LIVENESS_WINDOW_MS, 1000.0),
];
const LOCKOUT_DRAWER: [(Key, f64); 2] = [
    (keys::LOCKOUT_BASE_DELAY_MS, 2000.0),
    (keys::LOCKOUT_MAX_DELAY_MS, 300_000.0),
];
const YOUR_DRAWER: [Key; 7] = [
    keys::MIN_FACE_SIZE_RATIO,
    keys::LIVENESS_MOTION,
    keys::LIVENESS_RESIDUAL,
    keys::DETECTOR_THRESHOLD,
    keys::LIVENESS_GRACE_MS,
    keys::CAPTURE_TIMEOUT_MS,
    keys::SCAN_INTERVAL_MS,
];

fn pause_outlasts_scan(c: &FaceAuthConfig) -> bool {
    c.scan_interval_ms() >= c.scan_duration_ms()
}

fn match_note(threshold: f32) -> (&'static str, Tone) {
    if threshold < 0.595 {
        ("Low enough that someone else, or a photo of you, could match.", Tone::Warn)
    } else if threshold > 0.755 {
        ("High enough that your own face may not match.", Tone::Warn)
    } else {
        ("How closely a face must match. Stricter may ask for your password more often.", Tone::Neutral)
    }
}

fn non_rigid_note(threshold: f32) -> (&'static str, Tone) {
    if threshold > 0.605 {
        ("More than a blink usually shows, so your own face may not unlock.", Tone::Warn)
    } else {
        ("A blink or a turn of the head, which a photo moved by hand can't show.", Tone::Neutral)
    }
}

fn percent(ratio: f32) -> f64 {
    f64::from(ratio) * 100.0
}

/// `range` from this computer's value up.
fn from_floor(floor: f64, range: RangeInclusive<f64>) -> RangeInclusive<f64> {
    floor..=range.end().max(floor)
}

/// A stricter-only row's help: what it does, and how your value stands to
/// this computer's.
fn beside_floor(
    mine: Option<f32>,
    floor: f32,
    what: &str,
    tone: Tone,
    shown: &str,
) -> (String, Tone) {
    match mine {
        Some(v) if v < floor => {
            (format!("Ignored: looser than the system setting ({shown})."), Tone::Warn)
        }
        Some(_) => (format!("{what} System setting: {shown}."), tone),
        None => (format!("{what} Same as system ({shown})."), tone),
    }
}

impl SettingsWindow {
    /// Settings few people need, folded shut. What is hidden still counts:
    /// the label says how many were changed, and `warns` that one needs a look.
    fn advanced(
        &mut self,
        ui: &mut egui::Ui,
        changed: usize,
        warns: bool,
        rows: impl FnOnce(&mut Self, &mut egui::Ui),
    ) {
        ui.add_space(20.0);
        if warns {
            let warn = theme::palette(ui.ctx()).warn;
            let text = RichText::new("An advanced setting needs attention.").size(12.5).color(warn);
            ui.add(egui::Label::new(text).wrap());
        }
        let label = match changed {
            0 => "Advanced".to_string(),
            n => format!("Advanced ({n} changed)"),
        };
        widgets::disclosure(ui, "advanced", &label, |ui| {
            widgets::group(ui, |ui| rows(self, ui));
        });
    }

    /// How many of `drawer` this computer's file sets to something else.
    fn changed_from_default(&self, drawer: &[(Key, f64)]) -> usize {
        let number = |v: &toml::Value| v.as_float().or_else(|| v.as_integer().map(|i| i as f64));
        let differs = |(key, unset): &&(Key, f64)| {
            self.system.raw(*key).and_then(number).is_some_and(|v| (v - unset).abs() > 1e-6)
        };
        drawer.iter().filter(differs).count()
    }

    /// Guided enrolment. The steps, and why they help a model, are in
    /// `face_auth_core::guided`.
    pub(super) fn face(&mut self, ui: &mut egui::Ui) {
        let run = {
            let run = self.enrol.lock().unwrap_or_else(|e| e.into_inner());
            (run.running, run.step, run.kept, run.hint)
        };
        let (running, step, kept, hint) = run;
        widgets::group_label(ui, "Guided enrolment");
        widgets::group_help(
            ui,
            "Captures multiple poses for reliable unlock.",
        );
        if running {
            let mut skip = false;
            let mut stop = false;
            widgets::group(ui, |ui| {
                let (title, progress) = match step {
                    Some((n, total, step)) => (
                        step.prompt(),
                        format!("Step {n} of {total} · {} of {} captured", kept.0, kept.1),
                    ),
                    None => ("Waiting for authentication…", String::new()),
                };
                Row::new(title).help(&progress).show(ui, |ui, _| {
                    if step.is_some() {
                        stop = ui.add(Button::secondary("Stop")).clicked();
                        skip = a11y::for_what(ui.add(Button::ghost("Skip")), "this step").clicked();
                    }
                });
                if let Some(hint) = hint {
                    widgets::group_section(ui, |ui| {
                        a11y::live(&widgets::chip(ui, ChipKind::Neutral, hint.text()));
                    });
                }
            });
            if skip {
                enrol::send(&self.enrol, false);
            }
            if stop {
                enrol::send(&self.enrol, true);
            }
            return;
        }
        let mut start = None;
        widgets::group(ui, |ui| {
            let (kind, text) = match self.enrolled {
                Some(true) => (ChipKind::Neutral, "Enrolled"),
                Some(false) => (ChipKind::Warn, "Not enrolled"),
                None => (ChipKind::Neutral, "Unknown"),
            };
            Row::new("Enrolment status").show(ui, |ui, _| {
                a11y::live(&widgets::chip(ui, kind, text));
            });
            let enrolled = self.enrolled == Some(true);
            if self.confirm_replace {
                let p = theme::palette(ui.ctx());
                Row::new("Enrol again")
                    .help("Replaces your saved face data.")
                    .tone(Tone::Error)
                    .tint(p.error_tint)
                    .show(ui, |ui, _| {
                        if ui.add(Button::ghost("Cancel")).clicked() {
                            self.confirm_replace = false;
                        }
                        if ui
                            .add_enabled(self.helper, Button::destructive("Replace"))
                            .clicked()
                        {
                            self.confirm_replace = false;
                            start = Some(false);
                        }
                    });
            } else if enrolled {
                Row::new("Enrol again").show(ui, |ui, _| {
                    if ui
                        .add_enabled(self.helper, Button::secondary("Enrol again…"))
                        .clicked()
                    {
                        self.confirm_replace = true;
                    }
                });
            } else {
                let start_button = if self.apply_bar_visible() {
                    Button::tonal("Start")
                } else {
                    Button::primary("Start")
                };
                Row::new("Enrol").show(ui, |ui, _| {
                    if ui.add_enabled(self.helper, start_button).clicked() {
                        start = Some(false);
                    }
                });
            }
            if enrolled {
                Row::new("Add poses")
                    .help("Add angles without replacing existing scans.")
                    .show(ui, |ui, _| {
                        if ui
                            .add_enabled(
                                self.helper && !self.confirm_replace,
                                Button::tonal("Add"),
                            )
                            .clicked()
                        {
                            start = Some(true);
                        }
                    });
            }
        });
        ui.add_space(8.0);
        widgets::small(ui, "No camera preview during enrolment.");
        if let Some(append) = start {
            self.notice = None;
            enrol::start(&self.enrol, self.spawner, append, ui.ctx());
        }
    }

    pub(super) fn matching(&mut self, ui: &mut egui::Ui) {
        let c = self.system.values();
        columns(ui, |ui, column| match column {
            Column::Left => self.matching_rows(ui, &c),
            Column::Right => {
                widgets::group_label(ui, "Scan");
                widgets::group(ui, |ui| self.timing(ui, false, &c));
                let changed = self.changed_from_default(&MATCHING_DRAWER);
                self.advanced(ui, changed, pause_outlasts_scan(&c), |this, ui| {
                    this.number(
                        ui,
                        false,
                        keys::MIN_FACE_SIZE_RATIO,
                        Num {
                            title: "Smallest face",
                            help: "Ignores faces that fill less of the frame than this.".into(),
                            tone: Tone::Neutral,
                            value: percent(c.min_face_size_ratio()),
                            default: 0.0,
                            range: FACE_SIZE,
                            unit: Unit::Percent,
                            log: false,
                            zero: Some("Off"),
                        },
                    );
                    this.number(
                        ui,
                        false,
                        keys::DETECTOR_THRESHOLD,
                        Num {
                            title: "Face detection",
                            help: "Confidence needed to count something as a face. Higher is stricter.".into(),
                            tone: Tone::Neutral,
                            value: c.detector_threshold().into(),
                            default: 0.5,
                            range: DETECTION,
                            unit: Unit::Ratio(2),
                            log: false,
                            zero: None,
                        },
                    );
                    this.fine_timing(ui, false, &c);
                });
            }
        });
    }

    pub(super) fn matching_rows(&mut self, ui: &mut egui::Ui, c: &FaceAuthConfig) {
        widgets::group_label(ui, "Matching");
        widgets::group(ui, |ui| {
            let (help, tone) = match_note(c.threshold());
            self.pick(
                ui,
                false,
                keys::THRESHOLD,
                Num {
                    title: "Match threshold",
                    help: help.into(),
                    tone,
                    value: c.threshold().into(),
                    default: 0.6,
                    range: range_f64(limits::THRESHOLD_RANGE),
                    unit: Unit::Ratio(2),
                    log: false,
                    zero: None,
                },
                false,
                &MATCHES,
            );
        });
    }

    /// The end of a timing row's help: how your value stands to the system's.
    fn against_system(&self, user: bool, key: Key, shown: &str) -> String {
        match (user, self.user.is_set(key)) {
            (false, _) => String::new(),
            (true, false) => format!(" Same as system ({shown})."),
            (true, true) => format!(" System setting: {shown}."),
        }
    }

    /// The scan time, for either file: it's the same key and bounds, and the
    /// user's is honoured as it is.
    pub(super) fn timing(&mut self, ui: &mut egui::Ui, user: bool, c: &FaceAuthConfig) {
        let sys = self.system.values();
        let def =
            |user_default: u64, built_in: u64| secs(if user { user_default } else { built_in });
        let shown = Unit::Seconds.show(secs(sys.scan_duration_ms()));
        let help = format!(
            "How long to scan before falling back to your password.{}",
            self.against_system(user, keys::SCAN_DURATION_MS, &shown)
        );
        self.number(
            ui,
            user,
            keys::SCAN_DURATION_MS,
            Num {
                title: "Scan time",
                help,
                tone: Tone::Neutral,
                value: secs(c.scan_duration_ms()),
                default: def(sys.scan_duration_ms(), 5000),
                range: SCAN_TIME,
                unit: Unit::Seconds,
                log: false,
                zero: None,
            },
        );
    }

    /// The rest of the timing, for either file, as `timing`.
    pub(super) fn fine_timing(&mut self, ui: &mut egui::Ui, user: bool, c: &FaceAuthConfig) {
        let sys = self.system.values();
        let def =
            |user_default: u64, built_in: u64| secs(if user { user_default } else { built_in });
        let liveness_on =
            c.liveness_motion_threshold() > 0.0 || c.liveness_residual_motion_threshold() > 0.0;
        if liveness_on {
            let shown = Unit::Seconds.show_with(secs(sys.liveness_grace_ms()), Some("Off"));
            let help = format!(
                "Extra wait after a match for movement.{}",
                self.against_system(user, keys::LIVENESS_GRACE_MS, &shown)
            );
            self.number(
                ui,
                user,
                keys::LIVENESS_GRACE_MS,
                Num {
                    title: "Liveness grace period",
                    help,
                    tone: Tone::Neutral,
                    value: secs(c.liveness_grace_ms()),
                    default: def(sys.liveness_grace_ms(), 4000),
                    range: range_secs(limits::LIVENESS_GRACE_RANGE),
                    unit: Unit::Seconds,
                    log: false,
                    zero: Some("Off"),
                },
            );
        }
        let shown = Unit::Seconds.show(secs(sys.capture_timeout_ms() as u64));
        let help = format!(
            "Wait limit for a single camera frame.{}",
            self.against_system(user, keys::CAPTURE_TIMEOUT_MS, &shown)
        );
        self.number(
            ui,
            user,
            keys::CAPTURE_TIMEOUT_MS,
            Num {
                title: "Camera timeout",
                help,
                tone: Tone::Neutral,
                value: secs(c.capture_timeout_ms() as u64),
                default: def(sys.capture_timeout_ms() as u64, 5000),
                range: CAMERA_TIMEOUT,
                unit: Unit::Seconds,
                log: false,
                zero: None,
            },
        );
        let shown = Unit::Seconds.show_with(secs(sys.scan_interval_ms()), Some("Off"));
        let against = self.against_system(user, keys::SCAN_INTERVAL_MS, &shown);
        let (what, tone) = if pause_outlasts_scan(c) {
            ("As long as the whole scan, so a face can't unlock.", Tone::Warn)
        } else {
            ("Uses less CPU, but unlocks more slowly.", Tone::Neutral)
        };
        let help = format!("{what}{against}");
        self.number(
            ui,
            user,
            keys::SCAN_INTERVAL_MS,
            Num {
                title: "Pause between frames",
                help,
                tone,
                value: secs(c.scan_interval_ms()),
                default: def(sys.scan_interval_ms(), 0),
                range: PAUSE,
                unit: Unit::Seconds,
                log: false,
                zero: Some("Off"),
            },
        );
    }

    /// What the liveness values are with only the file's preset set: what an
    /// unset one falls back to.
    fn preset_alone(&self) -> FaceAuthConfig {
        let preset = self.system.raw(keys::LIVENESS_PRESET).and_then(|v| v.as_str());
        let text = preset.map_or(String::new(), |p| {
            format!("{} = {}\n", keys::LIVENESS_PRESET.written(), keys::string(p))
        });
        FaceAuthConfig::from_toml(&text).unwrap_or_else(|_| self.system.values())
    }

    pub(super) fn liveness(&mut self, ui: &mut egui::Ui) {
        let c = self.system.values();
        let motion = c.liveness_motion_threshold();
        let residual = c.liveness_residual_motion_threshold();
        let preset = match (motion, residual) {
            (m, r) if m == 0.0 && r == 0.0 => "off",
            (m, r) if m == 0.01 && r == 0.0 => "standard",
            (m, r) if m == 0.01 && r == 0.3 => "strict",
            _ => "",
        };
        let (help, tone) = match preset {
            "off" => (
                "A still photo or video replay could unlock this computer.",
                Tone::Warn,
            ),
            "standard" => ("Rejects static photos.", Tone::Neutral),
            "strict" => (
                "Also rejects moving photos; may fail if you hold completely still.",
                Tone::Neutral,
            ),
            _ => ("Custom values, set under Advanced.", Tone::Neutral),
        };
        widgets::group_label(ui, "Motion liveness");
        widgets::group_help(ui, "Requires slight movement to reject static photos.");
        widgets::group(ui, |ui| {
            let mut picked = preset;
            let mut changed = false;
            Row::new("Preset").help(help).tone(tone).show(ui, |ui, _| {
                changed = widgets::button_group(
                    ui,
                    "Preset",
                    &mut picked,
                    &[
                        ("off", "Off"),
                        ("standard", "Standard"),
                        ("strict", "Strict"),
                    ],
                );
            });
            if changed {
                // The preset only fills values that aren't set by hand.
                self.set(false, keys::LIVENESS_MOTION, None);
                self.set(false, keys::LIVENESS_RESIDUAL, None);
                self.set(
                    false,
                    keys::LIVENESS_PRESET,
                    (picked != "standard").then(|| keys::string(picked)),
                );
            }
        });
        // Off by its own sliders keeps them: one can be under the pointer.
        let by_hand = self.system.is_set(keys::LIVENESS_MOTION)
            || self.system.is_set(keys::LIVENESS_RESIDUAL);
        if preset != "off" || by_hand {
            let changed = self.changed_from_default(&LIVENESS_DRAWER);
            let warns = non_rigid_note(residual).1 == Tone::Warn;
            self.advanced(ui, changed, warns, |this, ui| {
                let unset = this.preset_alone();
                this.number(
                    ui,
                    false,
                    keys::LIVENESS_MOTION,
                    Num {
                        title: "Face motion",
                        help: "Movement needed to accept a match. Higher is stricter.".into(),
                        tone: Tone::Neutral,
                        value: motion.into(),
                        default: unset.liveness_motion_threshold().into(),
                        range: MOTION,
                        unit: Unit::Ratio(3),
                        log: true,
                        zero: Some("Off"),
                    },
                );
                let (help, tone) = non_rigid_note(residual);
                this.pick(
                    ui,
                    false,
                    keys::LIVENESS_RESIDUAL,
                    Num {
                        title: "Non-rigid motion",
                        help: help.into(),
                        tone,
                        value: residual.into(),
                        default: unset.liveness_residual_motion_threshold().into(),
                        range: range_f64(limits::LIVENESS_MOTION_RANGE),
                        unit: Unit::Ratio(2),
                        log: false,
                        zero: None,
                    },
                    false,
                    &[(0.0, "Not required"), (NON_RIGID, "Required")],
                );
                this.number(
                    ui,
                    false,
                    keys::LIVENESS_WINDOW_MS,
                    Num {
                        title: "Liveness window",
                        help: "How far back to look for movement. Longer is looser.".into(),
                        tone: Tone::Neutral,
                        value: secs(c.liveness_window_ms()),
                        default: 1.0,
                        range: range_secs(limits::LIVENESS_WINDOW_RANGE),
                        unit: Unit::Seconds,
                        log: false,
                        zero: Some("Consecutive"),
                    },
                );
            });
        }
    }

    pub(super) fn camera_page(&mut self, ui: &mut egui::Ui) {
        let c = self.system.values();
        widgets::group_label(ui, "Camera");
        widgets::group(ui, |ui| {
            self.camera(ui, false);
            self.switch(
                ui,
                false,
                keys::BIND_CAMERA,
                "Require enrolled camera",
                "Match the enrolled USB camera ID.",
                c.bind_camera(),
                true,
            );
            let pin = (
                self.system.raw(keys::PINNED_CAMERA_PATH),
                self.system.raw(keys::PINNED_CAMERA_INDEX),
            );
            match pin {
                (Some(path), index) => {
                    let help = format!(
                        "{} (node {}). Other cameras are rejected.",
                        path.as_str().unwrap_or("?"),
                        index.and_then(|i| i.as_integer()).unwrap_or(0)
                    );
                    let mut remove = false;
                    Row::new("Pinned to a USB port")
                        .help(&help)
                        .show(ui, |ui, _| {
                            remove = a11y::for_what(
                                ui.add(Button::secondary("Remove pin")),
                                "the camera pin",
                            )
                            .clicked();
                        });
                    if remove {
                        self.set(false, keys::PINNED_CAMERA_PATH, None);
                        self.set(false, keys::PINNED_CAMERA_INDEX, None);
                    }
                }
                _ => {
                    Row::new("Pinned to a USB port")
                        .help("Not pinned. Run sudo vinoauthface-pin-camera to pin a USB port.")
                        .show(ui, |_, _| {});
                }
            }
        });
    }

    pub(super) fn models(&mut self, ui: &mut egui::Ui) {
        columns(ui, |ui, column| match column {
            Column::Left => self.models_in_use(ui),
            Column::Right => self.clean_up(ui),
        });
    }

    pub(super) fn models_in_use(&mut self, ui: &mut egui::Ui) {
        let c = self.system.values();
        let was = self
            .system
            .read
            .as_deref()
            .and_then(|t| FaceAuthConfig::from_toml(t).ok());
        widgets::group_label(ui, "Recognition");
        widgets::group_help(
            ui,
            "Edit /etc/face-auth.toml to switch models (requires re-enrolment).",
        );
        widgets::group(ui, |ui| {
            self.path(
                ui,
                keys::MODEL_PATH,
                "Recognition model",
                "Compares faces against enrolled templates.",
                DEFAULT_MODEL,
                false,
                Some(models::Kind::Encoder),
                false,
            );
            self.path(
                ui,
                keys::DETECTOR_MODEL_PATH,
                "Detector model",
                "Finds faces in each frame.",
                DEFAULT_DETECTOR,
                false,
                Some(models::Kind::Detector),
                false,
            );
            let tag = c.model_tag();
            let old = was
                .as_ref()
                .map(FaceAuthConfig::model_tag)
                .unwrap_or_else(|| tag.clone());
            if tag == old {
                Row::new("Templates")
                    .help(&format!("Tagged with {tag}."))
                    .show(ui, |_, _| {});
            } else {
                Row::new("Templates")
                    .help(&format!(
                        "Changing from {old} to {tag}. All users must re-enrol after applying."
                    ))
                    .tone(Tone::Warn)
                    .show(ui, |_, _| {});
            }
        });
        ui.add_space(20.0);
        widgets::group_label(ui, "Inference");
        widgets::group(ui, |ui| {
            let backend = c.backend();
            self.choice(
                ui,
                keys::BACKEND,
                "Backend",
                "OpenVINO requires an NPU-enabled build.",
                Tone::Neutral,
                &backend,
                "tract",
                &[("tract", "Tract (CPU)"), ("openvino", "OpenVINO")],
            );
            if backend == "openvino" {
                let device = match c.npu_device().to_ascii_uppercase().as_str() {
                    "AUTO" => "auto",
                    "NPU" => "NPU",
                    "GPU" => "GPU",
                    "CPU" => "CPU",
                    _ => "",
                };
                self.choice(
                    ui,
                    keys::NPU_DEVICE,
                    "Device",
                    "Auto picks the best available hardware (NPU, then GPU, then CPU).",
                    Tone::Neutral,
                    device,
                    "auto",
                    &[
                        ("auto", "Auto"),
                        ("NPU", "NPU"),
                        ("GPU", "GPU"),
                        ("CPU", "CPU"),
                    ],
                );
            }
        });
    }

    /// Spare models and the compiled cache, each removed by a helper verb
    /// that works out for itself what goes. The models in use are
    /// uninstall's to remove.
    pub(super) fn clean_up(&mut self, ui: &mut egui::Ui) {
        if self.disk.is_none() {
            let config = match (&self.system.unreadable, &self.system.read) {
                (Some(_), _) => None,
                (None, Some(text)) => FaceAuthConfig::from_toml(text).ok(),
                (None, None) => FaceAuthConfig::from_toml("").ok(),
            };
            self.disk = Some(Disk::read(
                &self.disk_dirs.0,
                &self.disk_dirs.1,
                config.as_ref(),
            ));
        }
        let Some(disk) = self.disk.clone() else {
            return;
        };
        let running = self.clean_up.lock().unwrap_or_else(|e| e.into_inner()).running;
        let can = self.helper && !running;
        let mut run = None;
        widgets::group_label(ui, "Disk space");
        widgets::group(ui, |ui| {
            match &disk.unused {
                Err(e) => {
                    Row::new("Unused models")
                        .help(&format!("Unable to check unused models: {e}."))
                        .show(ui, |_, _| {});
                }
                Ok(unused) if unused.is_empty() => {
                    self.confirm_delete_models = false;
                    Row::new("Unused models").help("None.").show(ui, |_, _| {});
                }
                Ok(unused) if self.confirm_delete_models => {
                    let p = theme::palette(ui.ctx());
                    let help = format!("Deletes {}.", listed(unused));
                    Row::new("Unused models")
                        .help(&help)
                        .tone(Tone::Error)
                        .tint(p.error_tint)
                        .show(ui, |ui, _| {
                            if ui.add(Button::ghost("Cancel")).clicked() {
                                self.confirm_delete_models = false;
                            }
                            if ui.add_enabled(can, Button::destructive("Delete")).clicked() {
                                self.confirm_delete_models = false;
                                run = Some(apply::DELETE_UNUSED_MODELS);
                            }
                        });
                }
                Ok(unused) => {
                    let help = format!("{}.", listed(unused));
                    Row::new("Unused models").help(&help).show(ui, |ui, _| {
                        if a11y::for_what(
                            ui.add_enabled(can, Button::secondary("Delete…")),
                            "the unused models",
                        )
                        .clicked()
                        {
                            self.confirm_delete_models = true;
                        }
                    });
                }
            }
            let help = match &disk.cache {
                Err(e) => format!("Unable to read {}: {e}.", self.disk_dirs.1.display()),
                Ok(0) => "Empty.".into(),
                Ok(bytes) => format!(
                    "{}. Rebuilds automatically on the next unlock.",
                    human_size(*bytes)
                ),
            };
            Row::new("Compiled cache").help(&help).show(ui, |ui, _| {
                let full = matches!(disk.cache, Ok(bytes) if bytes > 0);
                if a11y::for_what(
                    ui.add_enabled(can && full, Button::secondary("Clear")),
                    "the compiled cache",
                )
                .clicked()
                {
                    run = Some(apply::CLEAR_CACHE);
                }
            });
        });
        if !self.helper {
            ui.add_space(8.0);
            widgets::small(ui, "Cleanup requires the system helper.");
        }
        if let Some(verb) = run {
            self.notice = None;
            apply::start(
                &self.clean_up,
                self.clean_up_runner,
                verb.to_string(),
                ui.ctx(),
            );
        }
    }

    pub(super) fn security(&mut self, ui: &mut egui::Ui) {
        let c = self.system.values();
        columns(ui, |ui, column| match column {
            Column::Left => self.when_a_scan_runs(ui, &c),
            Column::Right => self.after_a_scan(ui, &c),
        });
    }

    pub(super) fn when_a_scan_runs(&mut self, ui: &mut egui::Ui, c: &FaceAuthConfig) {
        widgets::group_label(ui, "When a scan runs");
        widgets::group(ui, |ui| {
            self.switch(
                ui,
                false,
                keys::ABORT_IF_SSH,
                "Skip over SSH",
                "Use password for sudo over SSH.",
                c.abort_if_ssh(),
                true,
            );
            self.switch(
                ui,
                false,
                keys::ABORT_IF_LID_CLOSED,
                "Skip with the lid closed",
                "Disable for external IR cameras while docked.",
                c.abort_if_lid_closed(),
                false,
            );
            self.switch(
                ui,
                false,
                keys::SEAT_CHECK,
                "Require active local seat",
                "Only allow the active desktop user.",
                c.seat_check(),
                false,
            );
            self.switch(
                ui,
                false,
                keys::REQUIRE_CONFIRMATION,
                "Confirm sudo with Enter",
                "Press Enter after a match before granting access.",
                c.require_confirmation_elevation.unwrap_or(false),
                false,
            );
            self.number(
                ui,
                false,
                keys::START_DELAY_MS,
                Num {
                    title: "Scan start delay",
                    help: "Wait before scanning after locking the screen.".into(),
                    tone: Tone::Neutral,
                    value: secs(c.start_delay_ms()),
                    default: 2.0,
                    range: range_secs(limits::START_DELAY_RANGE),
                    unit: Unit::Seconds,
                    log: false,
                    zero: Some("Off"),
                },
            );
            if c.start_delay_ms() > 0 {
                self.choice(
                    ui,
                    keys::START_DELAY_SCOPE,
                    "Delay applies to",
                    "Lock screen only, or all prompts (sudo, polkit, login).",
                    Tone::Neutral,
                    &c.start_delay_scope(),
                    "screen_lock",
                    &[("screen_lock", "Lock screen"), ("all", "Everything")],
                );
            }
        });
    }

    pub(super) fn after_a_scan(&mut self, ui: &mut egui::Ui, c: &FaceAuthConfig) {
        let lockout = c.lockout_policy();
        widgets::group_label(ui, "After failed scans");
        widgets::group_help(
            ui,
            "Pauses face unlock after repeated failures. Password login still works.",
        );
        widgets::group(ui, |ui| {
            self.number(
                ui,
                false,
                keys::LOCKOUT_THRESHOLD,
                Num {
                    title: "Failures allowed",
                    help: "Consecutive failures before cooldown.".into(),
                    tone: Tone::Neutral,
                    value: lockout.threshold.into(),
                    default: 5.0,
                    range: FAILURES,
                    unit: Unit::Count,
                    log: false,
                    zero: None,
                },
            );
        });
        let changed = self.changed_from_default(&LOCKOUT_DRAWER);
        let warns = lockout.base_delay_ms == 0 || lockout.max_delay_ms == 0;
        self.advanced(ui, changed, warns, |this, ui| {
            let off = "Off: failed scans are never slowed down.";
            let (help, tone) = if lockout.base_delay_ms == 0 {
                (off, Tone::Warn)
            } else {
                ("First cooldown; doubles after each further failure.", Tone::Neutral)
            };
            this.number(
                ui,
                false,
                keys::LOCKOUT_BASE_DELAY_MS,
                Num {
                    title: "Initial cooldown",
                    help: help.into(),
                    tone,
                    value: secs(lockout.base_delay_ms),
                    default: 2.0,
                    range: COOLDOWN,
                    unit: Unit::Seconds,
                    log: false,
                    zero: Some("Off"),
                },
            );
            let (help, tone) = if lockout.max_delay_ms == 0 {
                (off, Tone::Warn)
            } else {
                ("Cap on how long cooldowns can grow.", Tone::Neutral)
            };
            this.pick(
                ui,
                false,
                keys::LOCKOUT_MAX_DELAY_MS,
                Num {
                    title: "Maximum cooldown",
                    help: help.into(),
                    tone,
                    value: secs(lockout.max_delay_ms),
                    default: 300.0,
                    range: 0.0..=3600.0,
                    unit: Unit::Seconds,
                    log: false,
                    zero: Some("Off"),
                },
                false,
                &[(60.0, "1 min"), (300.0, "5 min"), (900.0, "15 min"), (3600.0, "1 hour")],
            );
        });
        ui.add_space(20.0);
        widgets::group_label(ui, "Templates");
        widgets::group(ui, |ui| {
            self.switch(
                ui,
                false,
                keys::SEAL_EMBEDDINGS,
                "TPM template sealing",
                "Bind new templates to this machine's TPM.",
                c.seal_embeddings(),
                false,
            );
            self.path(
                ui,
                keys::EMBEDDINGS_DIR,
                "Template directory",
                "Must be owned by root.",
                limits::DEFAULT_EMBEDDINGS_DIR,
                true,
                None,
                true,
            );
        });
        ui.add_space(20.0);
        widgets::group_label(ui, "Network");
        widgets::group(ui, |ui| {
            self.switch(
                ui,
                false,
                keys::UPDATE_CHECK,
                "Remind me about updates",
                "Checks GitHub once a day. Never runs during unlock.",
                c.update_check(),
                false,
            );
        });
    }

    /// The user's own file: stricter values only, saved as they change.
    pub(super) fn you(&mut self, ui: &mut egui::Ui) {
        let sys = self.system.values();
        let mine = self.user.values();
        if let Err(e) = &self.user.config {
            if self.user.read.is_some() {
                ui.add_space(10.0);
                widgets::banner(
                    ui,
                    Tone::Error,
                    &format!("Invalid personal config — ignoring it: {e}"),
                    |_| {},
                );
            }
        }
        columns(ui, |ui, column| match column {
            Column::Left => self.stricter_for_you(ui, &sys, &mine),
            Column::Right => {
                self.timing_and_camera_for_you(ui, &sys, &mine);
            }
        });
    }

    pub(super) fn appearance(&mut self, ui: &mut egui::Ui) {
        let mut mode = theme::ThemeMode::parse(&self.look.theme);
        let look = &mut self.look;
        if !vino_ui::window::appearance_group(
            ui,
            &mut mode,
            &mut look.system_title_bar,
            &mut self.app_title_bar,
            &mut look.system_colors,
        ) {
            return;
        }
        look.theme = mode.as_str().to_string();
        if let Err(e) = self.look.save(&self.window_file) {
            self.notice = Some((Tone::Error, format!("Could not save your settings: {e}")));
        }
    }

    pub(super) fn stricter_for_you(
        &mut self,
        ui: &mut egui::Ui,
        sys: &FaceAuthConfig,
        mine: &FaceAuthConfig,
    ) {
        widgets::group_label(ui, "Stricter matching");
        widgets::group_help(
            ui,
            "Saved immediately. Can only be stricter than the system setting.",
        );
        widgets::group(ui, |ui| {
            let shown = Unit::Ratio(2).show(sys.threshold().into());
            let (note, tone) = match_note(mine.threshold.unwrap_or(sys.threshold()));
            let (help, tone) = beside_floor(mine.threshold, sys.threshold(), note, tone, &shown);
            self.stricter_pick(
                ui,
                keys::THRESHOLD,
                "Match threshold",
                (help, tone),
                (mine.threshold, sys.threshold()),
                &MATCHES,
            );
        });
    }

    /// The stricter-only settings that go in the drawer.
    fn stricter_details(
        &mut self,
        ui: &mut egui::Ui,
        sys: &FaceAuthConfig,
        mine: &FaceAuthConfig,
    ) {
        let floor = sys.min_face_size_ratio();
        let shown = Unit::Percent.show_with(percent(floor), Some("Off"));
        let what = "Ignores faces that fill less of the frame than this.";
        let (help, tone) =
            beside_floor(mine.min_face_size_ratio, floor, what, Tone::Neutral, &shown);
        self.number(
            ui,
            true,
            keys::MIN_FACE_SIZE_RATIO,
            Num {
                title: "Smallest face",
                help,
                tone,
                value: percent(mine.min_face_size_ratio.unwrap_or(floor).max(floor)),
                default: percent(floor),
                range: from_floor(percent(floor), FACE_SIZE),
                unit: Unit::Percent,
                log: false,
                zero: Some("Off"),
            },
        );
        let floor = sys.liveness_motion_threshold();
        let shown = Unit::Ratio(3).show_with(floor.into(), Some("Off"));
        let what = "Movement needed to accept a match.";
        let (help, tone) =
            beside_floor(mine.liveness_motion_threshold, floor, what, Tone::Neutral, &shown);
        self.number(
            ui,
            true,
            keys::LIVENESS_MOTION,
            Num {
                title: "Face motion",
                help,
                tone,
                value: mine.liveness_motion_threshold.unwrap_or(floor).max(floor).into(),
                default: floor.into(),
                range: from_floor(floor.into(), MOTION),
                unit: Unit::Ratio(3),
                log: true,
                zero: Some("Off"),
            },
        );
        let floor = sys.liveness_residual_motion_threshold();
        let mine = mine.liveness_residual_motion_threshold;
        let shown = if floor == 0.0 {
            "Not required".to_string()
        } else {
            Unit::Ratio(2).show(floor.into())
        };
        let (note, tone) = non_rigid_note(mine.unwrap_or(floor));
        let (help, tone) = beside_floor(mine, floor, note, tone, &shown);
        self.stricter_pick(
            ui,
            keys::LIVENESS_RESIDUAL,
            "Non-rigid motion",
            (help, tone),
            (mine, floor),
            &[(NON_RIGID, "Required")],
        );
    }

    /// One of `named`, or this computer's value: only the ones stricter than
    /// that are offered, since a looser one is ignored.
    fn stricter_pick(
        &mut self,
        ui: &mut egui::Ui,
        key: Key,
        title: &str,
        (help, tone): (String, Tone),
        (mine, floor): (Option<f32>, f32),
        named: &[(f64, &str)],
    ) {
        let floor = f64::from(floor);
        let unit = Unit::Ratio(2);
        let stricter: Vec<_> =
            named.iter().copied().filter(|(v, _)| *v >= floor + unit.step() / 2.0).collect();
        self.pick(
            ui,
            true,
            key,
            Num {
                title,
                help,
                tone,
                value: mine.map_or(floor, f64::from),
                default: floor,
                range: floor..=1.0,
                unit,
                log: false,
                zero: None,
            },
            true,
            &stricter,
        );
    }

    pub(super) fn timing_and_camera_for_you(
        &mut self,
        ui: &mut egui::Ui,
        sys: &FaceAuthConfig,
        mine: &FaceAuthConfig,
    ) {
        let effective = sys.clone().with_user_overlay(mine);
        widgets::group_label(ui, "Scan timing");
        widgets::group(ui, |ui| self.timing(ui, true, &effective));
        ui.add_space(20.0);
        widgets::group_label(ui, "Camera and tray");
        widgets::group(ui, |ui| {
            self.camera(ui, true);
            self.pick(
                ui,
                true,
                keys::TRAY_IDLE_MINUTES,
                Num {
                    title: "Hide tray icon after",
                    help: "How long with no activity before the tray icon hides.".into(),
                    tone: Tone::Neutral,
                    value: mine.tray_idle_minutes() as f64,
                    default: 30.0,
                    range: 0.0..=1440.0,
                    unit: Unit::Minutes,
                    log: false,
                    zero: None,
                },
                false,
                &[(5.0, "5 min"), (30.0, "30 min"), (60.0, "1 hour"), (0.0, "Never")],
            );
        });
        let changed = YOUR_DRAWER.iter().filter(|key| self.user.is_set(**key)).count();
        let looser = |mine: Option<f32>, floor: f32| mine.is_some_and(|v| v < floor);
        let residual = effective.liveness_residual_motion_threshold();
        let warns = looser(mine.min_face_size_ratio, sys.min_face_size_ratio())
            || looser(mine.liveness_motion_threshold, sys.liveness_motion_threshold())
            || looser(
                mine.liveness_residual_motion_threshold,
                sys.liveness_residual_motion_threshold(),
            )
            || looser(mine.detector_threshold, sys.detector_threshold())
            || non_rigid_note(residual).1 == Tone::Warn
            || pause_outlasts_scan(&effective);
        self.advanced(ui, changed, warns, |this, ui| {
            this.stricter_details(ui, sys, mine);
            let floor = sys.detector_threshold();
            let shown = Unit::Ratio(2).show(floor.into());
            let what = "Confidence needed to count something as a face.";
            let (help, tone) =
                beside_floor(mine.detector_threshold, floor, what, Tone::Neutral, &shown);
            this.number(
                ui,
                true,
                keys::DETECTOR_THRESHOLD,
                Num {
                    title: "Face detection",
                    help,
                    tone,
                    value: mine.detector_threshold.unwrap_or(floor).max(floor).into(),
                    default: floor.into(),
                    range: from_floor(floor.into(), DETECTION),
                    unit: Unit::Ratio(2),
                    log: false,
                    zero: None,
                },
            );
            this.fine_timing(ui, true, &effective);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_match_choices_carry_no_warning() {
        for (value, name) in MATCHES {
            assert_eq!(match_note(value as f32).1, Tone::Neutral, "{name}");
        }
    }

    #[test]
    fn a_match_threshold_outside_the_safe_band_warns() {
        assert_eq!(match_note(0.59).1, Tone::Warn);
        assert_eq!(match_note(0.76).1, Tone::Warn);
    }

    #[test]
    fn non_rigid_motion_warns_past_what_a_blink_shows() {
        assert_eq!(non_rigid_note(0.6).1, Tone::Neutral);
        assert_eq!(non_rigid_note(0.61).1, Tone::Warn);
    }
}
