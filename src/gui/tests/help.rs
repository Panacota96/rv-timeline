//! The "How to use" panel (R-045): every field the GUI draws has its help in English, Spanish and French, no help
//! entry is orphaned, the registry matches the GUI source, the panel opens on the current screen and closes with
//! Escape, and the quick guides' field reference is generated from the same data.
//!
//! Regenerate the guides' blocks after changing the help data: `RAKVOR_BLESS_DOCS=1 cargo test -p rv-timeline-gui --test help`.

use eframe::egui;
use rv_timeline_gui::{
    app::HashInvApp,
    help::{self, Catalog},
    help_fields::SCREENS,
    state::GuiState,
};
use std::path::{Path, PathBuf};

const LANGS: &[&str] = &["en", "es", "fr"];
const CATALOG: Catalog = |l| rv_timeline_core::i18n::catalog(l).root();

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn frame(
    app: &mut HashInvApp,
    ctx: &egui::Context,
    events: Vec<egui::Event>,
) -> Vec<(String, egui::Pos2)> {
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280.0, 900.0),
        )),
        focused: true,
        events,
        ..Default::default()
    };
    let mut out = ctx.run_ui(raw, |ui| app.draw(ui));
    // Nothing is rendered: drop the font textures on purpose.
    out.textures_delta.clear();
    out.shapes
        .into_iter()
        .filter_map(|s| match s.shape {
            egui::Shape::Text(t) => {
                Some((t.galley.text().to_owned(), t.pos + t.galley.size() * 0.5))
            }
            _ => None,
        })
        .collect()
}

fn click(a: &mut HashInvApp, ctx: &egui::Context, label: &str) {
    frame(a, ctx, vec![]);
    let labels = frame(a, ctx, vec![]);
    let pos = labels
        .iter()
        .find(|(t, _)| t == label)
        .unwrap_or_else(|| panic!("missing {label}"))
        .1;
    for pressed in [true, false] {
        frame(
            a,
            ctx,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                },
            ],
        );
    }
}

#[test]
fn help_data_is_complete_in_every_language_and_nothing_is_orphaned() {
    let problems = help::problems(CATALOG, SCREENS, LANGS);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    // The check finds what it should: a field missing from the data, an orphaned entry.
    const EXTRA: &[help::Screen] = &[help::Screen {
        id: "main",
        fields: &[help::field("no_such_field", "start")],
    }];
    let p = help::problems(CATALOG, EXTRA, LANGS);
    assert!(
        p.iter()
            .any(|l| l.contains("no_such_field.meaning is missing"))
    );
    assert!(p.iter().any(|l| l.contains("help.viewer is orphaned")));
    assert!(p.iter().any(|l| l.contains("field.start is orphaned")));
}

#[test]
fn registry_matches_the_gui_source() {
    let app = std::fs::read_to_string(root().join("src/gui/src/app.rs")).unwrap();
    let problems = help::source_problems(SCREENS, &[&app]);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    for lang in LANGS {
        let ui = &CATALOG(lang)["ui"];
        let labels: Vec<_> = SCREENS[0]
            .fields
            .iter()
            .filter_map(|f| ui[f.label].as_str())
            .filter(|label| label.starts_with("rv-"))
            .collect();
        assert_eq!(labels, rv_timeline_gui::state::supported_tools());
    }
    let bad = "x.field_tip(r, \"verify\", \"nope\")";
    assert!(!help::source_problems(SCREENS, &[&app, bad]).is_empty());
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("folder");
    for e in std::fs::read_dir(from).expect("read folder") {
        let e = e.expect("entry");
        let t = to.join(e.file_name());
        if e.file_type().expect("type").is_dir() {
            copy_dir(&e.path(), &t);
        } else {
            std::fs::copy(e.path(), &t).expect("copy");
        }
    }
}

#[test]
fn every_control_is_drawn_and_help_follows_the_current_screen() {
    let dir = tempfile::tempdir().unwrap();
    let case = dir.path().join("case");
    copy_dir(&root().join("examples/sample/case"), &case);
    let mut s = GuiState {
        timestamp: false,
        ..Default::default()
    };
    s.set_case_dir(&case.display().to_string());
    let mut a = HashInvApp::from_state(s);
    let ctx = egui::Context::default();
    frame(&mut a, &ctx, vec![]);
    let labels = frame(&mut a, &ctx, vec![]);
    assert!(labels.iter().any(|(t, _)| t == "Case folder *"));
    check_panel(&mut a, &ctx, "main", "viewer");
    let (cfg, opts) = a.state().to_config().unwrap();
    assert!(cfg.preamble.iter().any(|(k, _)| k == "ui_help_opened"));
    a.state_mut().start();
    frame(&mut a, &ctx, vec![]);
    let s = a.state_mut();
    rv_timeline_core::run::run_timeline(
        &cfg,
        &opts,
        &mut |e| s.apply(e),
        &std::sync::atomic::AtomicBool::new(false),
    )
    .unwrap();
    assert!(s.load_results());
    frame(&mut a, &ctx, vec![]);
    a.state_mut().open_view_page();
    a.state_mut().select_event(Some(0));
    frame(&mut a, &ctx, vec![]);
    check_panel(&mut a, &ctx, "viewer", "main");
    let mut expected = Vec::new();
    for screen in SCREENS {
        for f in screen.fields {
            if !cfg!(windows) && matches!(f.id, "browse" | "browse_cert") {
                continue;
            }
            expected.push((screen.id.to_owned(), f.id.to_owned()));
        }
    }
    expected.sort();
    let mut drawn = a.help().drawn();
    drawn.sort();
    assert_eq!(drawn, expected);
}

#[test]
fn required_fields_are_marked_in_the_form() {
    for lang in LANGS {
        let mut h = help::Help::new(CATALOG, SCREENS);
        h.set_lang(lang);
        let ui = &rv_timeline_core::i18n::catalog(lang).root()["ui"];
        assert_eq!(
            h.field_label("main", "case_dir"),
            format!(
                "{}{}",
                ui["case_dir"].as_str().unwrap(),
                help::REQUIRED_MARK
            )
        );
        assert_eq!(
            h.field_label("main", "examiner"),
            ui["examiner"].as_str().unwrap()
        );
        assert_eq!(
            h.field_label("main", "start"),
            ui["start"].as_str().unwrap()
        );
    }
}

fn check_panel(a: &mut HashInvApp, ctx: &egui::Context, screen: &str, other: &str) {
    let before = a.state().ui_actions.len();
    click(a, ctx, "How to use");
    assert!(a.help().is_open());
    assert_eq!(a.help().shown_screen(), screen);
    click(
        a,
        ctx,
        CATALOG("en")["help"][other]["title"].as_str().unwrap(),
    );
    assert_eq!(a.help().shown_screen(), other);
    frame(
        a,
        ctx,
        vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        }],
    );
    assert!(!a.help().is_open());
    let actions: Vec<_> = a.state().ui_actions[before..]
        .iter()
        .map(|(k, _)| k.as_str())
        .collect();
    assert_eq!(
        actions,
        [
            "ui_help_opened",
            "ui_help_screen_selected",
            "ui_help_closed"
        ]
    );
}

fn guide_path(lang: &str) -> PathBuf {
    match lang {
        "en" => root().join("docs/quick-guide.md"),
        l => root().join(format!("docs/quick-guide.{l}.md")),
    }
}

#[test]
fn quick_guides_field_reference_is_generated_from_the_help_data() {
    let bless = std::env::var_os("RAKVOR_BLESS_DOCS").is_some();
    for lang in LANGS {
        let p = guide_path(lang);
        // A Windows checkout may hold CRLF copies: compare the text, not the line endings.
        let doc = std::fs::read_to_string(&p).unwrap().replace("\r\n", "\n");
        let block = help::markdown(CATALOG, SCREENS, lang);
        let want = help::replace_block(&doc, &block).unwrap_or_else(|| {
            panic!(
                "{}: no {} ... {} block",
                p.display(),
                help::BEGIN,
                help::END
            )
        });
        if bless {
            std::fs::write(&p, &want).unwrap();
        } else {
            assert!(
                doc == want,
                "{} is out of date: run RAKVOR_BLESS_DOCS=1 cargo test -p rv-timeline-gui --test help",
                p.display()
            );
        }
    }
}

/// The panel's own controls are drawn in help.rs (not scanned by the docs test): the guides name them.
#[test]
fn quick_guides_name_the_help_button_and_close() {
    for lang in LANGS {
        let doc = std::fs::read_to_string(guide_path(lang)).unwrap();
        for k in ["open", "close", "guide_open"] {
            let label = CATALOG(lang)["help"]["panel"][k].as_str().unwrap();
            assert!(
                doc.contains(&format!("**{label}**")),
                "{lang} quick guide lacks **{label}**"
            );
        }
    }
}
