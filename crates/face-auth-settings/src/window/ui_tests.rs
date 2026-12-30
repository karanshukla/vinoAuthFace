//! The window as a screen reader sees it: every page rendered headless through egui_kittest,
//! which reads egui's AccessKit tree, then found and driven by role and name.

use std::sync::{Mutex, OnceLock};

use vino_ui::eframe::egui::accesskit::Role;
use vino_ui::eframe::egui::{accesskit, Theme};
use vino_ui::egui_kittest::kittest::{NodeT, Queryable};
use vino_ui::egui_kittest::{Harness, Node};

use super::*;

const EXAMPLE: &str = include_str!("../../../../config/face-auth.toml.example");

/// A window over scratch copies of both files: the shipped example as
/// `/etc/face-auth.toml`, and `user` (if any) as the user's own. No test
/// reaches pkexec: Apply goes to `runner`.
fn window(
    page: Page,
    name: &str,
    user: Option<&str>,
    runner: apply::Runner,
) -> (SettingsWindow, PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!(
        "vinoauthface-settings-{}-{name}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let system = dir.join("face-auth.toml");
    std::fs::write(&system, EXAMPLE).unwrap();
    let mine = dir.join("user").join("face-auth.toml");
    if let Some(text) = user {
        std::fs::create_dir_all(mine.parent().unwrap()).unwrap();
        std::fs::write(&mine, text).unwrap();
    }
    let mut w = SettingsWindow::with(Some(page), system.clone(), mine.clone(), runner, true);
    // A spare model and a filled cache, never the real ones.
    std::fs::create_dir_all(dir.join("share")).unwrap();
    std::fs::create_dir_all(dir.join("cache")).unwrap();
    std::fs::write(dir.join("share").join("spare.onnx"), [0u8; 1500]).unwrap();
    std::fs::write(dir.join("share").join("setup.sh"), b"#!/bin/bash\n").unwrap();
    std::fs::write(dir.join("cache").join("blob"), [0u8; 2500]).unwrap();
    w.disk_dirs = (dir.join("share"), dir.join("cache"));
    w.clean_up_runner = fake_clean_up;
    w.spawner = fake_enrolment;
    w.check_enrolled = || Some(true);
    w.enrolled = Some(true);
    w.ir_cameras = vec!["/dev/video2".into()];
    w.cameras = vec![
        Cam {
            path: "/dev/video2".into(),
            name: "Integrated IR Camera".into(),
            ir: true,
            virtual_: false,
        },
        Cam {
            path: "/dev/video0".into(),
            name: "Integrated Camera".into(),
            ir: false,
            virtual_: false,
        },
        Cam {
            path: "/dev/video10".into(),
            name: "Dummy video device".into(),
            ir: false,
            virtual_: true,
        },
    ];
    (w, system, mine)
}

fn refuse(_: &str) -> Result<String, String> {
    Err("Not saved: no".into())
}

/// Where `accept` writes, as the helper would.
static ACCEPT_TO: OnceLock<PathBuf> = OnceLock::new();
static SENT: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn accept(payload: &str) -> Result<String, String> {
    SENT.lock().unwrap_or_else(|e| e.into_inner()).push(payload.to_string());
    let (_, new) = config_write::unframe(payload).map_err(|e| e.to_string())?;
    std::fs::write(ACCEPT_TO.get().unwrap(), new).map_err(|e| e.to_string())?;
    Ok("Saved".into())
}

fn harness(w: SettingsWindow, size: [f32; 2], theme: Theme) -> Harness<'static, SettingsWindow> {
    let mut styled = false;
    let mut h = Harness::builder()
        .with_size(size)
        .with_theme(theme)
        .build_ui_state(
            move |ui, w: &mut SettingsWindow| {
                // Fonts set in a frame arrive with the next one, and the window needs its bold.
                if !styled {
                    theme::apply(ui.ctx());
                    theme::visible_scroll_handles(ui.ctx());
                    styled = true;
                    ui.ctx().request_repaint();
                    return;
                }
                w.show(ui);
            },
            w,
        );
    settle(&mut h);
    h
}

const WIDE: [f32; 2] = [860.0, 660.0];
const NARROW: [f32; 2] = [380.0, 640.0];

fn settle(h: &mut Harness<'_, SettingsWindow>) {
    h.run_steps(3);
}

/// Frames until Apply, which answers from another thread, has been heard.
fn until_applied(h: &mut Harness<'_, SettingsWindow>) {
    for _ in 0..200 {
        settle(h);
        let state = h.state().apply.lock().unwrap_or_else(|e| e.into_inner());
        if !state.running && state.result.is_none() {
            drop(state);
            settle(h);
            return;
        }
        drop(state);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("Apply never answered");
}

/// Roles a user operates, and anything that takes focus; each needs a name of its own.
const CONTROLS: [Role; 9] = [
    Role::ScrollBar,
    Role::Button,
    Role::Switch,
    Role::RadioButton,
    Role::TextInput,
    Role::Slider,
    Role::SpinButton,
    Role::ComboBox,
    Role::Tab,
];

fn unnamed_controls(h: &Harness<'_, SettingsWindow>) -> Vec<String> {
    h.query_all_by(|node| {
        let focusable = node.data().supports_action(accesskit::Action::Focus);
        (focusable || CONTROLS.contains(&node.role())) && !node.is_hidden()
    })
    .filter(|node: &Node<'_>| {
        node.accesskit_node()
            .label()
            .is_none_or(|label| label.trim().is_empty())
    })
    .map(|node| format!("{node:?} at {:?}", node.rect()))
    .collect()
}

#[test]
fn every_control_on_every_page_has_a_name() {
    for (size, theme) in [(WIDE, Theme::Light), (NARROW, Theme::Dark)] {
        for page in Page::ALL {
            let (w, _, _) = window(page, "names", Some("threshold = 0.7\n"), refuse);
            let h = harness(w, size, theme);
            let unnamed = unnamed_controls(&h);
            assert!(
                unnamed.is_empty(),
                "{} at {size:?}: unnamed controls {unnamed:#?}",
                page.title()
            );
        }
    }
}

#[test]
fn the_pages_are_tabs_and_clicking_one_shows_it() {
    let (w, _, _) = window(Page::Matching, "tabs", None, refuse);
    let mut h = harness(w, WIDE, Theme::Dark);
    assert_eq!(h.root().accesskit_node().label().as_deref(), Some(TITLE));
    h.get_by_role_and_label(Role::TabList, "Pages");
    for page in Page::ALL {
        h.get_by_role_and_label(Role::Tab, page.title()).click();
        settle(&mut h);
        assert!(h.state().page == page, "{} didn't open", page.title());
        let titles = h.query_all_by_role_and_label(Role::Heading, page.title());
        assert_eq!(
            titles
                .filter(|t| t.accesskit_node().data().level() == Some(1))
                .count(),
            1
        );
    }
}

#[test]
fn appearance_and_about_are_pinned_to_the_bottom_of_the_sidebar() {
    let (w, _, _) = window(Page::Face, "sidebar-foot", None, refuse);
    let h = harness(w, WIDE, Theme::Light);
    h.get_by_role_and_label(Role::TabList, "Pages");
    h.get_by_role_and_label(Role::TabList, "App");

    let tab_rect = |page: Page| h.get_by_role_and_label(Role::Tab, page.title()).rect();
    let last_main = tab_rect(Page::You);
    let appearance = tab_rect(Page::Appearance);
    let about = tab_rect(Page::About);

    assert!(
        appearance.top() > last_main.bottom() + 20.0,
        "expected Appearance ({appearance:?}) pinned below main pages ending at {last_main:?}"
    );
    assert!(
        about.top() >= appearance.bottom(),
        "expected About ({about:?}) below Appearance ({appearance:?})"
    );
}

#[test]
fn a_full_screen_window_puts_a_page_s_groups_in_two_columns() {
    for (page, left, right) in [
        (Page::Matching, "Matching", "Scan"),
        (Page::Models, "Recognition", "Disk space"),
        (Page::Security, "When a scan runs", "After failed scans"),
        (Page::You, "Stricter matching", "Scan timing"),
    ] {
        let (w, _, _) = window(page, "columns", None, refuse);
        let h = harness(w, [1440.0, 900.0], Theme::Light);
        let group = |label: &str| {
            let mut found = h
                .query_all_by_role_and_label(Role::Heading, label)
                .filter(|n| n.accesskit_node().data().level() == Some(2));
            found
                .next()
                .unwrap_or_else(|| panic!("no group {label}"))
                .rect()
        };
        let (left, right) = (group(left), group(right));
        assert_eq!(left.top(), right.top(), "{}", page.title());
        assert!(right.left() > left.right(), "{}", page.title());
    }
}

#[test]
fn zoom_keeps_every_page_usable() {
    for page in Page::ALL {
        let (w, _, _) = window(page, "zoom", None, refuse);
        let mut h = harness(w, WIDE, Theme::Light);
        h.ctx.set_zoom_factor(2.0);
        settle(&mut h);
        // Twice the size is past the sidebar's breakpoint: the tabs take over.
        h.get_by_role_and_label(Role::Tab, page.title());
        assert!(unnamed_controls(&h).is_empty(), "{}", page.title());
    }
}

/// Showing a value is not changing it: the example's `threshold = 0.6`
/// widened to f64 once read as a change.
#[test]
fn opening_any_page_changes_nothing() {
    for size in [WIDE, NARROW] {
        for page in Page::ALL {
            let (w, system, mine) = window(page, "untouched", None, refuse);
            let h = harness(w, size, Theme::Light);
            assert_eq!(h.state().system.changes(), vec![], "{}", page.title());
            assert!(h.query_by_role_and_label(Role::Button, "Apply…").is_none());
            assert_eq!(std::fs::read_to_string(&system).unwrap(), EXAMPLE);
            assert!(!mine.exists(), "{} wrote the user's file", page.title());
        }
    }
}

#[test]
fn a_change_for_everyone_waits_for_apply() {
    let (w, system, _) = window(Page::Security, "apply", None, accept);
    ACCEPT_TO.set(system.clone()).unwrap();
    let mut h = harness(w, WIDE, Theme::Light);
    h.get_by_role_and_label(Role::Switch, "Skip over SSH")
        .click();
    settle(&mut h);
    assert_eq!(h.state().system.changes(), vec![keys::ABORT_IF_SSH]);
    h.get_by_label("1 change pending");
    h.get_by_label("1 unsaved change");
    assert_eq!(
        std::fs::read_to_string(&system).unwrap(),
        EXAMPLE,
        "written before Apply"
    );

    h.get_by_role_and_label(Role::Button, "Apply…").click();
    until_applied(&mut h);
    let sent = SENT.lock().unwrap_or_else(|e| e.into_inner()).clone();
    assert_eq!(sent.len(), 1);
    let (base, new) = config_write::unframe(&sent[0]).unwrap();
    assert_eq!(base, config_write::fingerprint(EXAMPLE));
    assert!(new.contains("\nguards.abort_if_ssh = false\n"), "{new}");
    // What the helper would accept, and nothing else moved.
    assert!(
        config_write::check(Some(EXAMPLE), &sent[0], |_, _| anyhow::bail!(
            "no paths changed"
        ))
        .is_ok()
    );
    assert_eq!(new.lines().count(), EXAMPLE.lines().count());

    // Read back from the file the helper wrote.
    assert_eq!(h.state().system.changes(), vec![]);
    assert!(!h.state().system.values().abort_if_ssh());
    h.get_by_label("Saved.");
    assert!(h.query_by_role_and_label(Role::Button, "Apply…").is_none());
}

#[test]
fn a_refused_apply_keeps_the_changes() {
    let (w, system, _) = window(Page::Matching, "refused", None, refuse);
    let mut h = harness(w, WIDE, Theme::Light);
    h.state_mut()
        .set(false, keys::THRESHOLD, Some("0.7".into()));
    settle(&mut h);
    h.get_by_role_and_label(Role::Button, "Apply…").click();
    until_applied(&mut h);
    h.get_by_label("Not saved: no");
    assert_eq!(h.state().system.changes(), vec![keys::THRESHOLD]);
    assert_eq!(std::fs::read_to_string(&system).unwrap(), EXAMPLE);
}

#[test]
fn discard_puts_everything_back() {
    let (w, _, _) = window(Page::Liveness, "discard", None, refuse);
    let mut h = harness(w, WIDE, Theme::Light);
    h.get_by_role_and_label(Role::RadioButton, "Strict").click();
    settle(&mut h);
    assert_eq!(h.state().system.changes(), vec![keys::LIVENESS_PRESET]);
    assert_eq!(
        h.state()
            .system
            .values()
            .liveness_residual_motion_threshold(),
        0.3
    );
    h.get_by_role_and_label(Role::Button, "Discard").click();
    settle(&mut h);
    assert_eq!(h.state().system.changes(), vec![]);
    assert_eq!(h.state().system.text, EXAMPLE);
}

#[test]
fn without_the_helper_there_is_no_apply() {
    let (mut w, _, _) = window(Page::Matching, "nohelper", None, refuse);
    w.helper = false;
    let mut h = harness(w, WIDE, Theme::Light);
    h.state_mut()
        .set(false, keys::THRESHOLD, Some("0.7".into()));
    settle(&mut h);
    let apply = h.get_by_role_and_label(Role::Button, "Apply…");
    assert!(apply.accesskit_node().is_disabled());
}

#[test]
fn your_values_save_to_your_file_at_once() {
    let (w, system, mine) = window(Page::You, "yours", None, refuse);
    let mut h = harness(w, WIDE, Theme::Light);
    h.get_by_label_contains("Same as system (0.60).");
    h.state_mut().set(true, keys::THRESHOLD, Some("0.7".into()));
    settle(&mut h);
    assert_eq!(std::fs::read_to_string(&mine).unwrap(), "threshold = 0.7\n");
    assert_eq!(std::fs::read_to_string(&system).unwrap(), EXAMPLE);
    assert!(
        h.query_by_role_and_label(Role::Button, "Apply…").is_none(),
        "nothing for everyone changed"
    );
    h.get_by_label_contains("System setting: 0.60.");
}

#[test]
fn a_looser_value_of_yours_says_it_is_ignored() {
    let (w, _, _) = window(
        Page::You,
        "looser",
        Some("threshold = 0.5\ndevice = \"/dev/video0\"\n"),
        refuse,
    );
    let h = harness(w, WIDE, Theme::Light);
    h.get_by_label("Ignored: looser than the system setting (0.60).");
    h.get_by_label("Ignored: not a valid IR sensor on this system.");
}

#[test]
fn a_new_model_says_everyone_enrols_again() {
    let (w, _, _) = window(Page::Models, "model", None, refuse);
    let mut h = harness(w, WIDE, Theme::Light);
    // The detector part of the tag depends on which models are installed here.
    let before = FaceAuthConfig::from_toml(EXAMPLE).unwrap().model_tag();
    h.get_by_label(&format!("Tagged with {before}."));
    h.state_mut().set(
        false,
        keys::MODEL_PATH,
        Some(keys::string("/usr/local/share/face-auth/mine.onnx")),
    );
    settle(&mut h);
    let after = h.state().system.values().model_tag();
    assert!(after.starts_with("mine.onnx"), "{after}");
    h.get_by_label(&format!(
        "Changing from {before} to {after}. All users must re-enrol after applying."
    ));
}

#[test]
fn the_model_paths_cannot_be_typed_in() {
    let (w, _, _) = window(Page::Models, "locked", None, refuse);
    let mut h = harness(w, WIDE, Theme::Light);
    let before = h.state().system.values().model_tag();
    for label in ["Recognition model", "Detector model"] {
        h.get_by_role_and_label(Role::TextInput, label).click();
        settle(&mut h);
        h.get_by_role_and_label(Role::TextInput, label)
            .type_text("/tmp/mine.onnx");
        h.key_press(egui::Key::Enter);
        settle(&mut h);
    }
    assert_eq!(h.state().system.values().model_tag(), before);
    assert!(
        h.query_by_role_and_label(Role::Button, "Apply…").is_none(),
        "nothing changed"
    );
}

#[test]
fn a_model_path_users_can_write_is_flagged_before_apply() {
    let (w, _, _) = window(Page::Models, "untrusted", None, refuse);
    let mut h = harness(w, WIDE, Theme::Light);
    let dir = std::env::temp_dir().join(format!(
        "vinoauthface-settings-model-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let model = dir.join("mine.onnx");
    std::fs::write(&model, b"x").unwrap();
    h.state_mut().set(
        false,
        keys::MODEL_PATH,
        Some(keys::string(&model.display().to_string())),
    );
    settle(&mut h);
    let flagged = h.query_all_by_label_contains("Apply will reject this path:");
    assert_eq!(flagged.count(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Stands in for `pkexec vinoauthface-helper enrol-guided`: one step, then
/// waits for a line on stdin. Enter saves; "cancel" stops as the CLI does.
fn fake_enrolment(append: bool) -> std::io::Result<std::process::Child> {
    let saved = if append {
        "Added 1 embeddings for 'dev' (11 total)"
    } else {
        "Saved 1 embeddings for 'dev'"
    };
    let script = format!(
        "echo 'step 1/6 straight: Look straight at the camera. (Enter skips)'; echo '  hint too-far: Move closer.'; \
         read l; if [ \"$l\" = cancel ]; then echo 'Error: enrolment cancelled; no templates were saved' >&2; exit 1; fi; \
         echo '  kept 1/2'; echo \"{saved}\""
    );
    std::process::Command::new("sh")
        .args(["-c", &script])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
}

/// Frames until the fake enrolment shows `label`.
fn until_shown(h: &mut Harness<'_, SettingsWindow>, label: &str) {
    // By the clock, not a count of frames: under a full parallel test run the
    // shell that stands in for the CLI can take seconds to start.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while std::time::Instant::now() < deadline {
        settle(h);
        if h.query_by_label(label).is_some() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("{label:?} never showed");
}

#[test]
fn guided_enrolment_shows_each_step_and_its_hint() {
    let (mut w, _, _) = window(Page::Face, "guided", None, refuse);
    w.enrolled = Some(false);
    let mut h = harness(w, WIDE, Theme::Light);
    h.get_by_label("Not enrolled");
    assert!(
        h.query_by_role_and_label(Role::Button, "Add").is_none(),
        "Add poses is hidden before enrolment"
    );
    h.get_by_role_and_label(Role::Button, "Start").click();
    until_shown(&mut h, "Look straight at the camera.");
    until_shown(&mut h, "Move closer.");
    h.get_by_label("Step 1 of 6 · 0 of 2 captured");
    assert!(unnamed_controls(&h).is_empty());
    h.get_by_role_and_label(Role::Button, "Skip this step")
        .click();
    until_shown(&mut h, "Saved 1 embeddings for 'dev'");
    h.get_by_label("Enrolled");
    h.get_by_role_and_label(Role::Button, "Add");
}

#[test]
fn stopping_guided_enrolment_saves_nothing() {
    let (w, _, _) = window(Page::Face, "stop", None, refuse);
    let mut h = harness(w, WIDE, Theme::Light);
    // Enrolled already: adding poses is one click, replacing them two.
    h.get_by_role_and_label(Role::Button, "Enrol again…")
        .click();
    settle(&mut h);
    h.get_by_label("Replaces your saved face data.");
    h.get_by_role_and_label(Role::Button, "Cancel").click();
    settle(&mut h);
    h.get_by_role_and_label(Role::Button, "Add").click();
    until_shown(&mut h, "Look straight at the camera.");
    h.get_by_role_and_label(Role::Button, "Stop").click();
    until_shown(&mut h, "Enrolment stopped. No templates were saved.");
}

#[test]
fn the_camera_list_puts_ir_sensors_first_and_virtual_ones_last() {
    let cam = |path: &str, ir, virtual_| Cam {
        path: path.into(),
        name: String::new(),
        ir,
        virtual_,
    };
    // Numeric order, as list_video_devices gives it: the loopback is video0.
    let mut list = vec![
        cam("/dev/video0", false, true),
        cam("/dev/video1", false, false),
        cam("/dev/video2", true, false),
    ];
    sort_cameras(&mut list, &["/dev/video2".into()]);
    let order: Vec<_> = list.iter().map(|c| c.path.as_str()).collect();
    assert_eq!(order, ["/dev/video2", "/dev/video1", "/dev/video0"]);
}

#[test]
fn auto_detect_names_its_pick_and_a_virtual_camera_is_flagged() {
    let (w, _, _) = window(Page::Camera, "camera", None, refuse);
    let mut h = harness(w, WIDE, Theme::Light);
    // The shipped example sets no device: auto-detect, and what it would pick.
    let shown = |h: &Harness<'_, SettingsWindow>| {
        h.get_by_role_and_label(Role::ComboBox, "IR camera")
            .accesskit_node()
            .value()
            .map(|v| v.to_string())
    };
    assert_eq!(
        shown(&h).as_deref(),
        Some("Auto-detect: Integrated IR Camera (/dev/video2)")
    );
    h.state_mut()
        .set(false, keys::DEVICE, Some(keys::string("/dev/video10")));
    settle(&mut h);
    assert_eq!(
        shown(&h).as_deref(),
        Some("Dummy video device (/dev/video10), virtual")
    );
    h.get_by_label("Virtual camera — for testing only.");
    h.state_mut()
        .set(false, keys::DEVICE, Some(keys::string("/dev/video0")));
    settle(&mut h);
    h.get_by_label("Not an IR camera. Face unlock needs infrared.");
}

/// The clean-up verbs the window asked the helper for, across tests.
static CLEANED: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn fake_clean_up(verb: &str) -> Result<String, String> {
    CLEANED.lock().unwrap_or_else(|e| e.into_inner()).push(verb.to_string());
    Ok(format!("Did {verb}."))
}

/// Tall enough that the Models page's last group is on screen to click.
const TALL: [f32; 2] = [860.0, 1400.0];

#[test]
fn unused_models_are_listed_and_deleting_them_confirms_in_place() {
    let (w, _, _) = window(Page::Models, "unused", None, refuse);
    let mut h = harness(w, TALL, Theme::Light);
    h.get_by_label("spare.onnx, 1.5 kB.");
    h.get_by_label("2.5 kB. Rebuilds automatically on the next unlock.");
    h.get_by_role_and_label(Role::Button, "Delete… the unused models")
        .click();
    settle(&mut h);
    h.get_by_label("Deletes spare.onnx, 1.5 kB.");
    assert!(unnamed_controls(&h).is_empty());
    h.get_by_role_and_label(Role::Button, "Cancel").click();
    settle(&mut h);
    assert!(
        h.query_by_role_and_label(Role::Button, "Delete").is_none(),
        "cancelled"
    );
    assert!(
        !CLEANED
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .any(|v| v == "delete-unused-models"),
        "nothing ran on Cancel"
    );
    h.get_by_role_and_label(Role::Button, "Delete… the unused models")
        .click();
    settle(&mut h);
    h.get_by_role_and_label(Role::Button, "Delete").click();
    until_shown(&mut h, "Did delete-unused-models.");
    assert!(CLEANED
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .any(|v| v == "delete-unused-models"));
}

#[test]
fn the_compiled_cache_clears_without_a_confirmation() {
    let (w, _, _) = window(Page::Models, "cache", None, refuse);
    let mut h = harness(w, TALL, Theme::Dark);
    h.get_by_role_and_label(Role::Button, "Clear the compiled cache")
        .click();
    until_shown(&mut h, "Did clear-cache.");
    assert!(CLEANED.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|v| v == "clear-cache"));
}

#[test]
fn the_models_in_use_are_never_offered() {
    let (w, system, _) = window(Page::Models, "inuse", None, refuse);
    let share = system.parent().unwrap().join("share");
    // Configured by name in the scratch directory: in use, so not listed.
    let text = format!(
        "model_path = \"{0}/spare.onnx\"\ndetector_model_path = \"{0}/det.onnx\"\n",
        share.display()
    );
    std::fs::write(&system, text).unwrap();
    let mut w = w;
    w.system.reload();
    let h = harness(w, TALL, Theme::Light);
    h.get_by_label("None.");
    assert!(h
        .query_by_role_and_label(Role::Button, "Delete… the unused models")
        .is_none());
}

#[test]
fn inapplicable_rows_hide_when_their_parent_setting_is_off() {
    let (w, _, _) = window(Page::Liveness, "conditional", None, refuse);
    let mut h = harness(w, TALL, Theme::Light);
    open_drawer(&mut h);
    h.get_by_role_and_label(Role::SpinButton, "Face motion");
    h.get_by_role_and_label(Role::RadioButton, "Off").click();
    settle(&mut h);
    assert!(h
        .query_by_role_and_label(Role::SpinButton, "Face motion")
        .is_none());
    h.get_by_role_and_label(Role::RadioButton, "Standard")
        .click();
    settle(&mut h);
    h.get_by_role_and_label(Role::SpinButton, "Face motion");

    h.get_by_role_and_label(Role::Tab, "Models").click();
    settle(&mut h);
    assert!(h
        .query_by_role_and_label(Role::RadioGroup, "Device")
        .is_none());
    h.get_by_role_and_label(Role::RadioButton, "OpenVINO")
        .click();
    settle(&mut h);
    h.get_by_role_and_label(Role::RadioGroup, "Device");
    for label in ["Auto", "NPU", "GPU", "CPU"] {
        h.get_by_role_and_label(Role::RadioButton, label);
    }

    h.get_by_role_and_label(Role::Tab, "Security").click();
    settle(&mut h);
    h.get_by_role_and_label(Role::RadioGroup, "Delay applies to");
    h.state_mut()
        .set(false, keys::START_DELAY_MS, Some("0".into()));
    settle(&mut h);
    assert!(h
        .query_by_role_and_label(Role::RadioGroup, "Delay applies to")
        .is_none());
}

#[test]
fn the_system_title_bar_is_off_until_switched_on_and_stays_out_of_face_auth_toml() {
    let (mut w, system, mine) = window(Page::Appearance, "title-bar", None, refuse);
    let file = system.with_file_name("window.toml");
    assert_eq!(files::WindowLook::load(&file), files::WindowLook::default());
    w.window_file.clone_from(&file);
    w.app_title_bar = true;
    let mut h = harness(w, WIDE, Theme::Light);
    h.get_by_role_and_label(Role::Switch, "System title bar")
        .click_accesskit();
    settle(&mut h);
    assert!(!h.state().app_title_bar);
    let saved = files::WindowLook::load(&file);
    assert_eq!(
        saved,
        files::WindowLook {
            theme: "system".to_string(),
            system_title_bar: true,
            system_colors: false,
        }
    );
    assert!(!mine.exists());
}

#[test]
fn the_system_colors_are_kept_beside_the_title_bar() {
    let (_w, system, _mine) = window(Page::Appearance, "system-colors", None, refuse);
    let file = system.with_file_name("window.toml");
    let look = files::WindowLook {
        theme: "dark".to_string(),
        system_title_bar: false,
        system_colors: true,
    };
    look.save(&file).unwrap();
    assert_eq!(files::WindowLook::load(&file), look);
}

#[test]
fn switching_theme_mode_saves_immediately_without_staging_apply() {
    let (mut w, system, mine) = window(Page::Appearance, "theme-mode", None, refuse);
    let file = system.with_file_name("window.toml");
    w.window_file.clone_from(&file);
    let mut h = harness(w, WIDE, Theme::Light);
    h.get_by_role_and_label(Role::RadioButton, "Dark").click();
    settle(&mut h);
    assert_eq!(h.state().look.theme, "dark");
    assert_eq!(
        files::WindowLook::load(&file),
        files::WindowLook {
            theme: "dark".to_string(),
            system_title_bar: false,
            system_colors: false,
        }
    );
    assert!(h.state().system.changes().is_empty());
    assert!(h.query_by_role_and_label(Role::Button, "Apply…").is_none());
    assert!(!mine.exists());
}

fn drawer_label(h: &Harness<'_, SettingsWindow>) -> Option<String> {
    h.query_all_by_role(Role::Button)
        .filter_map(|n| n.accesskit_node().label())
        .find(|label| label.starts_with("Advanced"))
}

/// Opens the page's drawer and waits for it to finish sliding.
fn open_drawer(h: &mut Harness<'_, SettingsWindow>) {
    let label = drawer_label(h).expect("no drawer");
    h.get_by_role_and_label(Role::Button, &label).click();
    h.run_steps(60);
    let button = h.get_by_role_and_label(Role::Button, &label);
    assert_eq!(button.accesskit_node().data().is_expanded(), Some(true), "off screen?");
}

#[test]
fn only_the_everyday_sliders_show_until_the_drawer_is_opened() {
    for (page, everyday, all) in [
        (Page::Matching, vec!["Scan time"], 6),
        (Page::Liveness, vec![], 2),
        (Page::Security, vec!["Scan start delay", "Failures allowed"], 3),
        (Page::You, vec!["Scan time"], 7),
    ] {
        let (mut w, _, _) = window(page, "drawer", None, refuse);
        overriding_all(&mut w);
        let mut h = harness(w, TALL, Theme::Light);
        assert_eq!(h.query_all_by_role(Role::Slider).count(), everyday.len(), "{}", page.title());
        for title in everyday {
            h.get_by_role_and_label(Role::Slider, title);
        }
        assert_eq!(drawer_label(&h).as_deref(), Some("Advanced"), "{}", page.title());
        open_drawer(&mut h);
        assert_eq!(h.query_all_by_role(Role::Slider).count(), all, "{}", page.title());
    }
}

#[test]
fn a_shut_drawer_says_what_it_hides() {
    let (mut w, _, _) = window(Page::Security, "drawer-warns", None, refuse);
    w.system.set(keys::LOCKOUT_BASE_DELAY_MS, Some("0".into()));
    let h = harness(w, TALL, Theme::Light);
    assert_eq!(drawer_label(&h).as_deref(), Some("Advanced (1 changed)"));
    h.get_by_label("An advanced setting needs attention.");

    let text = "detector_threshold = 0.4\n";
    let (w, _, _) = window(Page::You, "drawer-ignored", Some(text), refuse);
    let h = harness(w, TALL, Theme::Light);
    h.get_by_label("An advanced setting needs attention.");
}

fn press(h: &mut Harness<'_, SettingsWindow>, slider: &str, key: egui::Key) {
    h.get_by_role_and_label(Role::Slider, slider).focus();
    settle(h);
    h.key_press(key);
    settle(h);
}

#[test]
fn turning_face_motion_off_by_its_slider_keeps_the_sliders() {
    let (w, _, _) = window(Page::Liveness, "motion-off", None, refuse);
    let mut h = harness(w, TALL, Theme::Light);
    open_drawer(&mut h);
    press(&mut h, "Face motion", egui::Key::Home);
    assert_eq!(h.state().system.values().liveness_motion_threshold(), 0.0);
    h.get_by_label("A still photo or video replay could unlock this computer.");
    press(&mut h, "Face motion", egui::Key::End);
    assert_eq!(h.state().system.values().liveness_motion_threshold(), 0.1);
}

#[test]
fn non_rigid_motion_turns_off_under_the_strict_preset() {
    let (w, _, _) = window(Page::Liveness, "strict-off", None, refuse);
    let mut h = harness(w, TALL, Theme::Light);
    h.get_by_role_and_label(Role::RadioButton, "Strict").click();
    settle(&mut h);
open_drawer(&mut h);
    click_choice(&mut h, "Non-rigid motion", "Not required");
    let residual = h.state().system.values().liveness_residual_motion_threshold();
    assert_eq!(residual, 0.0);
}

fn click_choice(h: &mut Harness<'_, SettingsWindow>, title: &str, choice: &str) {
    h.get_by_role_and_label(Role::RadioGroup, title)
        .get_by_role_and_label(Role::RadioButton, choice)
        .click();
    settle(h);
}

fn is_picked(h: &Harness<'_, SettingsWindow>, title: &str, choice: &str) -> bool {
    h.get_by_role_and_label(Role::RadioGroup, title)
        .get_by_role_and_label(Role::RadioButton, choice)
        .accesskit_node()
        .toggled()
        == Some(accesskit::Toggled::True)
}

#[test]
fn an_ignored_value_of_yours_can_be_reset() {
    let text = "threshold = 0.5\ndetector_threshold = 0.4\n";
    let (w, _, mine) = window(Page::You, "reset-ignored", Some(text), refuse);
    let mut h = harness(w, TALL, Theme::Light);
    open_drawer(&mut h);
    assert!(is_picked(&h, "Match threshold", "Custom (0.50)"));
    click_choice(&mut h, "Match threshold", "Same as system");
    h.get_by_role_and_label(Role::Button, "Use system Face detection").click();
    settle(&mut h);
    h.get_by_label_contains("Same as system (0.60).");
    h.get_by_role_and_label(Role::Button, "Override Face detection");
    let saved = std::fs::read_to_string(&mine).unwrap();
    assert!(saved.lines().all(|l| l.is_empty() || l.starts_with('#')), "{saved}");
}

#[test]
fn a_named_choice_writes_its_value_and_the_default_writes_none() {
    let (w, _, _) = window(Page::Security, "named", None, refuse);
    let mut h = harness(w, TALL, Theme::Light);
    open_drawer(&mut h);
    click_choice(&mut h, "Maximum cooldown", "15 min");
    assert_eq!(h.state().system.values().lockout_max_delay_ms, Some(900_000));
    click_choice(&mut h, "Maximum cooldown", "5 min");
    assert_eq!(h.state().system.values().lockout_max_delay_ms, None);
}

#[test]
fn your_choices_are_only_the_stricter_ones() {
    let (mut w, _, _) = window(Page::You, "stricter", None, refuse);
    w.system.set(keys::THRESHOLD, Some("0.65".into()));
    let mut h = harness(w, TALL, Theme::Light);
    let group = h.get_by_role_and_label(Role::RadioGroup, "Match threshold");
    let offered: Vec<_> = group
        .query_all_by_role(Role::RadioButton)
        .filter_map(|n| n.accesskit_node().label())
        .collect();
    assert_eq!(offered, ["Same as system", "Very strict"]);
    click_choice(&mut h, "Match threshold", "Very strict");
    assert_eq!(h.state().user.values().threshold, Some(0.7));
}

#[test]
fn a_slider_of_yours_opens_on_override_and_writes_nothing_until_moved() {
    let (w, _, mine) = window(Page::You, "override", None, refuse);
    let mut h = harness(w, TALL, Theme::Light);
    assert!(h.query_by_role_and_label(Role::Slider, "Scan time").is_none());
    h.get_by_role_and_label(Role::Button, "Override Scan time").click();
    settle(&mut h);
    assert!(!mine.exists());
    press(&mut h, "Scan time", egui::Key::End);
    assert_eq!(h.state().user.values().scan_duration_ms, Some(15_000));
}

#[test]
fn values_set_by_hand_outside_the_sliders_show_and_survive() {
    let text = "threshold = 0.8\nscan_duration_ms = 25000\ncapture_timeout_ms = 200\n\
                detector_threshold = 0.9\nmin_face_size_ratio = 0.6\n\
                tray_idle_minutes = 45\nliveness.motion_threshold = 0.5\n";
    for page in [Page::You, Page::Matching, Page::Liveness] {
        let (mut w, system, mine) = window(page, "by-hand", Some(text), refuse);
        std::fs::write(&system, text).unwrap();
        w.system.reload();
        let mut h = harness(w, TALL, Theme::Light);
        open_drawer(&mut h);
        assert_eq!(h.state().system.changes(), vec![], "{}", page.title());
        assert_eq!(std::fs::read_to_string(&mine).unwrap(), text);
        let shows = |title: &str, value: f64| {
            let node = h.get_by_role_and_label(Role::Slider, title);
            let shown = node.accesskit_node().numeric_value().unwrap();
            assert!((shown - value).abs() < 1e-6, "{title}: {shown}");
        };
        match page {
            Page::Liveness => shows("Face motion", 0.5),
            _ => {
                shows("Scan time", 25.0);
                shows("Camera timeout", 0.2);
                shows("Face detection", 0.9);
                shows("Smallest face", 60.0);
            }
        }
        if page == Page::Matching {
            assert!(is_picked(&h, "Match threshold", "Custom (0.80)"));
        }
        if page == Page::You {
            assert!(is_picked(&h, "Hide tray icon after", "Custom (45 min)"));
        }
    }
}

#[test]
fn a_cooldown_of_zero_says_lockout_is_off() {
    let (mut w, _, _) = window(Page::Security, "no-lockout", None, refuse);
    w.system.set(keys::LOCKOUT_BASE_DELAY_MS, Some("0".into()));
    let mut h = harness(w, TALL, Theme::Light);
    open_drawer(&mut h);
    h.get_by_label("Off: failed scans are never slowed down.");
}

#[test]
fn a_pause_as_long_as_the_scan_warns() {
    let (mut w, _, _) = window(Page::Matching, "pause", None, refuse);
    w.system.set(keys::SCAN_INTERVAL_MS, Some("5000".into()));
    let mut h = harness(w, TALL, Theme::Light);
    open_drawer(&mut h);
    h.get_by_label_contains("so a face can't unlock");
}

/// Your sliders, all opened.
fn overriding_all(w: &mut SettingsWindow) {
    w.overriding.extend(keys::ALL);
}

#[test]
fn no_label_runs_under_a_control() {
    for page in [Page::Matching, Page::Liveness, Page::Security, Page::You] {
        for size in [[380.0, 2400.0], TALL, [1130.0, 1400.0], [1440.0, 1400.0]] {
            for open in [false, true] {
                let (mut w, _, _) = window(page, "overlap", None, refuse);
                if open {
                    overriding_all(&mut w);
                }
                let mut h = harness(w, size, Theme::Light);
                open_drawer(&mut h);
                let labels: Vec<_> = h.query_all_by_role(Role::Label).collect();
                assert!(labels.len() > 4, "{} {size:?}", page.title());
                for role in [Role::Slider, Role::SpinButton, Role::RadioButton, Role::Button] {
                    for control in h.query_all_by_role(role) {
                        let rect = control.rect().shrink(1.0);
                        assert!(rect.right() <= size[0], "{} {size:?}: {control:?}", page.title());
                        for label in &labels {
                            assert!(
                                !rect.intersects(label.rect()),
                                "{} {size:?}: {control:?} over {label:?}",
                                page.title()
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn the_bars_on_a_page_line_up() {
    for page in [Page::Matching, Page::Liveness, Page::Security, Page::You] {
        for size in [TALL, [380.0, 2400.0]] {
            let (mut w, _, _) = window(page, "line-up", None, refuse);
            overriding_all(&mut w);
            let mut h = harness(w, size, Theme::Light);
            open_drawer(&mut h);
            for role in [Role::Slider, Role::SpinButton] {
                let spans: Vec<_> =
                    h.query_all_by_role(role).map(|n| n.rect().x_range()).collect();
                assert!(spans.len() > 1);
                for span in &spans {
                    let off = (span.min - spans[0].min).abs().max((span.max - spans[0].max).abs());
                    assert!(off < 1.0, "{} {role:?}: {spans:?}", page.title());
                }
            }
        }
    }
}

#[test]
fn number_boxes_end_where_the_switches_do() {
    let (w, _, _) = window(Page::Security, "right-edge", None, refuse);
    let h = harness(w, TALL, Theme::Light);
    let switch = h.get_by_role_and_label(Role::Switch, "Skip over SSH").rect().right();
    let number = h.get_by_role_and_label(Role::SpinButton, "Scan start delay").rect().right();
    assert!((switch - number).abs() < 2.0, "{switch} {number}");
}
