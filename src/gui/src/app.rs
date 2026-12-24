//! The window. Drawing only: rules live in `state.rs` and `viewer.rs`, work lives in the core (worker thread).
//! Rakvor dark theme; interface language EN/ES/FR switchable at any time (texts from i18n "ui").

use crate::state::{GuiState, Phase, ZONE_CHOICES, supported_tools};
use crate::viewer::Filters;
use eframe::egui;
use rv_timeline_core::engine::{self, DisplayZone};
use rv_timeline_core::model::{RunStatus, Severity, TimeEvent, ZoneInfo};
use rv_timeline_core::{Event, RunSummary, TOOL_VERSION, i18n};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

// Rakvor palette
const NIGHT: egui::Color32 = egui::Color32::from_rgb(0x0D, 0x11, 0x17);
const NIGHT2: egui::Color32 = egui::Color32::from_rgb(0x1A, 0x1F, 0x26);
const BLUE: egui::Color32 = egui::Color32::from_rgb(0x2A, 0x5C, 0xFF);
const VIOLET: egui::Color32 = egui::Color32::from_rgb(0x6B, 0x00, 0xFF);
const CYAN: egui::Color32 = egui::Color32::from_rgb(0x00, 0xE5, 0xFF);
const MIST: egui::Color32 = egui::Color32::from_rgb(0xE6, 0xE6, 0xE6);
const GREY: egui::Color32 = egui::Color32::from_rgb(0x9A, 0xA4, 0xB2);
const AMBER: egui::Color32 = egui::Color32::from_rgb(0xFF, 0xB0, 0x40);
const RED: egui::Color32 = egui::Color32::from_rgb(0xFF, 0x6B, 0x6B);
const GREEN: egui::Color32 = egui::Color32::from_rgb(0x4C, 0xD9, 0x7B);
const UI_LANGS: [(&str, &str); 3] = [("en", "English"), ("es", "Español"), ("fr", "Français")];
/// Height of one timeline row (two text lines); every row has it, so only visible rows are drawn.
const ROW_H: f32 = 40.0;

enum Msg {
    Event(Event),
    Done(Result<RunSummary, String>),
}

pub struct HashInvApp {
    state: GuiState,
    help: crate::help::Help,
    rx: Option<Receiver<Msg>>,
    /// `RunFinished`, held back until the worker's result arrives: the window stays locked until then.
    final_event: Option<Event>,
    /// The thread of the last run. The process must not end before it: the core would leave the audit log open.
    worker: Option<JoinHandle<()>>,
    cancel: Arc<AtomicBool>,
    /// The user closed the window during a run: it goes away once the result has arrived.
    closing: bool,
    /// The core reported an error of the run itself (not of an item): it is in no report, only in the window.
    run_error: bool,
    started: Option<Instant>,
    notice: Option<String>,
    themed: bool,
    /// Texts being typed; applied (and audited) when the field loses focus.
    case_entry: String,
    zone_entry: String,
    from_entry: String,
    to_entry: String,
    skew_entry: String,
    max_entry: String,
}

/// Applies the Rakvor dark theme.
pub fn apply_theme(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = NIGHT;
    v.window_fill = NIGHT2;
    v.extreme_bg_color = NIGHT2; // text fields
    v.widgets.inactive.bg_stroke =
        egui::Stroke::new(1.0, egui::Color32::from_rgb(0x2B, 0x32, 0x40));
    v.widgets.noninteractive.bg_stroke =
        egui::Stroke::new(1.0, egui::Color32::from_rgb(0x2B, 0x32, 0x40));
    v.faint_bg_color = NIGHT2;
    v.override_text_color = Some(MIST);
    v.selection.bg_fill = BLUE;
    v.hyperlink_color = CYAN;
    v.widgets.inactive.bg_fill = NIGHT2;
    v.widgets.inactive.weak_bg_fill = NIGHT2;
    v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, CYAN);
    v.widgets.active.bg_fill = BLUE;
    ctx.set_visuals(v);
}

/// Interface texts in `lang`, without borrowing the state (drawing code mutates it meanwhile).
fn translator(lang: &str) -> impl Fn(&str) -> String + use<> {
    let c = i18n::catalog(lang);
    move |k: &str| c.ui(k)
}

fn sev_color(s: Severity) -> egui::Color32 {
    match s {
        Severity::High => RED,
        Severity::Medium => AMBER,
        Severity::Low => CYAN,
        Severity::Info => GREY,
    }
}

fn sev_key(s: Severity) -> &'static str {
    match s {
        Severity::High => "high",
        Severity::Medium => "medium",
        Severity::Low => "low",
        Severity::Info => "info",
    }
}

impl HashInvApp {
    pub fn new() -> Self {
        Self::from_state(GuiState::default())
    }

    /// A window over an existing state (tests, documentation screenshots).
    pub fn from_state(state: GuiState) -> Self {
        HashInvApp {
            help: crate::help::Help::new(
                |lang| i18n::catalog(lang).root(),
                crate::help_fields::SCREENS,
            ),
            case_entry: state.case_dir.clone(),
            zone_entry: if ZONE_CHOICES.contains(&state.display_zone.as_str()) {
                String::new()
            } else {
                state.display_zone.clone()
            },
            from_entry: state.from_text.clone(),
            to_entry: state.to_text.clone(),
            skew_entry: state.clock_skew_s.to_string(),
            max_entry: state.max_events.to_string(),
            state,
            rx: None,
            final_event: None,
            worker: None,
            cancel: Arc::new(AtomicBool::new(false)),
            closing: false,
            run_error: false,
            started: None,
            notice: None,
            themed: false,
        }
    }

    pub fn help(&self) -> &crate::help::Help {
        &self.help
    }

    pub fn help_mut(&mut self) -> &mut crate::help::Help {
        &mut self.help
    }

    pub fn state(&self) -> &GuiState {
        &self.state
    }

    pub fn state_mut(&mut self) -> &mut GuiState {
        &mut self.state
    }

    /// Starts from the executable's arguments: `--case-dir DIR` (RV Hub), or a case folder dropped on the .exe.
    pub fn from_launch(args: crate::launch::LaunchArgs) -> Self {
        let mut s = GuiState::default();
        let mut notes = args.notes.clone();
        let mut inputs = args.inputs.into_iter();
        if let Some(dir) = args.case_dir {
            s.set_case_dir_from_launcher(&dir);
        } else if let Some(first) = inputs.next() {
            s.set_case_dir(&first.display().to_string());
        }
        for extra in inputs {
            notes.push(format!(
                "{}: ignored (one case folder per timeline)",
                extra.display()
            ));
        }
        for n in &notes {
            s.note_launch_problem(n);
        }
        let mut app = Self::from_state(s);
        if !notes.is_empty() {
            app.notice = Some(notes.join("\n"));
        }
        app
    }

    fn start(&mut self, ctx: &egui::Context) {
        let (cfg, opts) = match self.state.to_config() {
            Ok(c) => c,
            Err(e) => {
                self.notice = Some(e);
                return;
            }
        };
        self.notice = None;
        self.state.start();
        self.cancel.store(false, Ordering::SeqCst);
        self.run_error = false;
        self.started = Some(Instant::now());
        let (tx, rx) = channel();
        self.rx = Some(rx);
        let cancel = self.cancel.clone();
        let repaint = ctx.clone();
        self.worker = Some(std::thread::spawn(move || {
            let tx2 = tx.clone();
            let r2 = repaint.clone();
            let mut sink = move |e: &Event| {
                let _ = tx2.send(Msg::Event(e.clone()));
                r2.request_repaint();
            };
            let result = rv_timeline_core::run::run_timeline(&cfg, &opts, &mut sink, &cancel);
            let _ = tx.send(Msg::Done(result));
            repaint.request_repaint();
        }));
    }

    /// Closing the window during a run cancels it, and the window stays until the result has arrived, so the core
    /// ends the audit log. That can take a while (partial reports, a timestamp request of up to 15 s, the case
    /// lock), so the window keeps drawing instead of blocking. A failure is shown instead of closing; the next close
    /// goes through.
    fn handle_close(&mut self, ctx: &egui::Context) {
        if self.rx.is_some() && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.cancel.store(true, Ordering::SeqCst);
            self.closing = true;
            self.notice = Some(self.state.tr("closing"));
        }
        if !self.closing {
            return;
        }
        self.drain();
        if self.rx.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        }
        self.closing = false;
        self.notice = None;
        // `view_error`: the results of this run were refused when they were read back.
        if self.run_error
            || self.state.view_error.is_some()
            || matches!(self.state.phase, Phase::Failed(_))
        {
            // It may have been closed from the taskbar while minimized.
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        } else {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn drain(&mut self) {
        let Some(rx) = &self.rx else { return };
        let mut done = None;
        loop {
            let m = match rx.try_recv() {
                Ok(m) => m,
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    if let Some(e) = self.final_event.take() {
                        self.state.apply(&e);
                    }
                    if done.is_none() {
                        done = Some(Err(self.state.tr("worker_interrupted")));
                    }
                    break;
                }
            };
            if matches!(m, Msg::Done(_))
                && let Some(e) = self.final_event.take()
            {
                self.state.apply(&e);
            }
            match m {
                Msg::Event(e @ Event::RunFinished { .. }) => self.final_event = Some(e),
                Msg::Event(e) => {
                    self.run_error |= matches!(&e, Event::Error { path: None, .. });
                    if let Event::Timestamp { status, reason, .. } = &e
                        && status != "ok"
                    {
                        self.state
                            .warnings
                            .push(format!("timestamp: {}", reason.as_deref().unwrap_or("-")));
                    }
                    self.state.apply(&e)
                }
                Msg::Done(r) => done = Some(r),
            }
        }
        if let Some(r) = done {
            self.rx = None;
            self.started = None;
            // Folders can be dropped again: the refusal no longer applies.
            if self.notice.as_ref().is_some_and(|n| {
                ["en", "es", "fr"]
                    .iter()
                    .any(|l| *n == rv_timeline_core::i18n::catalog(l).ui("drop_ignored_running"))
            }) {
                self.notice = None;
            }
            match r {
                Ok(_) => {
                    self.state.load_results();
                }
                Err(e) => self.state.fail(e),
            }
        }
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        self.brand_header(ui);
        Self::update_banner(ui, &self.state.ui_lang);
    }

    /// The start-up release check (rv_timeline_core::update): a line with the release page when a newer release is
    /// published; nothing while it runs, when it is turned off or when it could not be made.
    fn update_banner(ui: &mut egui::Ui, lang: &str) {
        use rv_timeline_core::update;
        match update::gui_check() {
            Some(None) => ui
                .ctx()
                .request_repaint_after(std::time::Duration::from_millis(500)),
            Some(Some(c)) => {
                if let (Some(text), update::Check::Available { url, .. }) =
                    (update::banner(&c, "RV Timeline", lang), &c)
                {
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(egui::Color32::from_rgb(0xF5, 0xB0, 0x41), text);
                        ui.hyperlink_to(url.as_str(), url.as_str());
                    });
                }
            }
            None => {}
        }
    }

    fn brand_header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(38.0, 38.0), egui::Sense::hover());
            ui.painter().rect(
                rect,
                8.0,
                NIGHT2,
                egui::Stroke::new(2.0, BLUE),
                egui::StrokeKind::Inside,
            );
            ui.painter().text(
                rect.center() - egui::vec2(0.0, 3.0),
                egui::Align2::CENTER_CENTER,
                "RV",
                egui::FontId::proportional(16.0),
                MIST,
            );
            ui.painter().line_segment(
                [
                    rect.center() + egui::vec2(-8.0, 10.0),
                    rect.center() + egui::vec2(8.0, 10.0),
                ],
                egui::Stroke::new(2.0, CYAN),
            );
            ui.vertical(|ui| {
                ui.label(egui::RichText::new("R A K V O R").strong().size(16.0));
                let desc = i18n::catalog(&self.state.ui_lang).brand()["descriptor"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string();
                ui.label(egui::RichText::new(desc).color(CYAN).size(10.0));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let viewer = self.state.view_page && self.state.view.is_some();
                self.help
                    .how_to_use(ui, if viewer { "viewer" } else { "main" });
                let current = UI_LANGS
                    .iter()
                    .find(|(k, _)| *k == self.state.ui_lang)
                    .map(|(_, v)| *v)
                    .unwrap_or("English");
                let mut chosen = None;
                let response = egui::ComboBox::from_id_salt("ui-lang")
                    .selected_text(current)
                    .show_ui(ui, |ui| {
                        for (k, v) in UI_LANGS {
                            if ui.selectable_label(self.state.ui_lang == k, v).clicked() {
                                chosen = Some(k);
                            }
                        }
                    });
                let label = if viewer {
                    self.help.field_tip(response.response, "viewer", "ui_lang");
                    self.help.field_label("viewer", "ui_lang")
                } else {
                    self.help.field_tip(response.response, "main", "ui_lang");
                    self.help.field_label("main", "ui_lang")
                };
                if let Some(k) = chosen {
                    self.state.set_ui_lang(k);
                }
                ui.label(label);
                ui.weak(format!("RV Timeline v{}", TOOL_VERSION));
            });
        });
        ui.weak(self.state.tr("audit_note"));
        let (r, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 3.0), egui::Sense::hover());
        let third = r.width() / 3.0;
        for (i, c) in [BLUE, VIOLET, CYAN].iter().enumerate() {
            ui.painter().rect_filled(
                egui::Rect::from_min_size(
                    r.min + egui::vec2(third * i as f32, 0.0),
                    egui::vec2(third, 3.0),
                ),
                0.0,
                *c,
            );
        }
    }

    fn section_title(ui: &mut egui::Ui, text: String) {
        ui.add_space(4.0);
        ui.label(egui::RichText::new(text).color(CYAN).strong().size(15.0));
    }

    fn case_section(&mut self, ui: &mut egui::Ui, enabled: bool) {
        Self::section_title(ui, self.state.tr("case_section"));
        ui.label(self.state.tr("case_help"));
        ui.add_enabled_ui(enabled, |ui| {
            ui.horizontal(|ui| {
                ui.label(self.help.field_label("main", "case_dir"));
                let hint = self.state.tr("case_dir_hint");
                let r = ui.add(
                    egui::TextEdit::singleline(&mut self.case_entry)
                        .hint_text(hint)
                        .desired_width(420.0),
                );
                let r = self.help.field_tip(r, "main", "case_dir");
                if r.lost_focus() {
                    let entry = self.case_entry.clone();
                    self.state.set_case_dir(&entry);
                }
                #[cfg(windows)]
                if self
                    .help
                    .field_tip(ui.button(self.state.tr("browse")), "main", "browse")
                    .clicked()
                    && let Some(d) = rfd::FileDialog::new().pick_folder()
                {
                    self.case_entry = d.display().to_string();
                    let entry = self.case_entry.clone();
                    self.state.set_case_dir(&entry);
                }
            });
            let any_drop = ui.ctx().input(|i| !i.raw.dropped_files.is_empty());
            if any_drop && self.state.is_running() {
                // Refused whatever it is: nothing dropped during a run is looked at.
                self.notice = Some(self.state.tr("drop_ignored_running"));
            } else if let Some(p) = ui.ctx().input(|i| {
                i.raw
                    .dropped_files
                    .iter()
                    .map(|f| f.path().to_path_buf())
                    .find(|p| p.is_dir())
            }) {
                self.case_entry = p.display().to_string();
                self.state.set_case_dir(&self.case_entry.clone());
            }
            if let Some(c) = &self.state.case_summary {
                ui.label(
                    egui::RichText::new(format!(
                        "{}: {}  \u{00B7}  {} {}  \u{00B7}  {}: {}",
                        self.state.tr("case"),
                        c.case_id,
                        c.items,
                        self.state.tr("registry_items"),
                        self.state.tr("out_dir"),
                        self.state.out_dir_display()
                    ))
                    .color(GREEN),
                );
            }
            if let Some(e) = &self.state.case_error {
                ui.colored_label(RED, e);
            }
            if let Some(dir) = self.state.latest_run()
                && self
                    .help
                    .field_tip(
                        ui.button(self.state.tr("open_latest")),
                        "main",
                        "open_latest",
                    )
                    .clicked()
            {
                self.state.open_run(&dir);
            }
        });
    }

    fn settings_section(&mut self, ui: &mut egui::Ui, enabled: bool) {
        Self::section_title(ui, self.state.tr("settings"));
        let tr = translator(&self.state.ui_lang);
        let l_ts = tr("timesketch");
        let l_hint = tr("window_hint");
        let mut problem: Option<String> = None;
        ui.add_enabled_ui(enabled, |ui| {
            egui::Grid::new("settings-grid")
                .num_columns(2)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    ui.label(self.help.field_label("main", "display_zone"));
                    ui.horizontal(|ui| {
                        let mut chosen = None;
                        let response = egui::ComboBox::from_id_salt("zone")
                            .selected_text(self.state.display_zone.clone())
                            .show_ui(ui, |ui| {
                                for z in ZONE_CHOICES {
                                    if ui
                                        .selectable_label(self.state.display_zone == z, z)
                                        .clicked()
                                    {
                                        chosen = Some(z);
                                    }
                                }
                            });
                        self.help
                            .field_tip(response.response, "main", "display_zone");
                        if let Some(z) = chosen {
                            self.zone_entry.clear();
                            if let Err(e) = self.state.set_display_zone(z) {
                                problem = Some(e);
                            }
                        }
                        let r = ui.add(
                            egui::TextEdit::singleline(&mut self.zone_entry)
                                .hint_text(self.help.field_label("main", "offset"))
                                .desired_width(170.0),
                        );
                        let r = self.help.field_tip(r, "main", "offset");
                        if r.lost_focus()
                            && !self.zone_entry.trim().is_empty()
                            && let Err(e) = self.state.set_display_zone(&self.zone_entry.clone())
                        {
                            problem = Some(e);
                        }
                    });
                    ui.end_row();
                    ui.label(tr("tools"));
                    ui.horizontal_wrapped(|ui| {
                        for t in supported_tools() {
                            let mut on = self.state.tool_selected(&t);
                            let tick = ui.checkbox(&mut on, &t);
                            let tick = match t.as_str() {
                                "rv-hashinv" => self.help.field_tip(tick, "main", "hashinv"),
                                "rv-pdfauth" => self.help.field_tip(tick, "main", "pdfauth"),
                                "rv-imgauth" => self.help.field_tip(tick, "main", "imgauth"),
                                "rv-rsmf" => self.help.field_tip(tick, "main", "rsmf"),
                                "rv-mailauth" => self.help.field_tip(tick, "main", "mailauth"),
                                "rv-certcheck" => self.help.field_tip(tick, "main", "certcheck"),
                                "rv-avauth" => self.help.field_tip(tick, "main", "avauth"),
                                _ => tick,
                            };
                            if tick.changed()
                                && let Err(e) = self.state.set_tool(&t, on)
                            {
                                problem = Some(e);
                            }
                        }
                    });
                    ui.end_row();
                    ui.label(format!(
                        "{} / {}",
                        self.help.field_label("main", "window_from"),
                        self.help.field_label("main", "window_to")
                    ));
                    ui.horizontal(|ui| {
                        let a = ui.add(
                            egui::TextEdit::singleline(&mut self.from_entry)
                                .hint_text(l_hint.clone())
                                .desired_width(170.0),
                        );
                        ui.label("\u{2013}");
                        let b = ui.add(
                            egui::TextEdit::singleline(&mut self.to_entry)
                                .hint_text(l_hint)
                                .desired_width(170.0),
                        );
                        let a = self.help.field_tip(a, "main", "window_from");
                        let b = self.help.field_tip(b, "main", "window_to");
                        if (a.lost_focus() || b.lost_focus())
                            && let Err(e) = self
                                .state
                                .set_window(&self.from_entry.clone(), &self.to_entry.clone())
                        {
                            problem = Some(e);
                        }
                    });
                    ui.end_row();
                    ui.label(self.help.field_label("main", "clock_skew"));
                    let r = ui
                        .add(egui::TextEdit::singleline(&mut self.skew_entry).desired_width(100.0));
                    let r = self.help.field_tip(r, "main", "clock_skew");
                    if r.lost_focus() {
                        match self.state.set_clock_skew(&self.skew_entry.clone()) {
                            Ok(()) => self.skew_entry = self.state.clock_skew_s.to_string(),
                            Err(e) => problem = Some(e),
                        }
                    }
                    ui.end_row();
                    ui.label(self.help.field_label("main", "max_events"));
                    let r = ui
                        .add(egui::TextEdit::singleline(&mut self.max_entry).desired_width(100.0));
                    let r = self.help.field_tip(r, "main", "max_events");
                    if r.lost_focus() {
                        match self.state.set_max_events(&self.max_entry.clone()) {
                            Ok(()) => self.max_entry = self.state.max_events.to_string(),
                            Err(e) => problem = Some(e),
                        }
                    }
                    ui.end_row();
                    ui.label("Timesketch");
                    let mut on = self.state.timesketch;
                    if self
                        .help
                        .field_tip(ui.checkbox(&mut on, l_ts), "main", "timesketch")
                        .changed()
                    {
                        self.state.set_timesketch(on);
                    }
                    ui.end_row();
                });
        });
        if problem.is_some() {
            self.notice = problem;
        }
    }

    fn report_section(&mut self, ui: &mut egui::Ui, enabled: bool) {
        Self::section_title(ui, self.state.tr("reports"));
        let (l_lang, l_exam, l_all) = (
            self.help.field_label("main", "report_lang"),
            self.help.field_label("main", "examiner"),
            self.state.tr("lang_all"),
        );
        ui.add_enabled_ui(enabled, |ui| {
            egui::Grid::new("report-grid")
                .num_columns(2)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    ui.label(l_lang);
                    let choices = [
                        ("en", "English".to_string()),
                        ("es", "Español".to_string()),
                        ("fr", "Français".to_string()),
                        ("all", l_all),
                    ];
                    let current = choices
                        .iter()
                        .find(|(k, _)| *k == self.state.lang)
                        .map(|(_, v)| v.clone())
                        .unwrap_or_default();
                    let mut chosen = None;
                    let response = egui::ComboBox::from_id_salt("lang")
                        .selected_text(current)
                        .show_ui(ui, |ui| {
                            for (k, v) in &choices {
                                if ui.selectable_label(self.state.lang == *k, v).clicked() {
                                    chosen = Some(*k);
                                }
                            }
                        });
                    self.help
                        .field_tip(response.response, "main", "report_lang");
                    if let Some(k) = chosen {
                        self.state.set_lang(k);
                    }
                    ui.end_row();
                    ui.label(l_exam);
                    self.help.field_tip(
                        ui.add(
                            egui::TextEdit::singleline(&mut self.state.actor).desired_width(300.0),
                        ),
                        "main",
                        "examiner",
                    );
                    ui.end_row();
                });
        });
    }

    fn trust_section(&mut self, ui: &mut egui::Ui, enabled: bool) {
        Self::section_title(ui, self.state.tr("trust"));
        let tr = translator(&self.state.ui_lang);
        let l_tsa = tr("tsa");
        let l_browse = tr("browse");
        let jur = match self
            .state
            .case_summary
            .as_ref()
            .map(|c| c.jurisdiction.as_str())
        {
            Some("fr") => tr("jur_fr"),
            Some(_) => tr("jur_co"),
            None => "\u{2014}".to_string(),
        };
        let l_from_case = tr("jur_from_case");
        ui.add_enabled_ui(enabled, |ui| {
            egui::Grid::new("trust-grid")
                .num_columns(2)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    ui.label(tr("jurisdiction"));
                    ui.label(format!("{}  ({})", jur, l_from_case));
                    ui.end_row();
                    ui.label(l_tsa);
                    ui.horizontal(|ui| {
                        let mut on = self.state.timestamp;
                        let mut url = self.state.tsa_url.clone();
                        let c = self.help.field_tip(ui.checkbox(&mut on, ""), "main", "tsa");
                        let t = ui.add_enabled(
                            on,
                            egui::TextEdit::singleline(&mut url).desired_width(280.0),
                        );
                        let t = self.help.field_tip(t, "main", "tsa_url");
                        if c.changed() || t.lost_focus() {
                            self.state.set_timestamp(on, &url);
                        } else {
                            self.state.tsa_url = url;
                        }
                    });
                    ui.end_row();
                    ui.label(self.help.field_label("main", "sign_cert"));
                    ui.horizontal(|ui| {
                        let mut path = self.state.sign_cert.clone();
                        let r = ui.add(egui::TextEdit::singleline(&mut path).desired_width(280.0));
                        let r = self.help.field_tip(r, "main", "sign_cert");
                        if r.lost_focus() || r.changed() {
                            self.state.set_sign_cert(&path);
                        }
                        #[cfg(windows)]
                        if self
                            .help
                            .field_tip(ui.button(&l_browse), "main", "browse_cert")
                            .clicked()
                            && let Some(f) = rfd::FileDialog::new()
                                .add_filter("PKCS#12", &["p12", "pfx"])
                                .pick_file()
                        {
                            self.state.set_sign_cert(&f.display().to_string());
                        }
                        let _ = &l_browse;
                    });
                    ui.end_row();
                    ui.label(self.help.field_label("main", "sign_pass"));
                    self.help.field_tip(
                        ui.add(
                            egui::TextEdit::singleline(&mut self.state.sign_password)
                                .password(true)
                                .desired_width(280.0),
                        ),
                        "main",
                        "sign_pass",
                    );
                    ui.end_row();
                });
        });
    }

    fn run_section(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if self.state.is_running() {
                if self
                    .help
                    .field_tip(ui.button(self.state.tr("cancel")), "main", "cancel")
                    .clicked()
                {
                    self.cancel.store(true, Ordering::SeqCst);
                    self.notice = Some(self.state.tr("cancelling"));
                }
            } else {
                let start = egui::Button::new(
                    egui::RichText::new(self.state.tr("start"))
                        .strong()
                        .color(egui::Color32::WHITE),
                )
                .fill(BLUE);
                if self
                    .help
                    .field_tip(
                        ui.add_enabled(self.state.can_start(), start),
                        "main",
                        "start",
                    )
                    .clicked()
                {
                    let ctx = ui.ctx().clone();
                    self.start(&ctx);
                }
            }
            if let Some(n) = &self.notice {
                ui.colored_label(AMBER, n);
            }
        });
        ui.add_space(6.0);
        ui.add(
            egui::ProgressBar::new(self.state.fraction())
                .text(self.state.progress_text())
                .fill(BLUE)
                .animate(self.state.is_running()),
        );
        let live = self.started.map(|s| s.elapsed().as_millis() as u64);
        ui.label(self.state.timing_text(live));
        if !self.state.current_item.is_empty() {
            ui.weak(format!(
                "{}: {}",
                self.state.tr("now"),
                self.state.current_item
            ));
        }
        match &self.state.phase {
            Phase::Failed(e) => {
                ui.colored_label(RED, format!("{}: {}", self.state.tr("failed"), e));
            }
            Phase::Finished | Phase::Cancelled => {
                if let Some(o) = self.state.outcome.clone() {
                    ui.separator();
                    let title = if self.state.phase == Phase::Cancelled {
                        self.state.tr("cancelled")
                    } else {
                        self.state.tr("done")
                    };
                    ui.label(egui::RichText::new(title).color(CYAN).strong());
                    ui.label(format!(
                        "{} {} \u{00B7} {}: {} / {} / {} / {}",
                        o.items,
                        self.state.tr("items_word"),
                        self.state.tr("signals"),
                        o.high,
                        o.medium,
                        o.low,
                        o.info
                    ));
                    ui.horizontal(|ui| {
                        if self
                            .help
                            .field_tip(
                                ui.button(self.state.tr("open_report")),
                                "main",
                                "open_report",
                            )
                            .clicked()
                        {
                            open_path(&o.report);
                        }
                        if self
                            .help
                            .field_tip(ui.button(self.state.tr("open_logs")), "main", "open_logs")
                            .clicked()
                        {
                            open_path(&o.log_dir);
                        }
                    });
                }
            }
            _ => {}
        }
        if !self.state.warnings.is_empty() {
            egui::CollapsingHeader::new(format!(
                "{} ({})",
                self.state.tr("warnings"),
                self.state.warnings.len()
            ))
            .default_open(true)
            .show(ui, |ui| {
                for w in &self.state.warnings {
                    ui.label(w);
                }
            });
        }
    }

    /// Runs table, skipped runs and signals of the loaded build (digest-checked statistics.json).
    fn results_section(&mut self, ui: &mut egui::Ui) {
        if let Some(e) = &self.state.view_error {
            ui.colored_label(RED, format!("{} {}", self.state.tr("view_refused"), e));
        }
        self.review_status(ui);
        let Some(v) = &self.state.view else { return };
        let tr = translator(&self.state.ui_lang);
        let c = i18n::catalog(&self.state.ui_lang);
        Self::section_title(ui, format!("{} \u{2014} {}", tr("results"), v.run_id));
        ui.label(egui::RichText::new(tr("runs_table")).strong());
        egui::Grid::new("runs-grid")
            .num_columns(6)
            .striped(true)
            .spacing([14.0, 4.0])
            .show(ui, |ui| {
                for h in [
                    "col_tool",
                    "col_version",
                    "col_run",
                    "col_status",
                    "col_events",
                    "col_reason",
                ] {
                    ui.label(egui::RichText::new(tr(h)).color(GREY));
                }
                ui.end_row();
                for r in &v.runs {
                    ui.monospace(&r.tool);
                    ui.monospace(&r.tool_version);
                    ui.monospace(&r.run_id);
                    if r.status == RunStatus::Verified {
                        ui.colored_label(GREEN, c.label("run_status_verified"));
                    } else {
                        ui.colored_label(RED, c.label("run_status_excluded"));
                    }
                    ui.label(r.events.to_string());
                    match &r.exclusion {
                        Some(x) => ui.label(format!(
                            "{}{}",
                            self.state.exclusion_text(&x.reason),
                            if x.detail.is_empty() {
                                String::new()
                            } else {
                                format!(" ({})", x.detail)
                            }
                        )),
                        None => ui.weak("\u{2014}"),
                    };
                    ui.end_row();
                }
                for s in &v.skipped {
                    ui.monospace(&s.tool);
                    ui.monospace(&s.version);
                    ui.monospace(&s.run_id);
                    ui.colored_label(GREY, tr("not_read"));
                    ui.label("0");
                    ui.label(c.label(&format!("skip_{}", s.reason)));
                    ui.end_row();
                }
            });
        if v.max_events_reached {
            ui.colored_label(AMBER, tr("cap_reached"));
        }
        if !v.has_timeline_file {
            ui.colored_label(AMBER, tr("no_timeline_file"));
        }
        ui.add_space(6.0);
        ui.label(egui::RichText::new(format!("{} ({})", tr("signals"), v.signals.len())).strong());
        if v.signals.is_empty() {
            ui.weak(tr("no_signals"));
        }
        let n_signals = v.signals.len();
        let events_word = tr("events_word");
        for n in 0..n_signals {
            let Some(v) = &self.state.view else { return };
            let s = &v.signals[n];
            let (title, shows, dnp) = self.state.signal_texts(n).unwrap_or_default();
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(
                    sev_color(s.severity),
                    egui::RichText::new(c.severity(sev_key(s.severity)).to_uppercase()).strong(),
                );
                ui.label(egui::RichText::new(format!("{}  {}", s.code, title)).strong());
                if !s.events.is_empty() {
                    ui.weak(format!("\u{00B7} {} {}", s.events.len(), events_word));
                }
            });
            ui.indent(("sig", n), |ui| {
                ui.label(format!("{}: {}", c.label("shows"), shows));
                ui.weak(format!("{}: {}", c.label("does_not_prove"), dnp));
            });
        }
        ui.add_space(6.0);
        let open = egui::Button::new(
            egui::RichText::new(tr("open_timeline"))
                .strong()
                .color(egui::Color32::WHITE),
        )
        .fill(VIOLET);
        if self
            .help
            .field_tip(ui.add(open), "main", "open_timeline")
            .clicked()
        {
            self.state.open_view_page();
        }
    }

    fn review_status(&self, ui: &mut egui::Ui) {
        match &self.state.review_error {
            Some(e) => {
                ui.colored_label(
                    AMBER,
                    format!("{} {}", self.state.tr("review_log_failed"), e),
                );
            }
            None if self.state.view.is_some() => {
                ui.weak(self.state.tr("review_logged"));
            }
            None => {}
        }
    }

    // ------------------------------------------------------------------ timeline page

    fn timeline_page(&mut self, ui: &mut egui::Ui) {
        let tr = translator(&self.state.ui_lang);
        let Some(v) = &self.state.view else {
            self.state.close_view();
            return;
        };
        let (run_id, zone_name, total) = (v.run_id.clone(), v.display_zone.clone(), v.len());
        ui.horizontal(|ui| {
            if self
                .help
                .field_tip(ui.button(tr("back")), "viewer", "back")
                .clicked()
            {
                self.state.close_view();
            }
            ui.label(
                egui::RichText::new(format!("{} \u{2014} {}", tr("timeline_title"), run_id))
                    .color(CYAN)
                    .strong()
                    .size(15.0),
            );
            ui.label(format!(
                "{} / {} {}",
                self.state.filtered.len(),
                total,
                tr("events_word")
            ));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut first = self.state.zone_first;
                self.help.field_tip(
                    ui.selectable_value(&mut first, true, &zone_name),
                    "viewer",
                    "zone_toggle",
                );
                self.help.field_tip(
                    ui.selectable_value(&mut first, false, "UTC"),
                    "viewer",
                    "utc",
                );
                ui.label(self.help.field_label("viewer", "zone_toggle"));
                self.state.set_zone_first(first);
            });
        });
        self.filter_bar(ui);
        self.review_status(ui);
        ui.separator();
        egui::Panel::left("signals-panel")
            .default_size(330.0)
            .resizable(true)
            .show(ui, |ui| self.signals_panel(ui));
        if self.state.selected_event.is_some() {
            egui::Panel::bottom("event-panel")
                .resizable(true)
                .default_size(170.0)
                .show(ui, |ui| self.event_panel(ui));
        }
        self.event_list(ui);
    }

    fn filter_bar(&mut self, ui: &mut egui::Ui) {
        let tr = translator(&self.state.ui_lang);
        let Some(v) = &self.state.view else { return };
        let c = i18n::catalog(&self.state.ui_lang);
        let any = tr("any");
        let mut f: Filters = self.state.filters.clone();
        let tools = v.tools.clone();
        let items = v.items.clone();
        let kinds = v.kinds.clone();
        let (mut apply_window, mut clear) = (false, false);
        ui.horizontal_wrapped(|ui| {
            ui.label(self.help.field_label("viewer", "filter_tool"));
            let response = egui::ComboBox::from_id_salt("f-tool")
                .selected_text(f.tool.clone().unwrap_or_else(|| any.clone()))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut f.tool, None, &any);
                    for t in &tools {
                        ui.selectable_value(&mut f.tool, Some(t.clone()), t);
                    }
                });
            self.help
                .field_tip(response.response, "viewer", "filter_tool");
            ui.label(self.help.field_label("viewer", "filter_item"));
            let item_text = f
                .item
                .as_ref()
                .and_then(|k| items.iter().find(|(x, _)| x == k).map(|(_, l)| l.clone()))
                .unwrap_or_else(|| any.clone());
            let response = egui::ComboBox::from_id_salt("f-item")
                .selected_text(item_text)
                .width(170.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut f.item, None, &any);
                    for (k, l) in &items {
                        ui.selectable_value(&mut f.item, Some(k.clone()), l);
                    }
                });
            self.help
                .field_tip(response.response, "viewer", "filter_item");
            ui.label(self.help.field_label("viewer", "filter_kind"));
            let response = egui::ComboBox::from_id_salt("f-kind")
                .selected_text(
                    f.kind
                        .as_ref()
                        .map(|k| c.kind(k))
                        .unwrap_or_else(|| any.clone()),
                )
                .width(190.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut f.kind, None, &any);
                    for k in &kinds {
                        ui.selectable_value(&mut f.kind, Some(k.clone()), c.kind(k));
                    }
                });
            self.help
                .field_tip(response.response, "viewer", "filter_kind");
            ui.label(self.help.field_label("viewer", "filter_severity"));
            let response = egui::ComboBox::from_id_salt("f-sev")
                .selected_text(
                    f.severity
                        .map(|s| format!("\u{2265} {}", c.severity(sev_key(s))))
                        .unwrap_or_else(|| any.clone()),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut f.severity, None, &any);
                    for s in [
                        Severity::High,
                        Severity::Medium,
                        Severity::Low,
                        Severity::Info,
                    ] {
                        ui.selectable_value(
                            &mut f.severity,
                            Some(s),
                            format!("\u{2265} {}", c.severity(sev_key(s))),
                        );
                    }
                });
            self.help
                .field_tip(response.response, "viewer", "filter_severity");
        });
        ui.horizontal(|ui| {
            ui.label(format!(
                "{} / {}",
                self.help.field_label("viewer", "window_from"),
                self.help.field_label("viewer", "window_to")
            ));
            let a = ui.add(
                egui::TextEdit::singleline(&mut self.state.filter_from_text)
                    .hint_text(tr("window_hint"))
                    .desired_width(160.0),
            );
            ui.label("\u{2013}");
            let b = ui.add(
                egui::TextEdit::singleline(&mut self.state.filter_to_text)
                    .hint_text(tr("window_hint"))
                    .desired_width(160.0),
            );
            let a = self.help.field_tip(a, "viewer", "window_from");
            let b = self.help.field_tip(b, "viewer", "window_to");
            let enter =
                (a.lost_focus() || b.lost_focus()) && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if self
                .help
                .field_tip(ui.button(tr("apply")), "viewer", "apply")
                .clicked()
                || enter
            {
                apply_window = true;
            }
            if self
                .help
                .field_tip(ui.button(tr("clear_filters")), "viewer", "clear_filters")
                .clicked()
            {
                clear = true;
            }
        });
        if clear {
            self.state.filter_from_text.clear();
            self.state.filter_to_text.clear();
            self.state.set_filters(Filters::default());
            return;
        }
        // Combo changes keep the window already applied.
        f.from_s = self.state.filters.from_s;
        f.to_s = self.state.filters.to_s;
        self.state.set_filters(f);
        if apply_window {
            let (a, b) = (
                self.state.filter_from_text.clone(),
                self.state.filter_to_text.clone(),
            );
            if let Err(e) = self.state.set_filter_window(&a, &b) {
                self.notice = Some(e);
            } else {
                self.notice = None;
            }
        }
        if let Some(n) = &self.notice {
            ui.colored_label(AMBER, n);
        }
    }

    fn signals_panel(&mut self, ui: &mut egui::Ui) {
        let tr = translator(&self.state.ui_lang);
        let Some(v) = &self.state.view else { return };
        let c = i18n::catalog(&self.state.ui_lang);
        ui.label(egui::RichText::new(format!("{} ({})", tr("signals"), v.signals.len())).strong());
        ui.weak(tr("signal_help"));
        let sigs: Vec<_> = v
            .signals
            .iter()
            .enumerate()
            .map(|(n, s)| (n, s.code.clone(), s.severity, v.signal_rows[n].len()))
            .collect();
        let mut chosen = None;
        egui::ScrollArea::vertical()
            .id_salt("signals-scroll")
            .show(ui, |ui| {
                if sigs.is_empty() {
                    ui.weak(tr("no_signals"));
                }
                for (n, code, sev, rows) in sigs {
                    let (title, shows, dnp) = self.state.signal_texts(n).unwrap_or_default();
                    let selected = self.state.selected_signal == Some(n);
                    let text = egui::RichText::new(format!(
                        "{}  {}{}",
                        c.severity(sev_key(sev)).to_uppercase(),
                        title,
                        if rows > 0 {
                            format!("  ({})", rows)
                        } else {
                            String::new()
                        }
                    ))
                    .color(sev_color(sev));
                    if self
                        .help
                        .field_tip(ui.selectable_label(selected, text), "viewer", "signals")
                        .on_hover_text(&code)
                        .clicked()
                    {
                        chosen = Some(if selected { None } else { Some(n) });
                    }
                    if selected {
                        ui.indent(("sel", n), |ui| {
                            ui.label(format!("{}: {}", c.label("shows"), shows));
                            ui.weak(format!("{}: {}", c.label("does_not_prove"), dnp));
                        });
                    }
                    ui.add_space(2.0);
                }
            });
        if let Some(n) = chosen {
            self.state.select_signal(n);
        }
    }

    /// Time texts of an event: (UTC, display zone); a zone-unknown event is never converted.
    fn times(&self, e: &TimeEvent, zone: &DisplayZone) -> (String, String) {
        let unknown = self.state.tr("zone_unknown");
        match e.zone {
            ZoneInfo::Unknown => (format!("{}  ({})", engine::utc_time(e), unknown), unknown),
            ZoneInfo::Explicit => (
                engine::utc_time(e),
                engine::display_time(e, zone).unwrap_or_default(),
            ),
        }
    }

    /// The virtualised list: only the rows in view are read from timeline.jsonl and drawn.
    fn event_list(&mut self, ui: &mut egui::Ui) {
        let Some(v) = &self.state.view else { return };
        if !v.has_timeline_file {
            ui.colored_label(AMBER, self.state.tr("no_timeline_file"));
            return;
        }
        let zone = DisplayZone::parse(&v.display_zone).unwrap_or(DisplayZone::Utc);
        let lang = self.state.ui_lang.clone();
        let n = self.state.filtered.len();
        let mut area = egui::ScrollArea::both()
            .id_salt("event-list")
            .auto_shrink([false, false]);
        if let Some(pos) = self.state.scroll_to.take() {
            let step = ROW_H + ui.spacing().item_spacing.y;
            area = area.vertical_scroll_offset((pos as f32 * step - 2.0 * step).max(0.0));
        }
        let mut clicked = None;
        area.show_rows(ui, ROW_H, n, |ui, range| {
            let width = ui.available_width().max(900.0);
            for pos in range {
                let i = self.state.filtered[pos];
                let (rect, resp) =
                    ui.allocate_exact_size(egui::vec2(width, ROW_H), egui::Sense::click());
                if self
                    .help
                    .field_tip(resp, "viewer", "event_details")
                    .clicked()
                {
                    clicked = Some(i);
                }
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                let highlighted = self.state.highlighted(i);
                let selected = self.state.selected_event == Some(i);
                let sev = self.state.view.as_ref().and_then(|v| v.severity(i));
                let row = self.state.view.as_mut().map(|v| v.row(i));
                let p = ui.painter_at(rect);
                let bg = if selected {
                    BLUE.gamma_multiply(0.45)
                } else if highlighted {
                    VIOLET.gamma_multiply(0.35)
                } else if pos % 2 == 0 {
                    NIGHT2
                } else {
                    NIGHT
                };
                p.rect_filled(rect, 2.0, bg);
                if let Some(s) = sev {
                    p.rect_filled(
                        egui::Rect::from_min_size(rect.min, egui::vec2(4.0, ROW_H)),
                        0.0,
                        sev_color(s),
                    );
                }
                if highlighted {
                    p.rect_stroke(
                        rect,
                        2.0,
                        egui::Stroke::new(1.0, CYAN),
                        egui::StrokeKind::Inside,
                    );
                }
                let e = match row {
                    Some(Ok(e)) => e,
                    Some(Err(err)) => {
                        p.text(
                            rect.left_center() + egui::vec2(10.0, 0.0),
                            egui::Align2::LEFT_CENTER,
                            err,
                            egui::FontId::proportional(12.0),
                            RED,
                        );
                        continue;
                    }
                    None => continue,
                };
                let (utc, local) = self.times(&e, &zone);
                let (first, second) = if self.state.zone_first {
                    (local, utc)
                } else {
                    (utc, local)
                };
                let item = {
                    let mut s = if e.item.evidence_id.is_empty() {
                        e.item.path.clone()
                    } else {
                        format!("{}  {}", e.item.evidence_id, e.item.path)
                    };
                    if !e.item.sub.is_empty() {
                        s = format!("{} [{}]", s, e.item.sub);
                    }
                    s
                };
                let cite = format!(
                    "{} \u{00B7} {} \u{00B7} {} \u{00B7} {}",
                    e.source.tool, e.source.run_id, e.source.file, e.source.pointer
                );
                let mono = egui::FontId::monospace(12.0);
                let prop = egui::FontId::proportional(12.5);
                let small = egui::FontId::proportional(11.5);
                let cols = [10.0, 300.0, 560.0];
                let y1 = rect.top() + 4.0;
                let y2 = rect.top() + 21.0;
                let cell = |x0: f32, x1: f32, y: f32, text: String, font: egui::FontId, col| {
                    let clip = egui::Rect::from_min_max(
                        egui::pos2(rect.left() + x0, rect.top()),
                        egui::pos2((rect.left() + x1 - 8.0).min(rect.right()), rect.bottom()),
                    );
                    p.with_clip_rect(clip).text(
                        egui::pos2(rect.left() + x0, y),
                        egui::Align2::LEFT_TOP,
                        text,
                        font,
                        col,
                    );
                };
                let right = rect.width();
                cell(cols[0], cols[1], y1, first, mono.clone(), MIST);
                cell(cols[0], cols[1], y2, second, mono, GREY);
                cell(
                    cols[1],
                    cols[2],
                    y1,
                    engine::kind_label(&lang, &e.kind),
                    prop.clone(),
                    CYAN,
                );
                cell(cols[1], cols[2], y2, item, small.clone(), MIST);
                cell(
                    cols[2],
                    right,
                    y1,
                    format!("\u{201C}{}\u{201D}", e.original),
                    prop,
                    MIST,
                );
                cell(cols[2], right, y2, cite, small, GREY);
            }
        });
        if let Some(i) = clicked {
            let next = if self.state.selected_event == Some(i) {
                None
            } else {
                Some(i)
            };
            self.state.select_event(next);
        }
    }

    fn event_panel(&mut self, ui: &mut egui::Ui) {
        let Some(i) = self.state.selected_event else {
            return;
        };
        let tr = translator(&self.state.ui_lang);
        let Some(v) = self.state.view.as_mut() else {
            return;
        };
        let zone = DisplayZone::parse(&v.display_zone).unwrap_or(DisplayZone::Utc);
        let zone_name = v.display_zone.clone();
        let row = v.row(i);
        let c = i18n::catalog(&self.state.ui_lang);
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(tr("event_details"))
                    .color(CYAN)
                    .strong(),
            );
            if self
                .help
                .field_tip(ui.small_button("x"), "viewer", "close_event")
                .clicked()
            {
                self.state.selected_event = None;
            }
        });
        let e = match row {
            Ok(e) => e,
            Err(err) => {
                ui.colored_label(RED, err);
                return;
            }
        };
        let (utc, local) = self.times(&e, &zone);
        egui::ScrollArea::vertical()
            .id_salt("event-details")
            .show(ui, |ui| {
                egui::Grid::new("event-grid")
                    .num_columns(2)
                    .spacing([12.0, 3.0])
                    .show(ui, |ui| {
                        let mut row = |k: String, val: String| {
                            ui.label(egui::RichText::new(k).color(GREY));
                            ui.add(egui::Label::new(egui::RichText::new(val).monospace()).wrap());
                            ui.end_row();
                        };
                        row(c.label("time_utc"), utc);
                        row(
                            format!("{} ({})", c.label("time_display"), zone_name),
                            local,
                        );
                        row(c.label("original"), e.original.clone());
                        row(
                            c.label("kind"),
                            format!("{}  [{}]", c.kind(&e.kind), e.kind),
                        );
                        row(
                            c.label("item"),
                            format!(
                                "{} {}{}  SHA-256 {}",
                                e.item.evidence_id,
                                e.item.path,
                                if e.item.sub.is_empty() {
                                    String::new()
                                } else {
                                    format!(" [{}]", e.item.sub)
                                },
                                if e.item.sha256.is_empty() {
                                    "\u{2014}"
                                } else {
                                    &e.item.sha256
                                }
                            ),
                        );
                        row(
                            c.label("tool_run"),
                            format!(
                                "{} {} \u{00B7} {} \u{00B7} {}",
                                e.source.tool,
                                e.source.tool_version,
                                e.source.run_id,
                                e.source.run_dir
                            ),
                        );
                        row(
                            tr("citation"),
                            format!(
                                "{}  {}  (SHA-256 {})",
                                e.source.file, e.source.pointer, e.source.file_sha256
                            ),
                        );
                        if !e.details.is_empty() {
                            row(
                                tr("details"),
                                e.details
                                    .iter()
                                    .map(|(k, v)| format!("{}={}", k, v))
                                    .collect::<Vec<_>>()
                                    .join("  \u{00B7}  "),
                            );
                        }
                        row("id".into(), e.id.clone());
                    });
            });
    }

    /// Draws one frame into the root `ui` (what eframe calls every frame).
    pub fn draw(&mut self, ui: &mut egui::Ui) {
        self.help.set_lang(&self.state.ui_lang);
        if !self.themed {
            apply_theme(ui.ctx());
            self.themed = true;
        }
        self.drain();
        if self.rx.is_some() {
            // Keep polling through RunFinished until Done or disconnect.
            // Keep the elapsed timer moving even when no event arrives.
            ui.ctx().request_repaint_after(Duration::from_millis(200));
        }
        egui::CentralPanel::default().show(ui, |ui| {
            if self.state.view_page && self.state.view.is_some() {
                self.header(ui);
                self.timeline_page(ui);
                return;
            }
            egui::ScrollArea::vertical().show(ui, |ui| {
                self.header(ui);
                let enabled = !self.state.is_running();
                self.case_section(ui, enabled);
                self.settings_section(ui, enabled);
                self.report_section(ui, enabled);
                self.trust_section(ui, enabled);
                self.run_section(ui);
                if !self.state.is_running() {
                    self.results_section(ui);
                }
            });
        });
        self.help.show(ui.ctx());
        for (action, details) in self.help.take_events() {
            self.state.note(&action, details);
        }
    }
}

impl Default for HashInvApp {
    fn default() -> Self {
        Self::new()
    }
}

fn open_path(p: &Path) {
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer").arg(p).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(p).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(p).spawn();
}

impl eframe::App for HashInvApp {
    /// Also called while the window is minimized, when `ui` is not.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_close(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }

    /// The last barrier, for every exit that does not wait in `handle_close` (e.g. a graphics error).
    fn on_exit(&mut self) {
        self.cancel.store(true, Ordering::SeqCst);
        if let Some(worker) = self.worker.take() {
            // There is no window left to show a panic; the audit log without `run_finished` is what tells it.
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::launch::parse_launch_args;
    use rv_timeline_core::audit::AuditLog;
    use rv_timeline_core::model::{ItemRef, Precision, SourceRef};
    use serde_json::json;
    use std::path::PathBuf;

    #[test]
    fn another_case_never_shows_the_previous_run() {
        let other = tempfile::tempdir().unwrap();
        let mut app = HashInvApp::new();
        app.state.case_dir = "case-a".into();
        app.state.apply(&Event::RunFinished {
            items: 1,
            bytes: 1,
            errors: 0,
            elapsed_ms: 1,
            high: 0,
            medium: 0,
            low: 0,
            info: 0,
            report_dir: "a/reports/R".into(),
            log_dir: "a/logs/R".into(),
            cancelled: false,
        });
        app.state.warnings.push("from case A".into());
        assert!(app.state.outcome.is_some());
        app.state.set_case_dir(&other.path().display().to_string());
        assert!(app.state.outcome.is_none() && app.state.warnings.is_empty());
        assert!(matches!(app.state.phase, crate::state::Phase::Idle));
    }

    #[test]
    fn the_window_stays_locked_until_the_result_arrives() {
        for delivered in [true, false] {
            let mut app = HashInvApp::new();
            app.state.phase = crate::state::Phase::Running;
            let (tx, rx) = channel();
            app.rx = Some(rx);
            tx.send(Msg::Event(Event::RunFinished {
                items: 4,
                bytes: 400,
                errors: 0,
                elapsed_ms: 8000,
                high: 0,
                medium: 0,
                low: 0,
                info: 0,
                report_dir: "out/reports/R".into(),
                log_dir: "out/logs/R".into(),
                cancelled: false,
            }))
            .unwrap();
            app.drain();
            assert!(app.state.is_running() && !app.state.can_start() && app.rx.is_some());
            if delivered {
                tx.send(Msg::Done(Ok(RunSummary::default()))).unwrap();
            }
            drop(tx);
            app.drain();
            assert!(!app.state.is_running() && app.rx.is_none());
            assert_eq!(
                matches!(app.state.phase, crate::state::Phase::Failed(_)),
                !delivered
            );
        }
    }

    #[test]
    fn a_drop_during_a_run_changes_nothing_and_says_so() {
        #[derive(Debug)]
        struct DropFile(PathBuf);
        impl egui::DroppedFile for DropFile {
            fn path(&self) -> &std::path::Path {
                &self.0
            }

            fn bytes(&self) -> Result<Vec<u8>, String> {
                unreachable!("drops use only the path")
            }
        }

        let first = tempfile::tempdir().unwrap();
        let second = tempfile::tempdir().unwrap();
        for lang in ["en", "es", "fr"] {
            let mut app = HashInvApp::new();
            app.state.ui_lang = lang.into();
            let ctx = egui::Context::default();
            let drop_file = |app: &mut HashInvApp, path: &std::path::Path| {
                let raw = egui::RawInput {
                    dropped_files: vec![std::sync::Arc::new(DropFile(path.into()))],
                    ..Default::default()
                };
                let mut out = ctx.run_ui(raw, |ui| app.draw(ui));
                out.textures_delta.clear();
            };
            let shown = first.path().display().to_string();
            drop_file(&mut app, first.path());
            assert_eq!(app.state.case_dir, shown);
            app.state.phase = crate::state::Phase::Running;
            drop_file(&mut app, second.path());
            assert_eq!(app.state.case_dir, shown);
            let message = app.state.tr("drop_ignored_running");
            assert_ne!(message, "drop_ignored_running");
            assert_eq!(app.notice.as_ref(), Some(&message));
            app.notice = None;
            drop_file(&mut app, std::path::Path::new("not-a-folder.txt"));
            assert_eq!(app.notice.as_ref(), Some(&message));
            // The refusal disappears with the run, also when the language changed meanwhile.
            app.state.ui_lang = if lang == "en" { "fr" } else { "en" }.into();
            let (tx, rx) = channel();
            app.rx = Some(rx);
            tx.send(Msg::Done(Err("stopped".into()))).unwrap();
            app.drain();
            assert_eq!(app.notice, None);
        }
    }

    #[test]
    fn silent_disconnect_drains_then_fails() {
        let mut app = HashInvApp::new();
        app.state.start();
        app.started = Some(Instant::now());
        let (tx, rx) = channel();
        app.rx = Some(rx);
        app.drain();
        assert!(app.state.is_running());
        tx.send(Msg::Event(Event::ItemStarted {
            index: 1,
            path: "queued".into(),
            size: 1,
        }))
        .unwrap();
        drop(tx);
        app.drain();
        assert_eq!(app.state.current_item, "queued");
        let message = app.state.tr("worker_interrupted");
        assert_ne!(message, "worker_interrupted");
        assert!(matches!(&app.state.phase, Phase::Failed(m) if *m == message));
        assert!(app.rx.is_none() && app.started.is_none());
    }

    #[test]
    fn done_before_disconnect_keeps_results() {
        let mut app = HashInvApp::new();
        app.state.start();
        let (tx, rx) = channel();
        app.rx = Some(rx);
        tx.send(Msg::Done(Ok(RunSummary {
            run_id: "completed".into(),
            ..Default::default()
        })))
        .unwrap();
        drop(tx);
        app.drain();
        assert!(app.rx.is_none());
        assert!(!matches!(app.state.phase, Phase::Failed(_)));
    }

    /// Set in the child process of the two tests below: the folder it works in.
    const CLOSE_CHILD: &str = "RV_TEST_CLOSE_CHILD";

    /// What eframe does when the window goes away: `on_exit`, then the process ends with whatever is still running.
    fn close_the_process(mut app: HashInvApp) -> ! {
        eframe::App::on_exit(&mut app);
        std::process::exit(0)
    }

    fn started_app(dir: &Path, tsa: Option<&str>) -> HashInvApp {
        // A child that hangs must fail its test, not block it.
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_secs(120));
            eprintln!("the child process took too long");
            std::process::exit(2);
        });
        let mut app = HashInvApp::new();
        app.state.set_case_dir(&dir.display().to_string());
        app.state.timestamp = tsa.is_some();
        app.state.tsa_url = tsa.unwrap_or_default().into();
        app.start(&egui::Context::default());
        assert!(app.state.is_running(), "{:?}", app.notice);
        app
    }

    /// Runs `test` again in a process of its own, which must close itself, and returns the actions in its audit log.
    fn audit_after_close(test: &str) -> Vec<String> {
        let dir = tempfile::tempdir().unwrap();
        let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/sample/case");
        crate::state::tests::copy_dir(&sample, dir.path());
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", &format!("app::tests::{test}"), "--nocapture"])
            .env(CLOSE_CHILD, dir.path())
            .env("NO_PROXY", "127.0.0.1")
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        let run = std::fs::read_dir(dir.path().join("runs/rv-timeline"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap();
        let audit = run.path().join("logs/audit.jsonl");
        rv_timeline_core::audit::verify(&audit).unwrap();
        std::fs::read_to_string(audit)
            .unwrap()
            .lines()
            .map(|l| {
                let entry: serde_json::Value = serde_json::from_str(l).unwrap();
                entry["action"].as_str().unwrap().to_string()
            })
            .collect()
    }

    #[test]
    fn closing_during_a_run_still_ends_the_audit_log() {
        if let Some(dir) = std::env::var_os(CLOSE_CHILD) {
            // At once: the sample case is read in a moment.
            close_the_process(started_app(Path::new(&dir), None));
        }
        let log = audit_after_close("closing_during_a_run_still_ends_the_audit_log");
        assert!(log.iter().any(|a| a == "run_cancelled"), "{log:?}");
        assert_eq!(log.last().unwrap(), "run_finished", "{log:?}");
    }

    #[test]
    fn closing_during_the_timestamp_request_still_ends_the_audit_log() {
        if let Some(dir) = std::env::var_os(CLOSE_CHILD) {
            let tsa = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}", tsa.local_addr().unwrap());
            let app = started_app(Path::new(&dir), Some(&url));
            let (request, _) = tsa.accept().unwrap();
            // The authority does not answer for a while, then drops the connection.
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(1));
                drop(request);
            });
            close_the_process(app);
        }
        let log =
            audit_after_close("closing_during_the_timestamp_request_still_ends_the_audit_log");
        assert!(log.iter().any(|a| a == "timestamp_pending"), "{log:?}");
        assert_eq!(log.last().unwrap(), "run_finished", "{log:?}");
    }

    /// An app whose run is `work`, which gets the cancel flag and the channel to the window.
    fn app_running(
        work: impl FnOnce(&AtomicBool, &std::sync::mpsc::Sender<Msg>) + Send + 'static,
    ) -> HashInvApp {
        let mut app = HashInvApp::new();
        app.state.start();
        let (tx, rx) = channel();
        app.rx = Some(rx);
        let cancel = app.cancel.clone();
        app.worker = Some(std::thread::spawn(move || work(&cancel, &tx)));
        app
    }

    /// One pass of the window as eframe runs it (only the logic while minimized) and what it asked eframe to do.
    fn commands(
        app: &mut HashInvApp,
        ctx: &egui::Context,
        close: bool,
        minimized: bool,
    ) -> Vec<egui::ViewportCommand> {
        let mut frame = eframe::Frame::_new_kittest();
        let mut raw = egui::RawInput::default();
        if close {
            let root = raw.viewports.entry(egui::ViewportId::ROOT).or_default();
            root.events.push(egui::ViewportEvent::Close);
        }
        if minimized {
            let mut out = ctx.run_logic(&raw, |ctx| eframe::App::logic(app, ctx, &mut frame));
            out.viewport_commands.remove(&egui::ViewportId::ROOT)
        } else {
            let mut out = ctx.run_ui(raw, |ui| {
                eframe::App::logic(app, ui.ctx(), &mut frame);
                eframe::App::ui(app, ui, &mut frame);
            });
            out.textures_delta.clear();
            out.viewport_output
                .remove(&egui::ViewportId::ROOT)
                .map(|v| v.commands)
        }
        .unwrap_or_default()
    }

    /// The same, as (stay open, close).
    fn pass(
        app: &mut HashInvApp,
        ctx: &egui::Context,
        close: bool,
        minimized: bool,
    ) -> (bool, bool) {
        let commands = commands(app, ctx, close, minimized);
        (
            commands.contains(&egui::ViewportCommand::CancelClose),
            commands.contains(&egui::ViewportCommand::Close),
        )
    }

    fn wait_for_worker(app: &HashInvApp) {
        let limit = Instant::now() + Duration::from_secs(20);
        while app.worker.as_ref().is_some_and(|w| !w.is_finished()) {
            assert!(Instant::now() < limit, "the worker never ended");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn the_window_stays_until_the_cancelled_run_has_ended() {
        for minimized in [false, true] {
            let ctx = egui::Context::default();
            let (finish, wait) = channel::<()>();
            let mut app = app_running(move |cancel, tx| {
                wait.recv_timeout(Duration::from_secs(20)).unwrap();
                assert!(cancel.load(Ordering::SeqCst));
                tx.send(Msg::Done(Ok(RunSummary::default()))).unwrap();
            });
            assert_eq!(pass(&mut app, &ctx, false, minimized), (false, false));
            assert!(!app.cancel.load(Ordering::SeqCst));
            // Every close request is held while the worker is busy, and the window keeps running.
            assert_eq!(pass(&mut app, &ctx, true, minimized), (true, false));
            assert!(app.cancel.load(Ordering::SeqCst));
            assert_eq!(app.notice, Some(app.state.tr("closing")));
            assert_eq!(pass(&mut app, &ctx, true, minimized), (true, false));
            assert_eq!(pass(&mut app, &ctx, false, minimized), (false, false));
            assert!(ctx.has_requested_repaint(), "nothing would wake the window");
            finish.send(()).unwrap();
            wait_for_worker(&app);
            assert_eq!(pass(&mut app, &ctx, false, minimized), (false, true));
            assert_eq!(pass(&mut app, &ctx, true, minimized), (false, false));
        }
    }

    #[test]
    fn a_problem_while_closing_is_shown_before_the_window_goes() {
        #[derive(Clone, Copy, PartialEq)]
        enum Problem {
            Failed,
            Panicked,
            CaseLog,
            Refused,
        }
        for problem in [
            Problem::Failed,
            Problem::Panicked,
            Problem::CaseLog,
            Problem::Refused,
        ] {
            let ctx = egui::Context::default();
            let (finish, wait) = channel::<()>();
            let mut app = app_running(move |_, tx| {
                wait.recv_timeout(Duration::from_secs(20)).unwrap();
                assert!(problem != Problem::Panicked, "expected by this test");
                let result = if problem == Problem::CaseLog {
                    tx.send(Msg::Event(Event::Error {
                        path: None,
                        message: "case log: run_finished not recorded".into(),
                    }))
                    .unwrap();
                    Ok(RunSummary::default())
                } else if problem == Problem::Refused {
                    tx.send(Msg::Event(Event::RunFinished {
                        items: 0,
                        bytes: 0,
                        errors: 0,
                        elapsed_ms: 1,
                        high: 0,
                        medium: 0,
                        low: 0,
                        info: 0,
                        report_dir: "no-such-run/reports".into(),
                        log_dir: "no-such-run/logs".into(),
                        cancelled: true,
                    }))
                    .unwrap();
                    Ok(RunSummary::default())
                } else {
                    Err("disk full".into())
                };
                tx.send(Msg::Done(result)).unwrap();
            });
            assert_eq!(pass(&mut app, &ctx, true, false), (true, false));
            finish.send(()).unwrap();
            wait_for_worker(&app);
            // Closed from the taskbar while minimized: the window comes back to show the problem.
            let asked = commands(&mut app, &ctx, false, true);
            assert!(asked.contains(&egui::ViewportCommand::Minimized(false)));
            assert!(!asked.contains(&egui::ViewportCommand::Close));
            assert_eq!(app.notice, None);
            match problem {
                Problem::Failed => assert_eq!(app.state.phase, Phase::Failed("disk full".into())),
                Problem::Panicked => assert_eq!(
                    app.state.phase,
                    Phase::Failed(app.state.tr("worker_interrupted"))
                ),
                Problem::CaseLog => assert!(app.state.warnings[0].contains("case log")),
                Problem::Refused => assert!(app.state.view_error.is_some()),
            }
            // Nothing is left to wait for: the next close goes through.
            assert_eq!(pass(&mut app, &ctx, true, false), (false, false));
        }
    }

    #[test]
    fn the_partial_results_of_a_real_build_do_not_hold_the_window() {
        let dir = tempfile::tempdir().unwrap();
        let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/sample/case");
        crate::state::tests::copy_dir(&sample, dir.path());
        let ctx = egui::Context::default();
        let mut app = HashInvApp::new();
        app.state.set_case_dir(&dir.path().display().to_string());
        app.state.timestamp = false;
        app.start(&ctx);
        assert_eq!(pass(&mut app, &ctx, true, true), (true, false));
        wait_for_worker(&app);
        let closed = pass(&mut app, &ctx, false, true);
        assert_eq!(closed, (false, true), "{:?}", app.state.view_error);
    }

    #[test]
    fn a_run_that_ended_before_does_not_hold_the_window() {
        for failed in [false, true] {
            let ctx = egui::Context::default();
            let mut app = app_running(move |_, tx| {
                let result = if failed {
                    Err("disk full".into())
                } else {
                    Ok(RunSummary::default())
                };
                tx.send(Msg::Done(result)).unwrap();
            });
            wait_for_worker(&app);
            assert_eq!(pass(&mut app, &ctx, false, false), (false, false));
            assert_eq!(pass(&mut app, &ctx, true, false), (false, false));
        }
    }

    fn launch(args: &[&str]) -> HashInvApp {
        HashInvApp::from_launch(parse_launch_args(args.iter().map(std::ffi::OsString::from)))
    }

    fn actions(app: &HashInvApp) -> Vec<&str> {
        app.state
            .ui_actions
            .iter()
            .map(|(a, _)| a.as_str())
            .collect()
    }

    #[test]
    fn launcher_case_dir_is_preset_and_audited() {
        let app = launch(&["--case-dir", "X"]);
        assert_eq!(app.state.case_dir, "X");
        assert_eq!(app.case_entry, "X");
        assert!(app.state.case_error.is_some(), "X is not a case folder");
        assert_eq!(
            actions(&app),
            ["ui_case_dir_from_launcher", "ui_case_dir_changed"]
        );
        let d = &app.state.ui_actions[0].1;
        assert_eq!(d["path"], "X");
        assert!(d["at_utc"].as_str().is_some_and(|t| t.ends_with('Z')));
        assert!(app.notice.is_none());
    }

    #[test]
    fn a_dropped_folder_is_the_case_and_extras_are_noted() {
        let app = launch(&["C:\\CASE", "b.pdf"]);
        assert_eq!(app.state.case_dir, "C:\\CASE");
        assert_eq!(
            actions(&app),
            ["ui_case_dir_changed", "ui_launch_argument_ignored"]
        );
        assert!(app.notice.as_deref().is_some_and(|n| n.contains("b.pdf")));
        let app = launch(&["--case-dir"]);
        assert!(app.state.case_dir.is_empty());
        assert_eq!(actions(&app), ["ui_launch_argument_ignored"]);
    }

    fn event(n: u64) -> TimeEvent {
        TimeEvent {
            id: format!("rv-hashinv:R1:E{:04}:fs.modified:{}", n % 50 + 1, n),
            utc_s: 1_794_268_800 + n as i64,
            utc_ns: 0,
            zone: if n.is_multiple_of(7) {
                ZoneInfo::Unknown
            } else {
                ZoneInfo::Explicit
            },
            offset_min: if n.is_multiple_of(7) { None } else { Some(0) },
            precision: Precision::Second,
            original: format!("2026-11-10 00:00:{:02}", n % 60),
            kind: if n.is_multiple_of(2) {
                "fs.modified".into()
            } else {
                "exif.original".into()
            },
            item: ItemRef {
                evidence_id: format!("E{:04}", n % 50 + 1),
                path: format!("evidence/file-{}.jpg", n % 50 + 1),
                sub: String::new(),
                sha256: String::new(),
            },
            source: SourceRef {
                tool: if n.is_multiple_of(3) {
                    "rv-imgauth"
                } else {
                    "rv-hashinv"
                }
                .into(),
                tool_version: "0.4.1".into(),
                run_id: "R1".into(),
                run_dir: "runs/rv-hashinv/R1".into(),
                file: "logs/hashes.csv".into(),
                file_sha256: "00".repeat(32),
                pointer: format!("line:{}", n + 2),
            },
            details: Default::default(),
        }
    }

    /// A finished timeline build written the way the pipeline writes one (audit chain, digests), with `n` events
    /// and one signal naming two of them.
    fn synthetic_build(tag: &str, n: u64) -> PathBuf {
        let run = std::env::temp_dir()
            .join(format!("rv-tl-gui-{}-{}", tag, std::process::id()))
            .join("runs/rv-timeline/20261113T100000Z-abcdef");
        let _ = std::fs::remove_dir_all(&run);
        let (logs, reports) = (run.join("logs"), run.join("reports"));
        std::fs::create_dir_all(&reports).unwrap();
        let mut text = String::with_capacity(n as usize * 700);
        for i in 0..n {
            text.push_str(&engine::timesketch_line(&event(i)));
            text.push('\n');
        }
        std::fs::write(reports.join("timeline.jsonl"), &text).unwrap();
        let (a, b) = (event(3).id, event(n - 2).id);
        let stats = json!({"timeline": {
            "display_zone": "Europe/Paris", "max_events_reached": false,
            "runs": [{"tool": "rv-hashinv", "tool_version": "0.4.1", "run_id": "R1", "run_dir": "runs/rv-hashinv/R1",
                      "status": "verified", "events": n},
                     {"tool": "rv-pdfauth", "tool_version": "0.2.0", "run_id": "R2", "run_dir": "runs/rv-pdfauth/R2",
                      "status": "excluded", "exclusion": {"reason": "digest_mismatch", "detail": "x.json"}, "events": 0}],
            "skipped": [],
            "signals": [{"code": "EXIF_AFTER_INTAKE", "severity": "medium", "events": [a, b],
                         "item": null, "params": {"delta_s": "60"}},
                        {"code": "RUN_NOT_VERIFIED", "severity": "high", "events": [],
                         "params": {"tool": "rv-pdfauth", "run_id": "R2", "reason": "digest_mismatch"}}]
        }});
        let stats = serde_json::to_vec_pretty(&stats).unwrap();
        std::fs::write(reports.join("statistics.json"), &stats).unwrap();
        let sha =
            |b: &[u8]| rv_timeline_core::hash::hash_bytes(b, rv_timeline_core::HashAlgo::Sha256);
        let mut log = AuditLog::create(&logs, "20261113T100000Z-abcdef", "tester").unwrap();
        log.record("run_started", None, json!({"purpose": "timeline"}))
            .unwrap();
        log.record(
            "timeline_written",
            Some("timeline.jsonl"),
            json!({"folder": "reports", "files": {"timeline.jsonl": {"sha256": sha(text.as_bytes())}}, "lines": n}),
        )
        .unwrap();
        log.record(
            "statistics_report_written",
            None,
            json!({"files": {"statistics.json": {"sha256": sha(&stats)}}}),
        )
        .unwrap();
        log.record("run_finished", None, json!({"events": n}))
            .unwrap();
        run
    }

    fn frame(app: &mut HashInvApp, ctx: &egui::Context) {
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1400.0, 900.0),
            )),
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw, |ui| app.draw(ui));
        out.textures_delta.clear();
    }

    #[test]
    fn a_tampered_timeline_is_refused_and_the_refusal_is_reviewed() {
        let run = synthetic_build("tamper", 40);
        let mut app = HashInvApp::new();
        assert!(app.state.open_run(&run), "{:?}", app.state.view_error);
        assert_eq!(app.state.view.as_ref().unwrap().len(), 40);
        // One changed byte in timeline.jsonl after the build.
        let path = run.join("reports/timeline.jsonl");
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::write(
            &path,
            text.replacen("2026-11-10 00:00:05", "2026-11-10 00:00:06", 1),
        )
        .unwrap();
        assert!(!app.state.open_run(&run), "tampered timeline refused");
        assert!(app.state.view.is_none() && app.state.filtered.is_empty());
        let err = app.state.view_error.clone().unwrap();
        assert!(
            err.contains("timeline.jsonl") && err.contains("digest"),
            "{}",
            err
        );
        // Nothing of it is drawn: the timeline page cannot open and the main page shows the refusal.
        app.state.open_view_page();
        assert!(!app.state.view_page);
        let ctx = egui::Context::default();
        frame(&mut app, &ctx);
        // Both the view and the refusal are in the build's review log, chained to run_finished.
        let logs = run.join("logs");
        assert_eq!(rv_timeline_core::review::verify(&logs), Ok(Some(2)));
        let review = std::fs::read_to_string(logs.join("review.jsonl")).unwrap();
        assert!(
            review.contains("\"ui_timeline_viewed\"") && review.contains("\"ui_timeline_refused\"")
        );
        // A tampered statistics.json is refused the same way.
        std::fs::write(&path, text).unwrap();
        assert!(app.state.open_run(&run));
        let stats = run.join("reports/statistics.json");
        let s = std::fs::read_to_string(&stats).unwrap();
        std::fs::write(&stats, s.replace("\"high\"", "\"low\"")).unwrap();
        assert!(!app.state.open_run(&run));
        assert!(
            app.state
                .view_error
                .as_deref()
                .unwrap()
                .contains("statistics.json")
        );
        let _ = std::fs::remove_dir_all(run.ancestors().nth(3).unwrap());
    }

    #[test]
    fn a_line_changed_while_open_is_not_shown() {
        let run = synthetic_build("live", 20);
        let mut app = HashInvApp::new();
        assert!(app.state.open_run(&run));
        let path = run.join("reports/timeline.jsonl");
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, text.replacen("00:00:01\"", "00:00:09\"", 1)).unwrap();
        let v = app.state.view.as_mut().unwrap();
        assert!(v.row(0).is_ok());
        let err = v.row(1).unwrap_err();
        assert!(err.contains("changed"), "{}", err);
        let _ = std::fs::remove_dir_all(run.ancestors().nth(3).unwrap());
    }

    #[test]
    fn a_large_timeline_renders_only_the_visible_rows() {
        const N: u64 = 120_000;
        let run = synthetic_build("large", N);
        let mut app = HashInvApp::new();
        assert!(app.state.open_run(&run), "{:?}", app.state.view_error);
        let v = app.state.view.as_ref().unwrap();
        assert_eq!(v.len(), N as usize);
        assert_eq!(v.lines_parsed(), 0, "the index parses no event for display");
        assert_eq!(v.signal_rows[0], vec![3, (N - 2) as u32]);
        app.state.open_view_page();
        let ctx = egui::Context::default();
        for _ in 0..3 {
            frame(&mut app, &ctx);
        }
        let parsed = app.state.view.as_ref().unwrap().lines_parsed();
        assert!(
            parsed > 0 && parsed < 200,
            "only the visible rows are read: {}",
            parsed
        );
        // Selecting the signal scrolls to its last event (row N-2) and reads only that page.
        app.state.select_signal(Some(0));
        assert_eq!(app.state.scroll_to, Some(3));
        app.state.scroll_to = Some((N - 2) as usize);
        for _ in 0..3 {
            frame(&mut app, &ctx);
        }
        let v = app.state.view.as_ref().unwrap();
        assert!(v.cached_rows() < 400, "{}", v.cached_rows());
        assert!(v.lines_parsed() < 400, "{}", v.lines_parsed());
        assert!(app.state.highlighted((N - 2) as u32) && !app.state.highlighted(4));
        // Filters work on the index, without reading events.
        let before = app.state.view.as_ref().unwrap().lines_parsed();
        app.state.set_filters(Filters {
            tool: Some("rv-imgauth".into()),
            ..Default::default()
        });
        assert_eq!(app.state.filtered.len(), N.div_ceil(3) as usize);
        app.state.set_filters(Filters {
            severity: Some(Severity::Medium),
            ..Default::default()
        });
        assert_eq!(app.state.filtered, vec![3, (N - 2) as u32]);
        app.state
            .set_filter_window("2026-11-10 00:00:10", "2026-11-10 00:00:19")
            .unwrap();
        assert!(app.state.filtered.is_empty(), "severity and window combine");
        app.state.set_filters(Filters {
            from_s: app.state.filters.from_s,
            to_s: app.state.filters.to_s,
            ..Default::default()
        });
        assert_eq!(app.state.filtered.len(), 10);
        assert_eq!(app.state.view.as_ref().unwrap().lines_parsed(), before);
        let _ = std::fs::remove_dir_all(run.ancestors().nth(3).unwrap());
    }
}
