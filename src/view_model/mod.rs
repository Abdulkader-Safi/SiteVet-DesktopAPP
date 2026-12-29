//! The state behind the window and everything a click can do to it. Views read this and call
//! its methods. They never change a field themselves.

pub mod export;
pub mod form;
pub mod menu;
pub mod report;
pub mod runs;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::*;
use sitevet::{AuditReport, ReportDiff, RunId};

use crate::model::format::origin_of;
use crate::model::history::{self, Site};
use crate::model::report::{PageFilter, PageSort};
use crate::model::settings::{self, AuditSettings};
use crate::model::update::{self, Update};
use form::{Form, OptionsEditor};
use menu::Menu;
use report::{DetailTab, MetricFilter, Range, SiteFilter};
use runs::{Batch, LiveRun};

#[derive(Clone, Copy, PartialEq)]
pub enum Screen {
    Report,
    /// Shown instead of the form while there is no site in history.
    FirstRun,
    NewAudit,
    Settings,
    Running(usize),
    Batch,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Tab {
    Overview,
    Issues,
    Pages,
    SiteWide,
    Changes,
    History,
}

/// What the confirm dialog will delete from history.
#[derive(Clone)]
pub enum Delete {
    Run { id: RunId, origin: String },
    Site { origin: String },
}

/// Something the view should give the keyboard to.
#[derive(Clone, Copy, PartialEq)]
pub enum Focus {
    App,
    StartUrl,
    /// The safe button of the delete dialog, so Enter never deletes.
    Keep,
}

pub struct ViewModel {
    pub sites: Vec<Site>,
    /// History has been read once.
    pub sites_loaded: bool,
    pub sites_error: Option<String>,
    pub selected: Option<String>,
    pub screen: Screen,
    pub tab: Tab,
    pub sidebar: bool,
    pub focus_next: Option<Focus>,
    pub site_search: Entity<InputState>,
    pub menu: Option<Menu>,
    /// The highlighted line of the open menu.
    pub menu_at: usize,
    /// What was typed into the open menu, to jump to a line.
    menu_typed: String,
    // Issues and Pages. Both tabs share the category.
    pub category: Option<String>,
    pub issue_search: Entity<InputState>,
    pub issue_filter: PageFilter,
    pub issue: Option<String>,
    pub page_search: Entity<InputState>,
    pub page_filter: PageFilter,
    pub page_sort: PageSort,
    pub page: Option<String>,
    pub detail: DetailTab,
    pub metric_filter: MetricFilter,
    pub detail_category: Option<String>,
    pub passed_search: Entity<InputState>,
    pub site_filter: SiteFilter,
    /// "Show more" links that were clicked, by the name each one has.
    pub open: HashSet<String>,
    // Changes and History.
    pub reports: HashMap<RunId, Arc<AuditReport>>,
    pub loading: HashSet<RunId>,
    /// Runs whose stored report could not be read, with the reason.
    pub load_failed: HashMap<RunId, String>,
    pub range: Range,
    pub metric: Option<String>,
    compare: Option<(RunId, RunId)>,
    last_run_clicked: Option<RunId>,
    /// Two runs picked on History to show on Changes, instead of the latest and its baseline.
    pub changes_between: Option<(RunId, RunId)>,
    diffs: RefCell<HashMap<(RunId, RunId), Arc<ReportDiff>>>,
    /// Waiting for the user to confirm a delete.
    pub pending_delete: Option<Delete>,
    pub delete_error: Option<String>,
    // Audits and settings.
    pub form: Form,
    /// The saved defaults every new audit starts from.
    pub defaults: AuditSettings,
    pub defaults_editor: OptionsEditor,
    pub settings_saved: bool,
    pub settings_error: Option<String>,
    pub runs: Vec<LiveRun>,
    pub batch: Option<Batch>,
    /// The running screen shows the activity log instead of the page list.
    pub run_log: bool,
    ticking: bool,
    /// A newer release, until it is dismissed.
    pub update: Option<Update>,
    pub export_status: Option<export::ExportStatus>,
    export_count: usize,
    pub export_hovered: bool,
}

pub(crate) fn input(
    window: &mut Window,
    cx: &mut Context<ViewModel>,
    placeholder: &str,
    value: String,
) -> Entity<InputState> {
    let placeholder = placeholder.to_string();
    let e = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(placeholder)
            .default_value(value)
    });
    cx.subscribe(&e, |this, _, ev: &InputEvent, cx| {
        if matches!(ev, InputEvent::Change) {
            this.settings_saved = false;
        }
        cx.notify();
    })
    .detach();
    e
}

impl ViewModel {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let defaults = settings::load_defaults();
        let form = Form {
            several: false,
            start_url: input(window, cx, "https://", String::new()),
            paste: input(window, cx, "Paste addresses, one per line", String::new()),
            sites: Vec::new(),
            editor: OptionsEditor::new(&defaults, window, cx),
            tried: false,
        };
        let on_enter = |e: &Entity<InputState>,
                        act: fn(&mut Self, &mut Window, &mut Context<Self>),
                        cx: &mut Context<Self>| {
            cx.subscribe_in(e, window, move |this, _, ev: &InputEvent, window, cx| {
                if matches!(ev, InputEvent::PressEnter { .. }) {
                    act(this, window, cx);
                }
            })
            .detach();
        };
        on_enter(&form.start_url, Self::run_from_form, cx);
        on_enter(&form.paste, Self::add_pasted, cx);

        let mut this = Self {
            sites: Vec::new(),
            sites_loaded: false,
            sites_error: None,
            selected: None,
            screen: Screen::Report,
            tab: Tab::Overview,
            sidebar: true,
            focus_next: None,
            site_search: input(window, cx, "Search sites", String::new()),
            menu: None,
            menu_at: 0,
            menu_typed: String::new(),
            category: None,
            issue_search: input(window, cx, "Search issues", String::new()),
            issue_filter: PageFilter::All,
            issue: None,
            page_search: input(window, cx, "Search pages", String::new()),
            page_filter: PageFilter::All,
            page_sort: PageSort::Lowest,
            page: None,
            detail: DetailTab::ToFix,
            metric_filter: MetricFilter::All,
            detail_category: None,
            passed_search: input(window, cx, "Search passed checks", String::new()),
            site_filter: SiteFilter::All,
            open: HashSet::new(),
            reports: HashMap::new(),
            loading: HashSet::new(),
            load_failed: HashMap::new(),
            range: Range::All,
            metric: None,
            compare: None,
            last_run_clicked: None,
            changes_between: None,
            diffs: RefCell::default(),
            pending_delete: None,
            delete_error: None,
            defaults_editor: OptionsEditor::new(&defaults, window, cx),
            form,
            defaults,
            settings_saved: false,
            settings_error: None,
            runs: Vec::new(),
            batch: None,
            run_log: false,
            ticking: false,
            update: None,
            export_status: None,
            export_count: 0,
            export_hovered: false,
        };
        this.reload_sites(cx);
        let check = cx.background_spawn(async { update::check() });
        cx.spawn(async move |this, cx| {
            if let Some(update) = check.await {
                let _ = this.update(cx, |vm, cx| {
                    vm.update = Some(update);
                    cx.notify();
                });
            }
        })
        .detach();
        this
    }

    pub fn reload_sites(&mut self, cx: &mut Context<Self>) {
        let task = cx.background_spawn(async { history::load_sites() });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |vm, cx| {
                vm.sites_read(result, cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn sites_read(&mut self, result: Result<Vec<Site>, String>, cx: &mut Context<Self>) {
        let first = !std::mem::replace(&mut self.sites_loaded, true);
        match result {
            Ok(sites) => {
                self.sites = sites;
                self.sites_error = None;
                for s in &self.sites {
                    self.reports.insert(s.latest_run().id, s.latest.clone());
                }
            }
            Err(e) => self.sites_error = Some(e),
        }
        // Only on a fresh start: never pull anyone off a screen they moved to.
        if first && self.screen == Screen::Report {
            match self.sites.first().map(|s| s.origin.clone()) {
                Some(origin) => self.open_site(&origin, cx),
                None if self.sites_error.is_none() => {
                    self.screen = Screen::FirstRun;
                    self.focus_next = Some(Focus::StartUrl);
                }
                None => self.screen = Screen::NewAudit,
            }
        }
    }

    pub fn site(&self) -> Option<&Site> {
        let origin = self.selected.as_deref()?;
        self.sites.iter().find(|s| s.origin == origin)
    }

    pub fn open_site(&mut self, origin: &str, cx: &mut Context<Self>) {
        if self.selected.as_deref() != Some(origin) {
            self.category = None;
            self.issue = None;
            self.page = None;
            self.detail = DetailTab::ToFix;
            self.detail_category = None;
            self.compare = None;
            self.last_run_clicked = None;
            self.changes_between = None;
            self.metric = None;
            self.open.clear();
        }
        self.selected = Some(origin.to_string());
        self.screen = Screen::Report;
        self.menu = None;
        // A partial run names the last full one, which takes the older reports to find.
        let partial = self.site().is_some_and(|s| Self::is_partial(&s.latest));
        if partial || matches!(self.tab, Tab::History | Tab::Changes) {
            self.load_history(cx);
        }
        cx.notify();
    }

    /// Loads every stored report of the selected site, for the history chart and compare.
    pub fn load_history(&mut self, cx: &mut Context<Self>) {
        let Some(site) = self.site() else { return };
        let missing: Vec<RunId> = site
            .runs
            .iter()
            .map(|r| r.id)
            .filter(|id| {
                !self.reports.contains_key(id)
                    && !self.loading.contains(id)
                    && !self.load_failed.contains_key(id)
            })
            .collect();
        if missing.is_empty() {
            return;
        }
        self.loading.extend(missing.iter().copied());
        let task = cx.background_spawn(async move {
            missing
                .into_iter()
                .map(|id| (id, history::load_report(id)))
                .collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let loaded = task.await;
            let _ = this.update(cx, |vm, cx| {
                for (id, result) in loaded {
                    vm.loading.remove(&id);
                    match result {
                        Ok(r) => {
                            vm.reports.insert(id, Arc::new(r));
                        }
                        Err(e) => {
                            vm.load_failed.insert(id, e);
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn set_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.tab = tab;
        self.menu = None;
        if tab == Tab::History {
            // Runs that failed to load get another try each time History opens.
            self.load_failed.clear();
        }
        // Changes needs the baseline's report too, to say when it covered other categories.
        if matches!(tab, Tab::History | Tab::Changes) {
            self.load_history(cx);
        }
        if tab != Tab::Changes {
            self.changes_between = None;
        }
        cx.notify();
    }

    /// The active run for a site (by origin), if any.
    pub fn run_for(&self, origin: &str) -> Option<usize> {
        self.runs
            .iter()
            .rposition(|r| r.active() && origin_of(&r.url) == origin)
    }

    /// The history site a URL belongs to.
    pub fn site_for(&self, url: &str) -> Option<&Site> {
        let origin = origin_of(url);
        self.sites.iter().find(|s| s.origin == origin)
    }

    pub fn go(&mut self, screen: Screen, cx: &mut Context<Self>) {
        self.screen = screen;
        self.menu = None;
        cx.notify();
    }

    /// Flips a "Show more" link by its name.
    pub fn toggle_open(&mut self, name: &str, cx: &mut Context<Self>) {
        if !self.open.remove(name) {
            self.open.insert(name.to_string());
        }
        cx.notify();
    }

    /// "Run again": the latest run's categories on the site's start URL, with the saved
    /// defaults for everything else.
    pub fn rerun(&mut self, cx: &mut Context<Self>) {
        let Some(last) = self.site().map(|s| s.latest.clone()) else {
            return;
        };
        let settings = self.defaults.with_categories_of(&last.options);
        self.start_one(last.start_url.clone(), settings, cx);
    }

    /// The same site with every category.
    pub fn run_everything(&mut self, cx: &mut Context<Self>) {
        let Some(last) = self.site().map(|s| s.latest.clone()) else {
            return;
        };
        let settings = self.defaults.with_categories_of(&Default::default());
        self.start_one(last.start_url.clone(), settings, cx);
    }

    // ---- Deleting from history ----

    pub fn ask_delete(&mut self, what: Delete, cx: &mut Context<Self>) {
        self.delete_error = None;
        self.pending_delete = Some(what);
        self.focus_next = Some(Focus::Keep);
        cx.notify();
    }

    pub fn close_delete(&mut self, cx: &mut Context<Self>) {
        self.pending_delete = None;
        self.focus_next = Some(Focus::App);
        cx.notify();
    }

    /// The runs a pending delete covers.
    pub fn delete_ids(&self, what: &Delete) -> Vec<RunId> {
        match what {
            Delete::Run { id, .. } => vec![*id],
            Delete::Site { origin } => self
                .sites
                .iter()
                .find(|s| &s.origin == origin)
                .map(|s| s.runs.iter().map(|r| r.id).collect())
                .unwrap_or_default(),
        }
    }

    pub fn confirm_delete(&mut self, cx: &mut Context<Self>) {
        let Some(what) = self.pending_delete.clone() else {
            return;
        };
        let ids = self.delete_ids(&what);
        let task = cx.background_spawn({
            let ids = ids.clone();
            async move { history::delete_runs(&ids) }
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |vm, cx| match result {
                Ok(_) => {
                    vm.close_delete(cx);
                    vm.forget_runs(&ids, &what);
                    vm.reload_sites(cx);
                }
                Err(e) => {
                    vm.delete_error = Some(e);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Drops everything kept about deleted runs, and leaves a deleted site's screen.
    fn forget_runs(&mut self, ids: &[RunId], what: &Delete) {
        for id in ids {
            self.reports.remove(id);
            self.load_failed.remove(id);
        }
        self.compare = None;
        self.last_run_clicked = None;
        self.changes_between = None;
        self.diffs.borrow_mut().clear();
        let site_gone = match what {
            Delete::Site { origin } => Some(origin.clone()),
            // The last run of a site takes the site with it.
            Delete::Run { origin, .. } => self
                .sites
                .iter()
                .find(|s| &s.origin == origin)
                .filter(|s| s.runs.iter().all(|r| ids.contains(&r.id)))
                .map(|s| s.origin.clone()),
        };
        if let Some(origin) = site_gone {
            self.sites.retain(|s| s.origin != origin);
            if self.selected.as_deref() == Some(origin.as_str()) {
                self.selected = self.sites.first().map(|s| s.origin.clone());
                self.issue = None;
                self.page = None;
                self.category = None;
                if self.screen == Screen::Report {
                    self.tab = Tab::Overview;
                }
            }
            if self.sites.is_empty() && self.screen == Screen::Report {
                self.screen = Screen::FirstRun;
            }
        }
    }
}
