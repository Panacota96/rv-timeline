//! In-app "How to use" help (R-045). Generic and byte-identical in every Rakvor tool and the forge template: it
//! holds no tool wording. The words are data in `i18n/<lang>.json`, section `help`; the screens and fields a tool
//! documents are its registry ([`Screen`] list, `src/gui/src/help_fields.rs`).
//!
//! ```text
//! help.panel.<key>                       the panel's own words (PANEL_KEYS)
//! help.<screen>.title                    screen name in the panel's switcher
//! help.<screen>.purpose                  what the screen is for (1-2 sentences)
//! help.<screen>.steps[]                  the steps, in order
//! help.<screen>.field.<id>.meaning       what the field means (also its hover text in the form)
//! help.<screen>.field.<id>.input         what to enter: format, example
//! help.<screen>.field.<id>.required      "yes" (marked " *" in the form), "no" or "button"
//! help.<screen>.field.<id>.default       the value used when left alone (needed when required is "no")
//! help.<screen>.field.<id>.validation    what makes it invalid (needed when required is "yes")
//! help.<screen>.outputs[]                files written (and where) and what the screen shows
//! ```
//!
//! The form uses [`Help::field_label`] (label, with " *" when required) and [`Help::field_tip`] (hover text) with
//! literal ids, so [`source_problems`] can check the registry against the GUI source; [`problems`] checks the
//! data in every language; [`markdown`] writes the quick guide's field tables from the same data. Only plain
//! ASCII/Latin-1 marks are drawn (egui's default fonts lack many symbols).

use eframe::egui;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{Metadata, symlink_metadata};
use std::io;
use std::path::{Path, PathBuf};

/// One documented field (or control) of a screen: its stable id and the `ui` key of the label the form shows.
pub struct Field {
    pub id: &'static str,
    pub label: &'static str,
}

/// A registry entry: `field("case_dir", "case_dir")` (id, `ui` key of its label).
pub const fn field(id: &'static str, label: &'static str) -> Field {
    Field { id, label }
}

/// One screen (tab) of the window and the fields it documents, in the order the form shows them.
pub struct Screen {
    pub id: &'static str,
    pub fields: &'static [Field],
}

/// The whole i18n catalogue of a language (`ui` and `help` sections are read).
pub type Catalog = fn(&str) -> &'static Value;

/// The panel's own words, `help.panel.<key>`.
pub const PANEL_KEYS: &[&str] = &[
    "open",
    "open_tip",
    "title",
    "close",
    "screens",
    "purpose",
    "steps",
    "fields",
    "required_note",
    "col_field",
    "col_meaning",
    "col_required",
    "col_input",
    "col_validation",
    "yes",
    "no",
    "button",
    "default",
    "outputs",
    "read_only",
    "guide",
    "guide_file",
    "guide_open",
    "guide_missing",
    "guide_launch_failed",
    "escape",
];
const SCREEN_KEYS: &[&str] = &["title", "purpose", "steps", "field", "outputs"];
const FIELD_KEYS: &[&str] = &["meaning", "input", "required", "default", "validation"];
const REQUIRED_VALUES: &[&str] = &["yes", "no", "button"];
/// What the form appends to the label of a required field.
pub const REQUIRED_MARK: &str = " *";

/// The help panel's state and the words of the interface language.
pub struct Help {
    catalog: Catalog,
    screens: &'static [Screen],
    lang: String,
    open: bool,
    guide_message: Option<&'static str>,
    guide_file: Option<&'static str>,
    guide_path: Option<PathBuf>,
    guide_present: bool,
    shown: usize,
    events: Vec<(String, Value)>,
    drawn: RefCell<BTreeMap<String, BTreeSet<String>>>,
}

fn text_of(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

/// A label as the help shows it: `%{name}` placeholders become `<name>` ("Update to <latest>").
fn plain_label(s: &str) -> String {
    s.replace("%{", "<").replace('}', ">")
}

impl Help {
    pub fn new(catalog: Catalog, screens: &'static [Screen]) -> Self {
        Help {
            catalog,
            screens,
            lang: "en".into(),
            open: false,
            guide_message: None,
            guide_file: None,
            guide_path: None,
            guide_present: false,
            shown: 0,
            events: vec![],
            drawn: RefCell::default(),
        }
    }

    /// The interface language (called every frame by the window).
    pub fn set_lang(&mut self, lang: &str) {
        if self.lang != lang {
            self.lang = lang.to_string();
            self.guide_message = None;
            self.guide_file = None;
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// The screen the panel shows.
    pub fn shown_screen(&self) -> &'static str {
        self.screens.get(self.shown).map_or("", |s| s.id)
    }

    fn index(&self, screen: &str) -> usize {
        self.screens
            .iter()
            .position(|s| s.id == screen)
            .unwrap_or(0)
    }

    /// Opens the panel on `screen` (the current tab); recorded as `ui_help_opened`.
    pub fn open(&mut self, screen: &str) {
        self.shown = self.index(screen);
        self.open = true;
        self.guide_message = None;
        self.guide_file = None;
        let s = self.shown_screen();
        self.events
            .push(("ui_help_opened".into(), json!({"screen": s})));
    }

    /// Closes the panel; recorded as `ui_help_closed`.
    pub fn close(&mut self) {
        if self.open {
            self.open = false;
            self.events.push((
                "ui_help_closed".into(),
                json!({"screen": self.shown_screen()}),
            ));
        }
    }

    /// The user actions of the panel since the last call, for the tool's audit log.
    pub fn take_events(&mut self) -> Vec<(String, Value)> {
        std::mem::take(&mut self.events)
    }

    fn root(&self) -> &'static Value {
        (self.catalog)(&self.lang)
    }

    fn panel(&self, key: &str) -> String {
        text_of(&self.root()["help"]["panel"][key])
    }

    fn entry(&self, screen: &str, id: &str) -> &'static Value {
        &self.root()["help"][screen]["field"][id]
    }

    fn registered(&self, screen: &str, id: &str) -> Option<&'static Field> {
        self.screens
            .iter()
            .find(|s| s.id == screen)?
            .fields
            .iter()
            .find(|f| f.id == id)
    }

    /// True when the field is required (`required` is "yes").
    pub fn required(&self, screen: &str, id: &str) -> bool {
        self.entry(screen, id)["required"] == "yes"
    }

    /// The field's label as the form shows it: its `ui` text, with " *" when it is required.
    pub fn field_label(&self, screen: &str, id: &str) -> String {
        let key = self.registered(screen, id).map_or(id, |f| f.label);
        let label = text_of(&self.root()["ui"][key]);
        let label = if label.is_empty() {
            key.to_string()
        } else {
            label
        };
        if self.required(screen, id) {
            format!("{label}{REQUIRED_MARK}")
        } else {
            label
        }
    }

    /// The field's meaning, as hover text on the input (also when it is disabled). Records that the GUI drew it.
    pub fn field_tip(&self, r: egui::Response, screen: &str, id: &str) -> egui::Response {
        {
            let mut drawn = self.drawn.borrow_mut();
            if let Some(fields) = drawn.get_mut(screen) {
                if !fields.contains(id) {
                    fields.insert(id.into());
                }
            } else {
                drawn.insert(screen.into(), BTreeSet::from([id.into()]));
            }
        }
        let Some(text) = self.entry(screen, id)["meaning"]
            .as_str()
            .filter(|s| !s.is_empty())
        else {
            return r;
        };
        // egui also uses hover text to describe widgets to screen readers.
        if r.ctx.has_accesskit_node(r.id) {
            return r.on_hover_text(text).on_disabled_hover_text(text);
        }
        let tip = |ui: &mut egui::Ui| {
            ui.set_max_width(ui.spacing().tooltip_width);
            ui.label(text);
        };
        r.on_hover_ui(tip).on_disabled_hover_ui(tip)
    }

    /// The (screen, field) pairs the GUI drew with [`Help::field_tip`] so far (tests).
    pub fn drawn(&self) -> Vec<(String, String)> {
        self.drawn
            .borrow()
            .iter()
            .flat_map(|(screen, fields)| fields.iter().map(move |id| (screen.clone(), id.clone())))
            .collect()
    }

    /// The "How to use" button for the top bar; opens the panel on `screen`.
    pub fn how_to_use(&mut self, ui: &mut egui::Ui, screen: &str) {
        let b = egui::Button::new(egui::RichText::new(self.panel("open")).strong())
            .stroke(egui::Stroke::new(1.5, ui.visuals().hyperlink_color))
            .min_size(egui::vec2(110.0, 28.0));
        if ui.add(b).on_hover_text(self.panel("open_tip")).clicked() {
            if self.open && self.shown_screen() == screen {
                self.close();
            } else {
                self.open(screen);
            }
        }
    }

    fn open_guide(
        &mut self,
        exe_dir: Option<&Path>,
        guide_file: &str,
        open: impl FnOnce(&Path) -> io::Result<()>,
    ) {
        let path = exe_dir.map(|dir| dir.join("docs").join(guide_file));
        let mut details = json!({"path": path.map(|p| p.display().to_string())});
        let (result, message) = match checked_guide(exe_dir, guide_file).map(|p| open(&p)) {
            None => ("refused", Some("guide_missing")),
            Some(Err(error)) => {
                details["error"] = json!(error.to_string());
                ("launch_failed", Some("guide_launch_failed"))
            }
            Some(Ok(())) => ("launch_requested", None),
        };
        self.guide_message = message;
        details["result"] = json!(result);
        self.events.push(("ui_help_guide_opened".into(), details));
    }

    /// Draws the panel (a window over the form) when it is open. **Close** or Escape closes it.
    pub fn show(&mut self, ctx: &egui::Context) {
        if !self.open {
            return;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.close();
            return;
        }
        let area = ctx.content_rect();
        let width = (area.width() - 80.0).clamp(320.0, 980.0);
        let height = (area.height() - 120.0).max(240.0);
        let mut close = false;
        let mut chosen = None;
        let mut open_guide = false;
        // Cache only the display hint. The click always checks the actual file again.
        let guide_file = self.root()["help"]["panel"]["guide_file"]
            .as_str()
            .unwrap_or_default();
        if self.guide_file != Some(guide_file) {
            self.guide_file = Some(guide_file);
            self.guide_message = None;
            self.guide_path = std::env::current_exe()
                .ok()
                .and_then(|exe| Some(exe.parent()?.join("docs").join(guide_file)));
            self.guide_present = self
                .guide_path
                .as_ref()
                .is_some_and(|p| symlink_metadata(p).is_ok());
        }
        let title = self.panel("title");
        egui::Window::new(title)
            .id(egui::Id::unique("rakvor-help-panel"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .fixed_size([width, height])
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(self.panel("screens")).strong());
                    for (i, s) in self.screens.iter().enumerate() {
                        let t = text_of(&self.root()["help"][s.id]["title"]);
                        if ui.selectable_label(i == self.shown, t).clicked() && i != self.shown {
                            chosen = Some(i);
                        }
                    }
                });
                ui.separator();
                egui::ScrollArea::vertical()
                    .max_height(height - 70.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| open_guide = self.body(ui, width - 40.0));
                ui.separator();
                ui.horizontal(|ui| {
                    close = ui
                        .add(egui::Button::new(
                            egui::RichText::new(self.panel("close")).strong(),
                        ))
                        .clicked();
                    ui.weak(self.panel("escape"));
                });
            });
        if let Some(i) = chosen {
            self.shown = i;
            self.events.push((
                "ui_help_screen_selected".into(),
                json!({"screen": self.shown_screen()}),
            ));
        }
        if open_guide {
            let exe = std::env::current_exe().ok();
            self.open_guide(exe.as_deref().and_then(Path::parent), guide_file, open_path);
        }
        if close {
            self.close();
        }
    }

    /// The shown screen's purpose, steps, field table, outputs and guide. Returns true if Open was clicked.
    fn body(&self, ui: &mut egui::Ui, width: f32) -> bool {
        let Some(screen) = self.screens.get(self.shown) else {
            return false;
        };
        let h = &self.root()["help"][screen.id];
        let heading = |ui: &mut egui::Ui, t: String| {
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(t)
                    .strong()
                    .size(15.0)
                    .color(ui.visuals().hyperlink_color),
            );
        };
        ui.label(
            egui::RichText::new(text_of(&h["title"]))
                .strong()
                .size(18.0),
        );
        heading(ui, self.panel("purpose"));
        ui.add(egui::Label::new(text_of(&h["purpose"])).wrap());
        heading(ui, self.panel("steps"));
        for (n, s) in h["steps"].as_array().into_iter().flatten().enumerate() {
            ui.add(egui::Label::new(format!("{}. {}", n + 1, text_of(s))).wrap());
        }
        heading(ui, self.panel("fields"));
        ui.weak(self.panel("required_note"));
        let col = ((width - 4.0 * 12.0) / 5.0).max(60.0);
        egui::Grid::new(("rakvor-help-fields", screen.id))
            .striped(true)
            .num_columns(5)
            .spacing([12.0, 6.0])
            .min_col_width(col)
            .max_col_width(col)
            .show(ui, |ui| {
                for k in [
                    "col_field",
                    "col_meaning",
                    "col_required",
                    "col_input",
                    "col_validation",
                ] {
                    ui.add(egui::Label::new(egui::RichText::new(self.panel(k)).strong()).wrap());
                }
                ui.end_row();
                for f in screen.fields {
                    let e = self.entry(screen.id, f.id);
                    let label = plain_label(&self.field_label(screen.id, f.id));
                    ui.add(egui::Label::new(egui::RichText::new(label).strong()).wrap());
                    ui.add(egui::Label::new(text_of(&e["meaning"])).wrap());
                    ui.add(egui::Label::new(self.required_text(e)).wrap());
                    ui.add(egui::Label::new(text_of(&e["input"])).wrap());
                    let v = text_of(&e["validation"]);
                    ui.add(egui::Label::new(if v.is_empty() { "-".into() } else { v }).wrap());
                    ui.end_row();
                }
            });
        heading(ui, self.panel("outputs"));
        for o in h["outputs"].as_array().into_iter().flatten() {
            ui.add(egui::Label::new(format!("- {}", text_of(o))).wrap());
        }
        ui.add_space(4.0);
        ui.add(egui::Label::new(egui::RichText::new(self.panel("read_only")).italics()).wrap());
        heading(ui, self.panel("guide"));
        if let Some(path) = &self.guide_path {
            ui.add(
                egui::Label::new(egui::RichText::new(path.display().to_string()).monospace())
                    .wrap(),
            );
        }
        if let Some(key) = self.guide_message {
            ui.weak(self.panel(key));
        } else if !self.guide_present {
            ui.weak(self.panel("guide_missing"));
        }
        self.guide_present && ui.button(self.panel("guide_open")).clicked()
    }

    /// "Required", "Optional (default: ...)" or "Button".
    fn required_text(&self, e: &Value) -> String {
        match e["required"].as_str().unwrap_or("no") {
            "yes" => self.panel("yes"),
            "button" => self.panel("button"),
            _ => {
                let d = text_of(&e["default"]);
                format!(
                    "{} ({})",
                    self.panel("no"),
                    self.panel("default").replace("%{value}", &d)
                )
            }
        }
    }
}

fn checked_guide(exe_dir: Option<&Path>, guide_file: &str) -> Option<PathBuf> {
    let exe_dir = exe_dir.filter(|p| p.is_absolute())?.canonicalize().ok()?;
    let docs = exe_dir.join("docs");
    // A redirected docs directory would move the containment boundary itself.
    let metadata = symlink_metadata(&docs).ok()?;
    if !metadata.is_dir() || is_redirect(&metadata) {
        return None;
    }
    let docs = docs.canonicalize().ok()?;
    if docs.parent() != Some(exe_dir.as_path()) {
        return None;
    }
    let guide = docs.join(guide_file);
    let metadata = symlink_metadata(&guide).ok()?;
    if !metadata.is_file() || is_redirect(&metadata) {
        return None;
    }
    let guide = guide.canonicalize().ok()?;
    guide.starts_with(&docs).then(|| plain_path(&guide))
}

// Windows viewers may refuse the verbatim paths returned by canonicalize.
fn plain_path(p: &Path) -> PathBuf {
    let Some(rest) = p.to_str().and_then(|s| s.strip_prefix(r"\\?\")) else {
        return p.to_path_buf();
    };
    if let Some(unc) = rest.strip_prefix(r"UNC\") {
        return PathBuf::from(format!(r"\\{unc}"));
    }
    match rest.as_bytes() {
        [drive, b':', b'\\', ..] if drive.is_ascii_alphabetic() => PathBuf::from(rest),
        _ => p.to_path_buf(),
    }
}

fn is_redirect(metadata: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return true;
        }
    }
    metadata.file_type().is_symlink()
}

#[cfg(any(windows, test))]
fn explorer_arg(path: &Path) -> io::Result<std::ffi::OsString> {
    if path.as_os_str().as_encoded_bytes().contains(&b'"') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "quote in guide path",
        ));
    }
    let mut arg = std::ffi::OsString::from("\"");
    arg.push(path);
    arg.push("\"");
    Ok(arg)
}

/// Waits for the launcher in the background, so that it does not stay as a zombie process.
#[cfg(unix)]
fn reap(mut child: std::process::Child) {
    std::thread::spawn(move || child.wait());
}

fn open_path(p: &Path) -> io::Result<()> {
    use std::process::Command;
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Explorer also splits on commas. Its exit status cannot confirm display.
        Command::new("explorer")
            .raw_arg(explorer_arg(p)?)
            .spawn()
            .map(|_| ())
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open").arg(p).spawn().map(reap)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open").arg(p).spawn().map(reap)
    }
}

fn nonempty(v: &Value) -> bool {
    v.as_str().is_some_and(|s| !s.trim().is_empty())
}

fn list(v: &Value) -> Option<usize> {
    let a = v.as_array()?;
    (!a.is_empty() && a.iter().all(nonempty)).then_some(a.len())
}

/// What is missing or orphaned in the help data, one line per problem (empty when complete): the panel words,
/// every screen's title, purpose, steps and outputs, and every registered field's meaning, input and required
/// flag (equal in every language; a default when optional, a validation when required) in every language; the
/// label key of each field in `ui`; and no `help` entry that the registry does not list.
pub fn problems(catalog: Catalog, screens: &[Screen], langs: &[&str]) -> Vec<String> {
    let mut out = vec![];
    let mut seen = BTreeSet::new();
    for s in screens {
        if s.id == "panel" || !seen.insert(s.id) {
            out.push(format!("screen id `{}` is reserved or repeated", s.id));
        }
        let mut ids = BTreeSet::new();
        for f in s.fields {
            if !ids.insert(f.id) {
                out.push(format!("{}: field `{}` is registered twice", s.id, f.id));
            }
        }
    }
    let first = langs.first().copied().unwrap_or("en");
    for lang in langs {
        let root = catalog(lang);
        let help = &root["help"];
        for k in PANEL_KEYS {
            if !nonempty(&help["panel"][k]) {
                out.push(format!("{lang}: help.panel.{k} is missing"));
            }
        }
        for s in screens {
            let h = &help[s.id];
            for k in ["title", "purpose"] {
                if !nonempty(&h[k]) {
                    out.push(format!("{lang}: help.{}.{k} is missing", s.id));
                }
            }
            for k in ["steps", "outputs"] {
                match (list(&h[k]), list(&catalog(first)["help"][s.id][k])) {
                    (None, _) => {
                        out.push(format!("{lang}: help.{}.{k} must be a list of texts", s.id))
                    }
                    (Some(n), Some(m)) if n != m => out.push(format!(
                        "{lang}: help.{}.{k} has {n} items, {first} has {m}",
                        s.id
                    )),
                    _ => {}
                }
            }
            for f in s.fields {
                let e = &h["field"][f.id];
                let at = format!("{lang}: help.{}.field.{}", s.id, f.id);
                for k in ["meaning", "input"] {
                    if !nonempty(&e[k]) {
                        out.push(format!("{at}.{k} is missing"));
                    }
                }
                let req = e["required"].as_str().unwrap_or_default();
                if !REQUIRED_VALUES.contains(&req) {
                    out.push(format!("{at}.required must be yes, no or button"));
                } else if catalog(first)["help"][s.id]["field"][f.id]["required"] != req {
                    out.push(format!("{at}.required differs from {first}"));
                }
                if req == "no" && !nonempty(&e["default"]) {
                    out.push(format!("{at}.default is missing (optional field)"));
                }
                if req == "yes" && !nonempty(&e["validation"]) {
                    out.push(format!("{at}.validation is missing (required field)"));
                }
                for k in e.as_object().map(|o| o.keys()).into_iter().flatten() {
                    if !FIELD_KEYS.contains(&k.as_str()) {
                        out.push(format!("{at}.{k} is not a help key"));
                    }
                }
                if !nonempty(&root["ui"][f.label]) {
                    out.push(format!("{at}: its label ui.{} is missing", f.label));
                }
            }
            for k in h.as_object().map(|o| o.keys()).into_iter().flatten() {
                if !SCREEN_KEYS.contains(&k.as_str()) {
                    out.push(format!("{lang}: help.{}.{k} is not a help key", s.id));
                }
            }
            for id in h["field"]
                .as_object()
                .map(|o| o.keys())
                .into_iter()
                .flatten()
            {
                if !s.fields.iter().any(|f| f.id == id) {
                    out.push(format!(
                        "{lang}: help.{}.field.{id} is orphaned (not in the registry)",
                        s.id
                    ));
                }
            }
        }
        for k in help.as_object().map(|o| o.keys()).into_iter().flatten() {
            if k != "panel" && !screens.iter().any(|s| s.id == k) {
                out.push(format!(
                    "{lang}: help.{k} is orphaned (not a registered screen)"
                ));
            }
        }
    }
    out
}

// Comments are replaced by spaces. Skip over literals so comment markers inside them are kept.
fn without_rust_comments(src: &str) -> String {
    let bytes = src.as_bytes();
    let mut out = String::with_capacity(src.len());
    let (mut i, mut kept) = (0, 0);
    while i < bytes.len() {
        let start = i;
        match &bytes[i..] {
            [b'/', b'/', ..] => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            [b'/', b'*', ..] => {
                i += 2;
                let mut depth = 1;
                while i < bytes.len() && depth > 0 {
                    match &bytes[i..] {
                        [b'/', b'*', ..] => {
                            depth += 1;
                            i += 2;
                        }
                        [b'*', b'/', ..] => {
                            depth -= 1;
                            i += 2;
                        }
                        _ => i += 1,
                    }
                }
            }
            [b'"', ..] => {
                i = rust_string_end(bytes, i + 1, None);
                continue;
            }
            [b'r', b'"' | b'#', ..] => {
                let hashes = bytes[i + 1..].iter().take_while(|&&b| b == b'#').count();
                i += 1 + hashes;
                if bytes.get(i) == Some(&b'"') {
                    i = rust_string_end(bytes, i + 1, Some(hashes));
                }
                continue;
            }
            // A double quote can also occur in a character literal. Longer escapes contain neither
            // double quotes nor comment delimiters, and a lifetime must not open a literal.
            [b'\'', b'"', b'\'', ..] | [b'\'', b'\\', b'"', b'\'', ..] => {
                i += if bytes[i + 1] == b'\\' { 4 } else { 3 };
                continue;
            }
            _ => {
                i += 1;
                continue;
            }
        }
        out.push_str(&src[kept..start]);
        out.push(' ');
        kept = i;
    }
    out.push_str(&src[kept..]);
    out
}

fn rust_string_end(bytes: &[u8], mut i: usize, raw_hashes: Option<usize>) -> usize {
    while i < bytes.len() {
        match (bytes[i], raw_hashes) {
            (b'\\', None) => i += 2,
            (b'"', None) => return i + 1,
            (b'"', Some(hashes))
                if bytes
                    .get(i + 1..i + 1 + hashes)
                    .is_some_and(|suffix| suffix.iter().all(|&b| b == b'#')) =>
            {
                return i + 1 + hashes;
            }
            _ => i += 1,
        }
    }
    bytes.len()
}

/// The (screen, id) pairs of every `field_tip(..., "screen", "id")` and `field_label("screen", "id")` call in a
/// piece of source (comments and whitespace ignored).
pub fn source_fields(src: &str) -> Vec<(String, String)> {
    source_fields_for(src, &[".field_tip(", ".field_label("])
}

fn source_fields_for(src: &str, calls: &[&str]) -> Vec<(String, String)> {
    let s: String = without_rust_comments(src)
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    let mut out = vec![];
    for &call in calls {
        for (i, _) in s.match_indices(call) {
            let rest = &s[i + call.len()..];
            let mut depth = 0;
            let mut end = rest.len();
            for (j, c) in rest.char_indices() {
                match c {
                    '(' => depth += 1,
                    ')' if depth == 0 => {
                        end = j;
                        break;
                    }
                    ')' => depth -= 1,
                    _ => {}
                }
            }
            let lits: Vec<&str> = rest[..end].split('"').skip(1).step_by(2).collect();
            if lits.len() >= 2 {
                let n = lits.len();
                out.push((lits[n - 2].to_string(), lits[n - 1].to_string()));
            }
        }
    }
    out
}

/// The registry against the GUI source: every registered field is drawn with `field_tip` somewhere, and every
/// `field_tip` / `field_label` call names a registered field. One line per problem.
pub fn source_problems(screens: &[Screen], sources: &[&str]) -> Vec<String> {
    let used: Vec<(String, String)> = sources.iter().flat_map(|s| source_fields(s)).collect();
    let tips: BTreeSet<(String, String)> = sources
        .iter()
        .flat_map(|s| source_fields_for(s, &[".field_tip("]))
        .collect();
    let mut out = vec![];
    for (s, id) in &used {
        let known = screens
            .iter()
            .any(|x| x.id == s && x.fields.iter().any(|f| f.id == id));
        if !known {
            out.push(format!(
                "the GUI uses help field {s}.{id}, which is not in the registry"
            ));
        }
    }
    for s in screens {
        for f in s.fields {
            if !tips.contains(&(s.id.to_string(), f.id.to_string())) {
                out.push(format!(
                    "{}.{} is registered but no input is drawn with field_tip",
                    s.id, f.id
                ));
            }
        }
    }
    out
}

fn md(s: &str) -> String {
    s.replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('|', "\\|")
        .replace('*', "\\*")
}

/// The quick guide's field reference in `lang`, from the same data as the panel: for each screen its title (a
/// `###` heading), purpose, numbered steps, field table and outputs, then the read-only note.
pub fn markdown(catalog: Catalog, screens: &[Screen], lang: &str) -> String {
    let mut h = Help::new(catalog, &[]);
    h.set_lang(lang);
    let root = catalog(lang);
    let p = |k: &str| text_of(&root["help"]["panel"][k]);
    let mut o = String::new();
    for s in screens {
        let x = &root["help"][s.id];
        o.push_str(&format!(
            "### {}\n\n{}\n\n",
            md(&text_of(&x["title"])),
            md(&text_of(&x["purpose"]))
        ));
        for (n, step) in x["steps"].as_array().into_iter().flatten().enumerate() {
            o.push_str(&format!("{}. {}\n", n + 1, md(&text_of(step))));
        }
        o.push_str(&format!(
            "\n| {} | {} | {} | {} | {} |\n| --- | --- | --- | --- | --- |\n",
            md(&p("col_field")),
            md(&p("col_meaning")),
            md(&p("col_required")),
            md(&p("col_input")),
            md(&p("col_validation"))
        ));
        for f in s.fields {
            let e = &x["field"][f.id];
            let label = plain_label(&text_of(&root["ui"][f.label]));
            let v = text_of(&e["validation"]);
            o.push_str(&format!(
                "| **{}** | {} | {} | {} | {} |\n",
                md(&label),
                md(&text_of(&e["meaning"])),
                md(&h.required_text(e)),
                md(&text_of(&e["input"])),
                if v.is_empty() { "-".into() } else { md(&v) }
            ));
        }
        o.push_str(&format!("\n{}:\n\n", md(&p("outputs"))));
        for out in x["outputs"].as_array().into_iter().flatten() {
            o.push_str(&format!("- {}\n", md(&text_of(out))));
        }
        o.push('\n');
    }
    o.push_str(&format!("{}\n", md(&p("read_only"))));
    o
}

/// The generated block of a guide: the text between `<!-- help:begin -->` and `<!-- help:end -->`.
pub const BEGIN: &str = "<!-- help:begin (generated from i18n help data: do not edit by hand) -->";
pub const END: &str = "<!-- help:end -->";

/// `doc` with its generated block replaced by `block`; None when the markers are missing.
pub fn replace_block(doc: &str, block: &str) -> Option<String> {
    let b = doc.find(BEGIN)?;
    let e = doc[b..].find(END)? + b;
    Some(format!("{}{}\n\n{}{}", &doc[..b], BEGIN, block, &doc[e..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_path_converts_verbatim_drive_and_unc_paths() {
        assert_eq!(plain_path(Path::new(r"\\?\C:\x")), Path::new(r"C:\x"));
        assert_eq!(
            plain_path(Path::new(r"\\?\UNC\server\share\x")),
            Path::new(r"\\server\share\x")
        );
    }

    #[test]
    fn plain_path_keeps_other_paths() {
        for path in [
            r"C:\docs\guide.html",
            "/docs/guide.html",
            r"\\?\Volume{abc}\x",
        ] {
            assert_eq!(plain_path(Path::new(path)), Path::new(path));
        }
    }

    #[test]
    fn opens_a_regular_guide_inside_docs() {
        let bundle = tempfile::tempdir().unwrap();
        let docs = bundle.path().join("docs");
        std::fs::create_dir(&docs).unwrap();
        std::fs::write(docs.join("guide.md"), "guide").unwrap();
        let mut help = Help::new(|_| &Value::Null, &[]);
        help.open_guide(Some(bundle.path()), "guide.md", |_| {
            Err(io::Error::other("launcher unavailable"))
        });
        let (event, details) = help.take_events().pop().unwrap();
        assert_eq!(event, "ui_help_guide_opened");
        assert_eq!(details["result"], "launch_failed");
        assert_eq!(details["error"], "launcher unavailable");
        assert_eq!(help.guide_message, Some("guide_launch_failed"));

        let mut opened = None;
        help.open_guide(Some(bundle.path()), "guide.md", |p| {
            opened = Some(p.to_path_buf());
            Ok(())
        });
        let guide = docs.join("guide.md").canonicalize().unwrap();
        assert_eq!(opened, Some(plain_path(&guide)));
        assert_eq!(help.take_events()[0].1["result"], "launch_requested");
        assert_eq!(help.guide_message, None);
    }

    #[test]
    fn hovering_an_enabled_or_disabled_field_shows_its_meaning() {
        fn painted(shape: &egui::Shape, text: &str) -> bool {
            match shape {
                egui::Shape::Text(t) => t.galley.text().contains(text),
                egui::Shape::Vec(v) => v.iter().any(|s| painted(s, text)),
                _ => false,
            }
        }
        static CATALOG: std::sync::LazyLock<Value> = std::sync::LazyLock::new(
            || json!({"help": {"main": {"field": {"go": {"meaning": "Starts the run."}}}}}),
        );
        let help = Help::new(|_| &CATALOG, &[]);
        for accesskit in [false, true] {
            for enabled in [true, false] {
                let ctx = egui::Context::default();
                if accesskit {
                    ctx.enable_accesskit();
                }
                ctx.global_style_mut(|s| s.interaction.tooltip_delay = 0.0);
                let mut target = egui::Pos2::ZERO;
                let mut shown = false;
                for step in 0..6 {
                    let events = if step == 0 {
                        vec![]
                    } else {
                        vec![egui::Event::PointerMoved(target)]
                    };
                    let raw = egui::RawInput {
                        time: Some(f64::from(step)),
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(400.0, 300.0),
                        )),
                        events,
                        ..Default::default()
                    };
                    let mut out = ctx.run_ui(raw, |ui| {
                        let r = ui.add_enabled(enabled, egui::Button::new("Go"));
                        target = help.field_tip(r, "main", "go").rect.center();
                    });
                    out.textures_delta.clear();
                    shown |= out
                        .shapes
                        .iter()
                        .any(|s| painted(&s.shape, "Starts the run."));
                }
                assert!(shown, "accesskit {accesskit}, enabled {enabled}");
            }
        }
    }

    #[test]
    fn explorer_quotes_the_entire_path() {
        for path in [r"C:\a,b\guide.md", r"C:\a b\guía.md", r"C:\été\guide.md"] {
            assert_eq!(
                explorer_arg(Path::new(path)).unwrap(),
                std::ffi::OsString::from(format!("\"{path}\""))
            );
        }
        assert!(explorer_arg(Path::new("bad\"path")).is_err());
    }

    #[test]
    fn refuses_a_guide_resolving_outside_docs() {
        let bundle = tempfile::tempdir().unwrap();
        std::fs::create_dir(bundle.path().join("docs")).unwrap();
        std::fs::write(bundle.path().join("outside.md"), "outside").unwrap();
        let mut help = Help::new(|_| &Value::Null, &[]);
        help.open_guide(Some(bundle.path()), "../outside.md", |_| {
            panic!("opened a guide outside docs");
        });
        assert_eq!(help.guide_message, Some("guide_missing"));
        assert_eq!(help.take_events()[0].1["result"], "refused");
    }

    #[cfg(any(unix, windows))]
    #[test]
    fn refuses_a_redirected_docs_directory() {
        let root = tempfile::tempdir().unwrap();
        let bundle = root.path().join("bundle");
        let outside = root.path().join("outside");
        std::fs::create_dir(&bundle).unwrap();
        std::fs::create_dir(&outside).unwrap();
        std::fs::write(outside.join("guide.md"), "outside").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&outside, bundle.join("docs")).unwrap();
        #[cfg(windows)]
        {
            let result = std::process::Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .arg(bundle.join("docs"))
                .arg(&outside)
                .output()
                .unwrap();
            assert!(result.status.success(), "{result:?}");
        }
        let mut help = Help::new(|_| &Value::Null, &[]);
        help.open_guide(Some(&bundle), "guide.md", |_| {
            panic!("opened a guide through redirected docs");
        });
        assert_eq!(help.take_events()[0].1["result"], "refused");
    }

    #[test]
    fn refuses_a_guide_when_the_executable_path_is_unavailable() {
        let mut help = Help::new(|_| &Value::Null, &[]);
        help.open_guide(None, "guide.md", |_| {
            panic!("opened without an executable path")
        });
        let (action, details) = help.take_events().pop().unwrap();
        assert_eq!(action, "ui_help_guide_opened");
        assert_eq!(details["result"], "refused");
        assert!(details["path"].is_null());
    }

    #[test]
    fn source_fields_ignores_line_and_nested_block_comments() {
        let src = r#"
            // help.field_tip(response, "verify", "line");
            /* help.field_tip(response, "verify", "block");
               /* " */ help.field_tip(response, "verify", "after_nested");
            */
            help.field_tip(response, /* explain screen */ "verify", "live");
        "#;
        assert_eq!(source_fields(src), [("verify".into(), "live".into())]);
    }

    #[test]
    fn source_fields_keeps_strings_with_comment_markers() {
        let literals = r###"
            let quote = '"';
            let url = "https://example.test/\"/*";
            let raw = r"https://example.test/*";
            let raw_with_quotes = r##"https://example.test/"# /*"##;
        "###;
        assert_eq!(without_rust_comments(literals), literals);
        let src =
            format!(r#"{literals} /* remove this */ help.field_tip(response, "verify", "live");"#);
        assert_eq!(source_fields(&src), [("verify".into(), "live".into())]);
    }
}
