//! The audit options form. New audit and the defaults in Settings each own one.

use std::collections::BTreeSet;

use gpui_kit::component::input::InputState;
use gpui_kit::*;
use sitevet::Options;

use super::{Focus, Screen, ViewModel, input};
use crate::model::format::{count, site_url};
use crate::model::settings::{self, AuditSettings};

/// Which editor a control belongs to.
#[derive(Clone, Copy, PartialEq)]
pub enum Which {
    Form,
    Defaults,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Section {
    Limits,
    Crawling,
    Chrome,
}

/// A text field mapped onto one setting.
pub struct FieldSpec {
    pub label: &'static str,
    pub hint: &'static str,
    pub placeholder: &'static str,
    pub section: Section,
    get: fn(&AuditSettings) -> String,
    apply: fn(&mut AuditSettings, &str) -> Result<(), String>,
}

const WHOLE_NUMBER: &str = "Use a whole number, like 100.";

fn num<T: std::str::FromStr + PartialOrd>(typed: &str, min: T) -> Result<T, String> {
    match typed.trim().parse() {
        Ok(n) if n >= min => Ok(n),
        Ok(_) => Err("Use 1 or more.".into()),
        Err(_) => Err(WHOLE_NUMBER.into()),
    }
}

fn opt_str(s: &str) -> Option<String> {
    let s = s.trim();
    (!s.is_empty()).then(|| s.to_string())
}

/// `max_pages` has a cap in the engine, so its own check says what the range is.
fn max_pages(s: &mut AuditSettings, typed: &str) -> Result<(), String> {
    s.options.max_pages = num(typed, 1)?;
    let mut only_this = Options::default();
    only_this.max_pages = s.options.max_pages;
    only_this
        .validate()
        .map_err(|_| "That is more than sitevet allows.".to_string())
}

pub const SITES_AT_A_TIME: usize = 3;

pub const FIELDS: [FieldSpec; 12] = [
    FieldSpec {
        label: "Max pages",
        hint: "Stops after this many.",
        placeholder: "",
        section: Section::Limits,
        get: |s| s.options.max_pages.to_string(),
        apply: max_pages,
    },
    FieldSpec {
        label: "Max depth",
        hint: "Clicks from the start page.",
        placeholder: "",
        section: Section::Limits,
        get: |s| s.options.max_depth.to_string(),
        apply: |s, v| {
            s.options.max_depth = num(v, 0)?;
            Ok(())
        },
    },
    FieldSpec {
        label: "Requests at a time",
        hint: "Lower it for slow servers.",
        placeholder: "",
        section: Section::Limits,
        get: |s| s.options.concurrency.to_string(),
        apply: |s, v| {
            s.options.concurrency = num(v, 1)?;
            Ok(())
        },
    },
    FieldSpec {
        label: "Sites at a time",
        hint: "The rest wait.",
        placeholder: "",
        section: Section::Limits,
        get: |s| s.sites_at_a_time.to_string(),
        apply: |s, v| {
            s.sites_at_a_time = num(v, 1)?;
            Ok(())
        },
    },
    FieldSpec {
        label: "Wait between requests, ms",
        hint: "0 means no wait.",
        placeholder: "",
        section: Section::Crawling,
        get: |s| s.options.delay_ms.to_string(),
        apply: |s, v| {
            s.options.delay_ms = num(v, 0)?;
            Ok(())
        },
    },
    FieldSpec {
        label: "Give up on a page after, ms",
        hint: "",
        placeholder: "",
        section: Section::Crawling,
        get: |s| s.options.timeout_ms.to_string(),
        apply: |s, v| {
            s.options.timeout_ms = num(v, 1)?;
            Ok(())
        },
    },
    FieldSpec {
        label: "User agent",
        hint: "",
        placeholder: "sitevet default",
        section: Section::Crawling,
        get: |s| s.options.user_agent.clone().unwrap_or_default(),
        apply: |s, v| {
            s.options.user_agent = opt_str(v);
            Ok(())
        },
    },
    FieldSpec {
        label: "Warn when a page is deeper than",
        hint: "Clicks from the start page.",
        placeholder: "",
        section: Section::Crawling,
        get: |s| s.options.click_depth_warn.to_string(),
        apply: |s, v| {
            s.options.click_depth_warn = num(v, 0)?;
            Ok(())
        },
    },
    FieldSpec {
        label: "Slow resource, ms",
        hint: "Requests slower than this are listed.",
        placeholder: "",
        section: Section::Chrome,
        get: |s| s.options.slow_resource_ms.to_string(),
        apply: |s, v| {
            s.options.slow_resource_ms = num(v, 0)?;
            Ok(())
        },
    },
    FieldSpec {
        label: "Chrome location",
        hint: "",
        placeholder: "Found automatically",
        section: Section::Chrome,
        get: |s| {
            let path = s.options.chrome_path.as_ref();
            path.map(|p| p.display().to_string()).unwrap_or_default()
        },
        apply: |s, v| {
            s.options.chrome_path = opt_str(v).map(Into::into);
            Ok(())
        },
    },
    FieldSpec {
        label: "PageSpeed key",
        hint: "Used when Chrome is off.",
        placeholder: "Not set",
        section: Section::Chrome,
        get: |s| s.options.psi_key.clone().unwrap_or_default(),
        apply: |s, v| {
            s.options.psi_key = opt_str(v);
            Ok(())
        },
    },
    FieldSpec {
        label: "PageSpeed pages",
        hint: "Checks this many pages at most.",
        placeholder: "",
        section: Section::Chrome,
        get: |s| s.options.psi_max_pages.to_string(),
        apply: |s, v| {
            s.options.psi_max_pages = num(v, 0)?;
            Ok(())
        },
    },
];

/// A switch mapped onto one setting.
pub struct ToggleSpec {
    pub id: &'static str,
    pub title: &'static str,
    pub advanced: bool,
    pub get: fn(&AuditSettings) -> bool,
    flip: fn(&mut AuditSettings),
}

pub const TOGGLES: [ToggleSpec; 7] = [
    ToggleSpec {
        id: "browser",
        title: "Rendered checks in Chrome",
        advanced: false,
        get: |s| s.options.browser,
        flip: |s| {
            let o = &mut s.options;
            o.browser = !o.browser;
            if !o.browser {
                o.render_crawl = false;
                o.screenshots = false;
            }
        },
    },
    ToggleSpec {
        id: "robots",
        title: "Obey robots.txt",
        advanced: false,
        get: |s| !s.options.ignore_robots,
        flip: |s| s.options.ignore_robots ^= true,
    },
    ToggleSpec {
        id: "external",
        title: "Check external links",
        advanced: false,
        get: |s| s.check_external_links,
        flip: |s| s.check_external_links ^= true,
    },
    ToggleSpec {
        id: "compare",
        title: "Compare with the last run",
        advanced: false,
        get: |s| s.compare_with_last,
        flip: |s| s.compare_with_last ^= true,
    },
    ToggleSpec {
        id: "sitemap",
        title: "Seed from the sitemap",
        advanced: true,
        get: |s| s.options.crawl_sitemap,
        flip: |s| s.options.crawl_sitemap ^= true,
    },
    ToggleSpec {
        id: "render-crawl",
        title: "Find links after scripts run",
        advanced: true,
        get: |s| s.options.render_crawl,
        flip: |s| {
            let o = &mut s.options;
            o.render_crawl = !o.render_crawl;
            o.browser |= o.render_crawl;
        },
    },
    ToggleSpec {
        id: "screenshots",
        title: "Screenshots",
        advanced: true,
        get: |s| s.options.screenshots,
        flip: |s| {
            let o = &mut s.options;
            o.screenshots = !o.screenshots;
            o.browser |= o.screenshots;
        },
    },
];

/// Settings behind "Advanced options".
pub fn advanced_count() -> usize {
    TOGGLES.iter().filter(|t| t.advanced).count()
        + FIELDS
            .iter()
            .filter(|f| f.section != Section::Limits)
            .count()
}

/// The categories that matter to AI search and agents.
pub const AI_SEARCH: [&str; 8] = [
    "core-seo",
    "crawlability",
    "structured-data",
    "content",
    "eeat",
    "accessibility",
    "answer-engine",
    "agentic-browsing",
];

/// The three cards under "What to check".
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Picks {
    Everything,
    AiSearch,
    Own,
}

fn picks_of(o: &Options) -> Picks {
    let ai = settings::only_for(&AI_SEARCH.into_iter().collect());
    match &o.only {
        only if only.is_empty() => Picks::Everything,
        only if *only == ai => Picks::AiSearch,
        _ => Picks::Own,
    }
}

pub struct OptionsEditor {
    /// One per entry in `FIELDS`.
    pub inputs: Vec<Entity<InputState>>,
    /// The switches and categories. `read` puts the text fields into a copy.
    pub settings: AuditSettings,
    pub picks: Picks,
    pub show_all: bool,
}

impl OptionsEditor {
    pub fn new(s: &AuditSettings, window: &mut Window, cx: &mut Context<ViewModel>) -> Self {
        Self {
            inputs: FIELDS
                .iter()
                .map(|f| input(window, cx, f.placeholder, (f.get)(s)))
                .collect(),
            settings: s.clone(),
            picks: picks_of(&s.options),
            show_all: false,
        }
    }

    /// Puts `s` into every field and switch.
    pub fn load(&mut self, s: &AuditSettings, window: &mut Window, cx: &mut App) {
        for (f, e) in FIELDS.iter().zip(&self.inputs) {
            e.update(cx, |state, cx| state.set_value((f.get)(s), window, cx));
        }
        self.settings = s.clone();
        self.picks = picks_of(&s.options);
    }

    /// The settings as typed, and what is wrong with each field that does not read. Wrong
    /// fields keep the value the editor was loaded with.
    pub fn read(&self, cx: &App) -> (AuditSettings, Vec<(usize, String)>) {
        let mut s = self.settings.clone();
        let mut wrong = Vec::new();
        for (i, (f, e)) in FIELDS.iter().zip(&self.inputs).enumerate() {
            if let Err(why) = (f.apply)(&mut s, &e.read(cx).value()) {
                wrong.push((i, why));
            }
        }
        s.options.browser |= settings::needs_chrome(&s.options);
        (s, wrong)
    }

    /// "Pick categories" is on with nothing picked.
    pub fn nothing_picked(&self) -> bool {
        self.picks == Picks::Own && self.settings.options.only.is_empty()
    }

    /// How many advanced text fields differ from `base`.
    pub fn changed_fields(&self, base: &AuditSettings, cx: &App) -> usize {
        FIELDS
            .iter()
            .zip(&self.inputs)
            .filter(|(f, e)| {
                f.section != Section::Limits && e.read(cx).value().trim() != (f.get)(base)
            })
            .count()
    }

    /// Each setting that differs from `base`, as "Sites at a time: 2 to 1".
    pub fn changes(&self, base: &AuditSettings, cx: &App) -> Vec<String> {
        let (now, wrong) = self.read(cx);
        let mut out = Vec::new();
        for (i, f) in FIELDS.iter().enumerate() {
            let (a, b) = ((f.get)(base), (f.get)(&now));
            if wrong.iter().any(|(w, _)| *w == i) {
                out.push(format!("{}: not saved yet", f.label));
            } else if a != b {
                let or_unset = |v: String| if v.is_empty() { "not set".into() } else { v };
                out.push(format!("{}: {} to {}", f.label, or_unset(a), or_unset(b)));
            }
        }
        for t in &TOGGLES {
            let (a, b) = ((t.get)(base), (t.get)(&now));
            if a != b {
                let word = |on| if on { "on" } else { "off" };
                out.push(format!("{}: {} to {}", t.title, word(a), word(b)));
            }
        }
        if base.options.only != now.options.only {
            let name = |o: &Options| match o.only.len() {
                0 => "all".to_string(),
                n => n.to_string(),
            };
            out.push(format!(
                "Categories: {} to {}",
                name(&base.options),
                name(&now.options)
            ));
        }
        out
    }
}

pub struct Form {
    pub several: bool,
    pub start_url: Entity<InputState>,
    pub paste: Entity<InputState>,
    pub sites: Vec<String>,
    /// Starts from the saved defaults. Edits here apply to the next audit only.
    pub editor: OptionsEditor,
    /// Run was pressed with something wrong, so an empty address is now marked too.
    pub tried: bool,
}

/// What stands between the form and a run.
pub struct FormCheck {
    pub settings: AuditSettings,
    pub fields: Vec<(usize, String)>,
    pub address: Option<&'static str>,
    pub problems: usize,
}

impl ViewModel {
    pub fn editor(&self, which: Which) -> &OptionsEditor {
        match which {
            Which::Form => &self.form.editor,
            Which::Defaults => &self.defaults_editor,
        }
    }

    pub fn editor_mut(&mut self, which: Which) -> &mut OptionsEditor {
        match which {
            Which::Form => &mut self.form.editor,
            Which::Defaults => &mut self.defaults_editor,
        }
    }

    pub fn flip(&mut self, which: Which, toggle: usize, cx: &mut Context<Self>) {
        // Accessibility cannot run without Chrome, so that switch stays on with it.
        let (now, _) = self.editor(which).read(cx);
        if TOGGLES[toggle].id == "browser" && settings::needs_chrome(&now.options) {
            return;
        }
        (TOGGLES[toggle].flip)(&mut self.editor_mut(which).settings);
        self.settings_saved = false;
        cx.notify();
    }

    pub fn pick(&mut self, which: Which, picks: Picks, cx: &mut Context<Self>) {
        let ed = self.editor_mut(which);
        let only = match picks {
            Picks::Everything => Vec::new(),
            Picks::AiSearch => settings::only_for(&AI_SEARCH.into_iter().collect()),
            // Keep what is there, so picking starts from the AI search list if that was on.
            Picks::Own => ed.settings.options.only.clone(),
        };
        ed.settings.options.only = only;
        ed.picks = picks;
        self.settings_saved = false;
        cx.notify();
    }

    pub fn clear_picks(&mut self, which: Which, cx: &mut Context<Self>) {
        self.editor_mut(which).settings.options.only.clear();
        self.pick(which, Picks::Own, cx);
    }

    pub fn pick_category(&mut self, which: Which, id: &'static str, cx: &mut Context<Self>) {
        let ed = self.editor_mut(which);
        let only = std::mem::take(&mut ed.settings.options.only);
        let mut picked: BTreeSet<&str> = only.iter().map(String::as_str).collect();
        if !picked.remove(id) {
            picked.insert(id);
        }
        let everything = picked.len() == sitevet::categories().len();
        ed.settings.options.only = settings::only_for(&picked);
        ed.picks = if everything {
            Picks::Everything
        } else {
            Picks::Own
        };
        self.settings_saved = false;
        cx.notify();
    }

    // ---- New audit ----

    pub fn new_audit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.screen = Screen::NewAudit;
        self.form.tried = false;
        if !self.form.several && self.form.start_url.read(cx).value().is_empty() {
            let url = self
                .site()
                .map(|s| s.latest.start_url.clone())
                .unwrap_or_default();
            self.form
                .start_url
                .update(cx, |s, cx| s.set_value(url, window, cx));
        }
        self.focus_next = Some(Focus::StartUrl);
        cx.notify();
    }

    pub fn add_pasted(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.form.paste.read(cx).value().to_string();
        // What is no address stays in the field to be fixed.
        let mut left = Vec::new();
        for typed in text
            .split([' ', ',', '\n', '\r', '\t'])
            .filter(|t| !t.is_empty())
        {
            match site_url(typed) {
                Some(url) if self.form.sites.contains(&url) => {}
                Some(url) => self.form.sites.push(url),
                None => left.push(typed),
            }
        }
        self.form
            .paste
            .update(cx, |s, cx| s.set_value(left.join(" "), window, cx));
        cx.notify();
    }

    /// Puts the saved defaults back into the new audit form.
    pub fn reset_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let defaults = self.defaults.clone();
        self.form.editor.load(&defaults, window, cx);
        self.form.tried = false;
        cx.notify();
    }

    pub fn check_form(&self, cx: &App) -> FormCheck {
        let (settings, mut fields) = self.form.editor.read(cx);
        // A value you cannot see never blocks a one-site audit.
        if !self.form.several {
            fields.retain(|(i, _)| *i != SITES_AT_A_TIME);
        }
        let address = if self.form.several {
            self.form
                .sites
                .is_empty()
                .then_some("Add at least one website address.")
        } else {
            site_url(&self.form.start_url.read(cx).value())
                .is_none()
                .then(|| {
                    if self.form.start_url.read(cx).value().contains('@') {
                        "Leave the user name and password out. Addresses are saved in reports."
                    } else {
                        "Enter a website address, like https://example.com."
                    }
                })
        };
        let problems = fields.len()
            + usize::from(address.is_some())
            + usize::from(self.form.editor.nothing_picked());
        FormCheck {
            settings,
            fields,
            address,
            problems,
        }
    }

    pub fn run_from_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let check = self.check_form(cx);
        if check.problems > 0 {
            self.form.tried = true;
            // Every field with a problem has to be on screen.
            self.form.editor.show_all |= check
                .fields
                .iter()
                .any(|(i, _)| FIELDS[*i].section != Section::Limits);
            cx.notify();
            return;
        }
        if self.form.several {
            let urls = std::mem::take(&mut self.form.sites);
            self.start_batch(urls, check.settings, cx);
        } else if let Some(url) = site_url(&self.form.start_url.read(cx).value()) {
            self.start_one(url, check.settings, cx);
            self.form
                .start_url
                .update(cx, |s, cx| s.set_value("", window, cx));
        }
        // Values changed for this audit do not carry over to the next one.
        self.reset_form(window, cx);
    }

    // ---- Settings ----

    pub fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Show what is saved, not edits left from an earlier visit.
        let defaults = self.defaults.clone();
        self.defaults_editor.load(&defaults, window, cx);
        self.settings_saved = false;
        self.settings_error = None;
        self.screen = Screen::Settings;
        cx.notify();
    }

    pub fn save_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (s, wrong) = self.defaults_editor.read(cx);
        if !wrong.is_empty() || self.defaults_editor.nothing_picked() {
            return;
        }
        match settings::save_defaults(&s) {
            Ok(()) => {
                // The form follows unless it holds values changed for one audit.
                let form_changed = !self.form.editor.changes(&self.defaults, cx).is_empty();
                self.defaults = s;
                if !form_changed {
                    self.reset_form(window, cx);
                }
                self.settings_error = None;
                self.settings_saved = true;
            }
            Err(e) => self.settings_error = Some(e),
        }
        cx.notify();
    }

    /// Fills the defaults editor with sitevet's own defaults. Nothing is saved until Save.
    pub fn sdk_defaults(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.defaults_editor
            .load(&AuditSettings::default(), window, cx);
        self.settings_saved = false;
        self.settings_error = None;
        cx.notify();
    }
}

/// "Fix 2 fields to run this audit."
pub fn problems_line(problems: usize, sites: usize) -> String {
    let what = if sites > 1 {
        "these audits"
    } else {
        "this audit"
    };
    format!("Fix {} to run {what}.", count(problems, "field"))
}
