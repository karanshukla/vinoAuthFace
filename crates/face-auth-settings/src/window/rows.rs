//! The kinds of row a page is built from: a number, a switch, a choice, a path, the camera.

use super::*;

/// Where a number's slider starts, so that drawing it changes nothing: on the
/// step, since an f32 widened to f64 (0.6 is 0.60000002) would snap and read
/// as a change, and inside the range, since the slider would clamp a user's
/// value below this computer's floor and write it back unasked (pinned by
/// `tests::a_widened_f32_starts_on_its_own_step`,
/// `tests::a_value_below_the_range_starts_at_its_floor`).
fn shown_value(value: f64, step: f64, range: &RangeInclusive<f64>) -> f64 {
    ((value / step).round() * step).clamp(*range.start(), *range.end())
}

/// `range`, stretched to hold `value`.
fn widened(range: &RangeInclusive<f64>, value: f64) -> RangeInclusive<f64> {
    range.start().min(value)..=range.end().max(value)
}

/// Extra padding that makes a number box as wide as the widest on its page, so
/// the bars beside them line up.
struct NumberColumn {
    padding: f32,
}

impl NumberColumn {
    fn of(ui: &egui::Ui, page: Page, n: &Num<'_>) -> Self {
        let own = n.widest_text(ui);
        let id = egui::Id::unique(("number column", page.title()));
        let widest = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(0.0);
        if own > widest {
            ui.data_mut(|d| d.insert_temp(id, own));
            ui.ctx().request_discard("a wider number box");
        }
        NumberColumn { padding: (widest - own).max(0.0) / 2.0 }
    }

    fn scope<R>(&self, ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
        let spacing = ui.spacing().clone();
        ui.spacing_mut().button_padding.x += self.padding;
        // The box's text field is this less the padding.
        ui.spacing_mut().interact_size.x += 2.0 * self.padding;
        let out = add(ui);
        *ui.spacing_mut() = spacing;
        out
    }
}

/// The listed camera `path` names, directly or through a symlink such as
/// pin-camera.sh's `/dev/face-auth-ir` (pinned by
/// `tests::a_symlink_finds_the_camera_it_points_at`,
/// `tests::an_unlisted_path_finds_no_camera`).
fn find_cam<'a>(
    cams: &'a [Cam],
    path: &str,
    resolve: impl Fn(&str) -> Option<std::path::PathBuf>,
) -> Option<&'a Cam> {
    cams.iter().find(|c| c.path == path).or_else(|| {
        let real = resolve(path)?;
        cams.iter().find(|c| std::path::Path::new(&c.path) == real)
    })
}

impl SettingsWindow {
    /// A number on a slider. In your own file it stays shut, following this
    /// computer's value, until you override it.
    pub(super) fn number(&mut self, ui: &mut egui::Ui, user: bool, key: Key, mut n: Num<'_>) {
        let set = self.file(user).is_set(key);
        let step = n.unit.step();
        let follows = !set && (n.value - n.default).abs() < step / 2.0;
        if user && follows && !self.overriding.contains(&key) {
            Row::new(n.title).help(&n.help).tone(n.tone).show(ui, |ui, _| {
                let open = ui.add(Button::secondary("Override").small());
                if a11y::for_what(open, n.title).clicked() {
                    self.overriding.insert(key);
                }
            });
            return;
        }
        let reach = self.reach.entry((user, key)).or_insert_with(|| n.range.clone());
        *reach = widened(reach, (n.value / step).round() * step);
        n.range = reach.clone();
        let before = shown_value(n.value, step, &n.range);
        let resets = if user { set || self.overriding.contains(&key) } else { set && ( before - n.default).abs() >= step / 2.0 };
        let mut v = before;
        let mut out = None;
        let mut close = false;
        let stacked = ui.available_width() < widgets::NARROW;
        let column = NumberColumn::of(ui, self.page, &n);
        Row::new(n.title)
            .help(&n.help)
            .tone(n.tone)
            .show(ui, |ui, named| {
                // Hidden, it keeps its space, so the bar stays put under a drag. The space goes
                // where it doesn't show: beside the label, or right of controls under it.
                let reset = |ui: &mut egui::Ui| {
                    let words = if user { "Use system" } else { "Default" };
                    let reset = ui.add_visible(resets, Button::ghost(words).small());
                    resets && a11y::for_what(reset, n.title).clicked()
                };
                close = stacked && reset(ui);
                let response = column.scope(ui, |ui| slider(ui, named, &mut v, &n));
                close |= !stacked && reset(ui);
                if close {
                    out = Some(None);
                } else if response.changed() && (v - before).abs() >= step / 2.0 {
                    let same = (v - n.default).abs() < step / 2.0;
                    out = Some((!same).then(|| n.unit.literal(v)));
                }
            });
        if close {
            self.overriding.remove(&key);
        } else if user && (set || out.is_some()) {
            self.overriding.insert(key);
        }
        if let Some(value) = out {
            self.set(user, key, value);
        }
    }

    /// A number picked by name. One set by hand to anything else shows as
    /// Custom until another is picked. `inherits` adds "Same as system" for a
    /// key of yours that follows this computer's.
    pub(super) fn pick(
        &mut self,
        ui: &mut egui::Ui,
        user: bool,
        key: Key,
        n: Num<'_>,
        inherits: bool,
        named: &[(f64, &str)],
    ) {
        let same = |a: f64, b: f64| (a - b).abs() < n.unit.step() / 2.0;
        let mut values: Vec<Option<f64>> = Vec::new();
        let mut labels: Vec<String> = Vec::new();
        if inherits {
            values.push(None);
            labels.push("Same as system".into());
        }
        for (value, label) in named {
            values.push(Some(*value));
            labels.push((*label).into());
        }
        let follows = inherits && same(n.value, n.default);
        let current = if follows {
            0
        } else {
            let known = values.iter().position(|v| v.is_some_and(|v| same(v, n.value)));
            known.unwrap_or_else(|| {
                values.push(Some(n.value));
                labels.push(format!("Custom ({})", n.unit.show_with(n.value, n.zero)));
                values.len() - 1
            })
        };
        let options: Vec<(usize, &str)> =
            labels.iter().enumerate().map(|(i, l)| (i, l.as_str())).collect();
        let mut picked = current;
        let mut changed = false;
        Row::new(n.title).help(&n.help).tone(n.tone).show(ui, |ui, _| {
            changed = widgets::button_group(ui, n.title, &mut picked, &options);
        });
        if changed {
            let value = values[picked].filter(|v| inherits || !same(*v, n.default));
            self.set(user, key, value.map(|v| n.unit.literal(v)));
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn switch(
        &mut self,
        ui: &mut egui::Ui,
        user: bool,
        key: Key,
        title: &str,
        help: &str,
        value: bool,
        default: bool,
    ) {
        let mut on = value;
        let mut changed = false;
        Row::new(title).help(help).show(ui, |ui, _| {
            changed = widgets::switch(ui, &mut on, title).changed();
        });
        if changed {
            self.set(user, key, (on != default).then(|| keys::boolean(on)));
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn choice(
        &mut self,
        ui: &mut egui::Ui,
        key: Key,
        title: &str,
        help: &str,
        tone: Tone,
        current: &str,
        default: &str,
        options: &[(&'static str, &str)],
    ) {
        let mut picked: &'static str = options
            .iter()
            .find(|(v, _)| *v == current)
            .map_or("", |(v, _)| v);
        let mut changed = false;
        Row::new(title).help(help).tone(tone).show(ui, |ui, _| {
            changed = widgets::button_group(ui, title, &mut picked, options);
        });
        if changed {
            self.set(
                false,
                key,
                (picked != default).then(|| keys::string(picked)),
            );
        }
    }

    /// A path typed in a field, set when the field loses focus. Empty means
    /// the default. `check` adds a button that loads the model. A path that
    /// isn't `editable` is shown, not typed in: it stays as the file has it.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn path(
        &mut self,
        ui: &mut egui::Ui,
        key: Key,
        title: &str,
        help: &str,
        default: &str,
        dir: bool,
        check: Option<models::Kind>,
        editable: bool,
    ) {
        let current = self
            .system
            .raw(key)
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let effective = if current.is_empty() {
            default.to_string()
        } else {
            current.clone()
        };
        let was = self
            .system
            .read
            .as_deref()
            .and_then(|t| toml::from_str::<toml::Table>(t).ok());
        let was = was
            .as_ref()
            .and_then(|t| key.value(t))
            .and_then(|v| v.as_str())
            .map(str::to_string);

        let mut help = help.to_string();
        let mut tone = Tone::Neutral;
        if !current.is_empty() && Some(&current) != was.as_ref() {
            if let Err(e) = config_write::trusted_path(Path::new(&current), dir) {
                help = format!("Apply will reject this path: {e}.");
                tone = Tone::Warn;
            }
        } else if !Path::new(&effective).exists() {
            help = format!("{effective} does not exist.");
            tone = Tone::Warn;
        }
        let result = check.and_then(|kind| {
            self.checks
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get(&(kind, effective.clone()))
                .cloned()
        });
        match &result {
            Some(Check::Done(Ok(text))) => help = format!("{help} {text}"),
            Some(Check::Done(Err(e))) => {
                help = format!("Failed to load: {e}");
                tone = Tone::Error;
            }
            _ => {}
        }

        let draft_key = (false, key);
        let mut draft = self
            .drafts
            .remove(&draft_key)
            .unwrap_or_else(|| current.clone());
        let mut commit = false;
        let mut editing = false;
        let mut run_check = false;
        Row::new(title)
            .help(&help)
            .tone(tone)
            .show(ui, |ui, named| {
                if check.is_some() {
                    let running = result == Some(Check::Running);
                    let label = if running { "Checking…" } else { "Check" };
                    let button = ui.add_enabled(!running, Button::tonal(label).small());
                    run_check = a11y::for_what(button, title).clicked();
                }
                let width = ui.available_width().min(320.0);
                let field = if editable {
                    named(ui.add(widgets::field(&mut draft, default, width)))
                } else {
                    let mut shown = effective.as_str();
                    named(ui.add(
                        egui::TextEdit::singleline(&mut shown)
                            .desired_width(width)
                            .min_size(egui::vec2(0.0, widgets::CONTROL_HEIGHT))
                            .margin(egui::Margin::symmetric(10, 5))
                            .align(egui::Align2::LEFT_CENTER),
                    ))
                };
                if editable {
                    commit = field.lost_focus();
                    editing = field.has_focus();
                }
                let hover = if editable { &draft } else { &effective };
                if !hover.is_empty() {
                    field.on_hover_text(hover.clone());
                }
            });
        if run_check {
            if let Some(kind) = check {
                models::start(&self.checks, kind, effective.clone(), ui.ctx());
            }
        }
        if commit {
            let typed = draft.trim().to_string();
            if typed != current {
                let value = (!typed.is_empty() && typed != default).then(|| keys::string(&typed));
                self.set(false, key, value);
            }
        } else if editing {
            self.drafts.insert(draft_key, draft);
        }
    }

    /// The camera, from the devices there are. `ir_only` for the user's
    /// file, which may only name a real IR sensor.
    pub(super) fn camera(&mut self, ui: &mut egui::Ui, user: bool) {
        let file = if user { &self.user } else { &self.system };
        let current = file
            .raw(keys::DEVICE)
            .and_then(|v| v.as_str())
            .map(str::to_string);
        let cam = |path: &str| find_cam(&self.cameras, path, |p| std::fs::canonicalize(p).ok());
        let label = |path: &str| match cam(path) {
            Some(c) if c.ir => format!("{} ({path})", c.name),
            Some(c) if c.virtual_ => format!("{} ({path}), virtual", c.name),
            Some(c) => format!("{} ({path}), not IR", c.name),
            None => format!("{path} (not connected)"),
        };
        let choices: Vec<String> = if user {
            self.ir_cameras.clone()
        } else {
            self.cameras.iter().map(|c| c.path.clone()).collect()
        };
        let mut choices: Vec<Option<String>> = std::iter::once(None)
            .chain(choices.into_iter().map(Some))
            .collect();
        if current
            .as_ref()
            .is_some_and(|c| !choices.contains(&Some(c.clone())))
        {
            choices.push(current.clone());
        }
        // Auto-detect says what it would pick, so it isn't a mystery choice.
        let auto = match (user, self.ir_cameras.first()) {
            (true, _) => "System default camera".to_string(),
            (false, Some(best)) => format!("Auto-detect: {}", label(best)),
            (false, None) => "Auto-detect: no IR sensor found".to_string(),
        };
        let shown = current.as_deref().map_or_else(|| auto.clone(), label);
        let (help, tone) = match (&current, user) {
            (Some(path), true) if !self.ir_cameras.contains(path) => (
                "Ignored: not a valid IR sensor on this system.".to_string(),
                Tone::Warn,
            ),
            (Some(path), false) if cam(path).is_none() => {
                (format!("{path} isn't connected."), Tone::Warn)
            }
            (Some(path), false) if cam(path).is_some_and(|c| c.virtual_) => {
                ("Virtual camera — for testing only.".to_string(), Tone::Warn)
            }
            (Some(path), false) if cam(path).is_some_and(|c| !c.ir) => (
                "Not an IR camera. Face unlock needs infrared.".to_string(),
                Tone::Warn,
            ),
            _ => (String::new(), Tone::Neutral),
        };
        let mut picked = current.clone();
        Row::new("IR camera")
            .help(&help)
            .tone(tone)
            .show(ui, |ui, named| {
                let width = ui.available_width().min(320.0);
                let combo = widgets::combo(
                    ui,
                    if user { "user-camera" } else { "camera" },
                    shown,
                    width,
                )
                .show_ui(ui, |ui| {
                    for choice in &choices {
                        let text = choice.as_deref().map_or_else(|| auto.clone(), label);
                        ui.selectable_value(&mut picked, choice.clone(), text);
                    }
                });
                named(combo.response);
            });
        if picked != current {
            self.set(user, keys::DEVICE, picked.as_deref().map(keys::string));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_widened_f32_starts_on_its_own_step() {
        let widened = f64::from(0.6f32);
        assert_ne!(widened, 0.6);
        assert!((shown_value(widened, 0.01, &(0.3..=1.0)) - 0.6).abs() < 1e-12);
    }

    #[test]
    fn a_value_below_the_range_starts_at_its_floor() {
        assert_eq!(shown_value(0.4, 0.01, &(0.5..=1.0)), 0.5);
    }

    fn ir_cam(path: &str) -> Cam {
        Cam { path: path.into(), name: "IR".into(), ir: true, virtual_: false }
    }

    #[test]
    fn a_symlink_finds_the_camera_it_points_at() {
        let cams = [ir_cam("/dev/video0"), ir_cam("/dev/video2")];
        let found = find_cam(&cams, "/dev/face-auth-ir", |_| Some("/dev/video2".into()));
        assert_eq!(found.map(|c| c.path.as_str()), Some("/dev/video2"));
    }

    #[test]
    fn an_unlisted_path_finds_no_camera() {
        let cams = [ir_cam("/dev/video2")];
        assert!(find_cam(&cams, "/dev/face-auth-ir", |_| None).is_none());
        assert!(find_cam(&cams, "/dev/video9", |_| Some("/dev/video9".into())).is_none());
    }
}
