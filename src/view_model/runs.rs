//! Audits started from this window: what the engine reports, kept for the running screens.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{AppContext as _, Context};
use sitevet::{AuditEvent, AuditHandle, AuditReport, RunId, Status};

use super::{Screen, Tab, ViewModel};
use crate::model::format::{duration_label, origin_of, path_of, thousands, time};
use crate::model::history;
use crate::model::report::{Counts, page_counts, totals};
use crate::model::settings::{AuditSettings, coverage, partial_label};

#[derive(Clone, PartialEq)]
pub enum RunStatus {
    Queued,
    Running,
    Saving,
    Done,
    Failed(String),
    Cancelled,
}

/// The four steps on the running screen.
#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
pub enum Stage {
    Find,
    Render,
    Check,
    Save,
}

/// Silence longer than this gets a notice.
const QUIET_WARN_MS: u64 = 30_000;

/// One line of a run's activity log.
pub struct LogLine {
    /// "14:53:07"
    pub at: String,
    pub level: LogLevel,
    pub text: String,
}

#[derive(Clone, Copy, PartialEq)]
pub enum LogLevel {
    Info,
    Warn,
    Fail,
}

/// A page as the crawl fetched it.
pub struct Fetched {
    pub url: String,
    /// 0 when the request itself failed.
    pub status: u16,
    pub ms: u64,
}

/// Lines kept per run; older ones are dropped so a 10,000-page audit stays small.
const LOG_CAP: usize = 2000;

pub struct LiveRun {
    pub url: String,
    pub settings: AuditSettings,
    pub status: RunStatus,
    pub handle: Option<AuditHandle>,
    pub started: Option<Instant>,
    pub started_clock: String,
    pub elapsed_ms: u64,
    pub max_pages: u32,
    pub fetched: Vec<Fetched>,
    /// When the engine last sent anything, to tell a slow step from a stuck one.
    pub last_event: Option<Instant>,
    pub log: Vec<LogLine>,
    /// How long the crawl took, once it is over.
    pub crawl_ms: Option<u64>,
    /// Pages with some checks done, newest last, and not finished yet.
    pub checking: Vec<String>,
    /// Pages whose request failed or answered 4xx or 5xx.
    pub failed_fetches: u32,
    /// Chrome render progress between the crawl and the checks: (done, total).
    pub rendered: Option<(u32, u32)>,
    pub render_ms: Option<u64>,
    /// When the first check finished, in milliseconds since the start.
    pub checks_from: Option<u64>,
    /// Failures and warnings so far on the pages being checked.
    open: HashMap<String, Counts>,
    /// Newest last: (url, score, what was found).
    pub completed: Vec<(String, u8, Counts)>,
    pub pages_total: Option<u32>,
    pub checks_done: u32,
    pub checks_total: u32,
    pub pass: u32,
    pub warn: u32,
    pub fail: u32,
    pub report: Option<Arc<AuditReport>>,
    /// The site's run count before this run, when it has history, and the last score if that
    /// run covered the same categories.
    pub prev: Option<(usize, Option<u8>)>,
}

impl LiveRun {
    pub fn active(&self) -> bool {
        matches!(
            self.status,
            RunStatus::Queued | RunStatus::Running | RunStatus::Saving
        )
    }

    pub fn elapsed(&self) -> u64 {
        match (self.started, &self.status) {
            (Some(t), RunStatus::Running | RunStatus::Saving) => t.elapsed().as_millis() as u64,
            _ => self.elapsed_ms,
        }
    }

    /// Pages done out of the expected total: the crawl's count once known, else the cap.
    pub fn pages(&self) -> (u32, u32) {
        match (self.pages_total, self.rendered) {
            (Some(total), _) => (self.completed.len() as u32, total),
            (None, Some(rendered)) => rendered,
            _ => (self.fetched.len() as u32, self.max_pages),
        }
    }

    pub fn fraction(&self) -> f32 {
        match self.status {
            RunStatus::Done | RunStatus::Saving => 1.,
            RunStatus::Queued => 0.,
            _ if self.checks_total > 0 => self.checks_done as f32 / self.checks_total as f32,
            // ponytail: during the crawl the total is unknown; pages fetched against the cap
            // is the best guess and jumps once the crawl completes.
            _ => {
                let (done, total) = self.pages();
                done as f32 / total.max(1) as f32
            }
        }
    }

    pub fn log(&mut self, level: LogLevel, text: impl Into<String>) {
        if self.log.len() >= LOG_CAP {
            self.log.drain(..LOG_CAP / 10);
        }
        self.log.push(LogLine {
            at: time::clock_ago(0),
            level,
            text: text.into(),
        });
    }

    /// How long the engine has been silent, while it is running.
    pub fn quiet_ms(&self) -> Option<u64> {
        match self.status {
            RunStatus::Running => self
                .last_event
                .or(self.started)
                .map(|t| t.elapsed().as_millis() as u64),
            _ => None,
        }
    }

    /// The log as plain text, for the clipboard.
    pub fn log_text(&self) -> String {
        let mut out = format!("SiteVet {}, {}\n", env!("CARGO_PKG_VERSION"), self.url);
        for l in &self.log {
            let tag = match l.level {
                LogLevel::Info => "     ",
                LogLevel::Warn => "WARN ",
                LogLevel::Fail => "FAIL ",
            };
            out.push_str(&format!("{} {tag}{}\n", l.at, l.text));
        }
        out
    }

    /// Takes the counts from the finished report, which also has the findings that no progress
    /// event carries, so this screen and the report agree.
    fn settle(&mut self, report: &AuditReport) {
        (self.pass, self.warn, self.fail) = totals(report);
        self.checks_total = self.pass + self.warn + self.fail;
        self.checks_done = self.checks_total;
        for (url, score, found) in &mut self.completed {
            if let Some(page) = report.pages.iter().find(|p| p.url == *url) {
                *score = page.score;
                *found = page_counts(page, None);
            }
        }
    }

    pub fn stage(&self) -> Stage {
        match (&self.status, self.pages_total, self.rendered) {
            (RunStatus::Saving | RunStatus::Done, ..) => Stage::Save,
            (_, Some(_), _) => Stage::Check,
            (_, None, Some(_)) => Stage::Render,
            _ => Stage::Find,
        }
    }

    /// Silent for long enough that the screen says so.
    pub fn quiet(&self) -> bool {
        self.quiet_ms().is_some_and(|ms| ms >= QUIET_WARN_MS)
    }

    /// A slow page, a slow server and a stuck run look the same from here, so this names the
    /// step the run is on.
    pub fn quiet_hint(&self) -> String {
        match (self.stage(), self.rendered, self.fetched.last()) {
            (Stage::Render, Some((done, total)), _) => format!(
                "Chrome is rendering page {} of {total}. A slow page can take up to a minute.",
                (done + 1).min(total)
            ),
            (Stage::Find, _, Some(f)) => format!(
                "The last page to answer was {}. A slow server can hold the rest up.",
                path_of(&f.url)
            ),
            (Stage::Find, ..) => "Waiting for the start page, robots.txt and the sitemap.".into(),
            _ => "Checking links. Sites with many links to other sites take longer.".into(),
        }
    }

    pub fn run_number(&self) -> usize {
        self.prev.map_or(1, |(n, _)| n + 1)
    }
}

pub struct Batch {
    pub runs: Vec<usize>,
    pub parallel: usize,
    pub started: Instant,
    pub started_clock: String,
}

impl ViewModel {
    /// How long the batch has taken: up to now, or to the end of its last run.
    pub fn batch_ms(&self) -> u64 {
        let Some(b) = &self.batch else { return 0 };
        let runs = || b.runs.iter().map(|&i| &self.runs[i]);
        if runs().any(LiveRun::active) {
            return b.started.elapsed().as_millis() as u64;
        }
        runs()
            .filter_map(|r| {
                let wait = r.started?.saturating_duration_since(b.started);
                Some(wait.as_millis() as u64 + r.elapsed_ms)
            })
            .max()
            .unwrap_or(0)
    }

    fn in_batch(&self, idx: usize) -> bool {
        self.batch.as_ref().is_some_and(|b| b.runs.contains(&idx))
    }

    fn new_run(&self, url: String, settings: AuditSettings) -> LiveRun {
        let picks = coverage(&settings.options);
        let prev = self.site_for(&url).map(|s| {
            let same = coverage(&s.latest.options) == picks;
            (s.runs.len(), same.then_some(s.latest.score))
        });
        LiveRun {
            max_pages: settings.options.max_pages,
            url,
            settings,
            status: RunStatus::Queued,
            handle: None,
            started: None,
            started_clock: String::new(),
            elapsed_ms: 0,
            fetched: Vec::new(),
            last_event: None,
            log: Vec::new(),
            crawl_ms: None,
            checking: Vec::new(),
            failed_fetches: 0,
            rendered: None,
            render_ms: None,
            checks_from: None,
            open: HashMap::new(),
            completed: Vec::new(),
            pages_total: None,
            checks_done: 0,
            checks_total: 0,
            pass: 0,
            warn: 0,
            fail: 0,
            report: None,
            prev,
        }
    }

    pub fn start_one(&mut self, url: String, settings: AuditSettings, cx: &mut Context<Self>) {
        let idx = self.runs.len();
        self.runs.push(self.new_run(url, settings));
        self.start_run(idx, cx);
        self.screen = Screen::Running(idx);
        cx.notify();
    }

    pub fn start_batch(
        &mut self,
        urls: Vec<String>,
        settings: AuditSettings,
        cx: &mut Context<Self>,
    ) {
        let parallel = settings.sites_at_a_time;
        let first = self.runs.len();
        for url in urls {
            let run = self.new_run(url, settings.clone());
            self.runs.push(run);
        }
        let new: Vec<usize> = (first..self.runs.len()).collect();
        match &mut self.batch {
            // Sites still queued in the earlier batch would otherwise never start.
            Some(b) if b.runs.iter().any(|&i| self.runs[i].active()) => {
                b.runs.extend(new);
                b.parallel = parallel;
            }
            _ => {
                self.batch = Some(Batch {
                    runs: new,
                    parallel,
                    started: Instant::now(),
                    started_clock: time::now_clock(),
                })
            }
        }
        self.screen = Screen::Batch;
        self.pump_batch(cx);
    }

    /// Starts queued batch runs until `parallel` are in flight.
    fn pump_batch(&mut self, cx: &mut Context<Self>) {
        let Some(batch) = &self.batch else { return };
        let running = batch
            .runs
            .iter()
            .filter(|&&i| matches!(self.runs[i].status, RunStatus::Running))
            .count();
        let next: Vec<usize> = batch
            .runs
            .iter()
            .copied()
            .filter(|&i| self.runs[i].status == RunStatus::Queued)
            .take(batch.parallel.saturating_sub(running))
            .collect();
        for i in next {
            self.start_run(i, cx);
        }
    }

    pub fn retry(&mut self, idx: usize, cx: &mut Context<Self>) {
        let run = self.new_run(self.runs[idx].url.clone(), self.runs[idx].settings.clone());
        self.runs[idx] = run;
        if self.in_batch(idx) {
            self.pump_batch(cx);
        } else {
            self.start_run(idx, cx);
        }
        cx.notify();
    }

    pub fn remove_queued(&mut self, idx: usize, cx: &mut Context<Self>) {
        if let Some(b) = &mut self.batch {
            b.runs.retain(|&i| i != idx);
        }
        self.runs[idx].status = RunStatus::Cancelled;
        cx.notify();
    }

    pub fn cancel(&mut self, idx: usize, cx: &mut Context<Self>) {
        let run = &mut self.runs[idx];
        // A run that is saving has finished; its report is going into history either way.
        if matches!(run.status, RunStatus::Queued | RunStatus::Running) {
            if let Some(h) = run.handle.take() {
                h.cancel();
            }
            run.elapsed_ms = run.elapsed();
            run.status = RunStatus::Cancelled;
            run.log(LogLevel::Warn, "Cancelled");
        }
        self.pump_batch(cx);
        cx.notify();
    }

    pub fn cancel_all(&mut self, cx: &mut Context<Self>) {
        let ids = self
            .batch
            .as_ref()
            .map(|b| b.runs.clone())
            .unwrap_or_default();
        for i in ids {
            self.cancel(i, cx);
        }
    }

    fn start_run(&mut self, idx: usize, cx: &mut Context<Self>) {
        let run = &mut self.runs[idx];
        let handle = sitevet::spawn(&run.url, run.settings.options_for_run());
        let rx = handle.events();
        run.handle = Some(handle);
        run.status = RunStatus::Running;
        run.started = Some(Instant::now());
        let o = &run.settings.options;
        let rendered = if o.browser { "on" } else { "off" };
        let line = format!(
            "Options: up to {} pages, depth {}, {} requests at a time, rendered checks {rendered}, {}",
            o.max_pages,
            o.max_depth,
            o.concurrency,
            partial_label(o).unwrap_or("all categories".into())
        );
        run.log(LogLevel::Info, line);
        run.started_clock = time::now_clock();
        cx.spawn(async move |this, cx| {
            while let Ok(first) = rx.recv().await {
                // Drain what is already queued so thousands of check events cost one update.
                let mut events = vec![first];
                while events.len() < 512
                    && let Ok(ev) = rx.try_recv()
                {
                    events.push(ev);
                }
                let alive = this.update(cx, |app, cx| {
                    for ev in events {
                        app.on_event(idx, ev, cx);
                    }
                    cx.notify();
                });
                if alive.is_err() {
                    return;
                }
            }
            let _ = this.update(cx, |app, cx| app.on_events_closed(idx, cx));
        })
        .detach();
        self.ensure_ticker(cx);
    }

    fn on_event(&mut self, idx: usize, ev: AuditEvent, cx: &mut Context<Self>) {
        let run = &mut self.runs[idx];
        if run.status != RunStatus::Running {
            return;
        }
        run.last_event = Some(Instant::now());
        match ev {
            AuditEvent::AuditStart { url, max_pages } => {
                run.max_pages = max_pages;
                run.log(
                    LogLevel::Info,
                    format!("Started {url}, up to {max_pages} pages"),
                );
            }
            AuditEvent::PageFetched {
                url,
                status,
                depth,
                ms,
                ..
            } => {
                let level = match status {
                    0 => LogLevel::Fail,
                    400.. => LogLevel::Warn,
                    _ => LogLevel::Info,
                };
                if level != LogLevel::Info {
                    run.failed_fetches += 1;
                }
                let code = if status == 0 {
                    "ERR".to_string()
                } else {
                    status.to_string()
                };
                run.log(
                    level,
                    format!("Fetched {code} {} ({ms} ms, depth {depth})", path_of(&url)),
                );
                run.fetched.push(Fetched { url, status, ms });
            }
            AuditEvent::PageRendered {
                url,
                ok,
                index,
                pages,
            } => {
                run.rendered = Some((index, pages));
                let level = if ok { LogLevel::Info } else { LogLevel::Warn };
                let what = if ok { "Rendered" } else { "Could not render" };
                run.log(
                    level,
                    format!("{what} {} in Chrome ({index}/{pages})", path_of(&url)),
                );
            }
            AuditEvent::RenderComplete {
                provider,
                rendered,
                pages,
                ms,
            } => {
                run.render_ms = Some(ms);
                run.rendered = Some((rendered, pages));
                run.log(
                    LogLevel::Info,
                    format!(
                        "Rendering done with {provider}: {rendered} of {pages} pages in {}",
                        duration_label(ms)
                    ),
                );
            }
            AuditEvent::CrawlComplete {
                pages,
                checks_total,
                ms,
            } => {
                run.pages_total = Some(pages);
                run.crawl_ms = Some(ms);
                run.checks_total = checks_total;
                run.log(
                    LogLevel::Info,
                    format!(
                        "Crawl done: {pages} pages in {}. Running {} checks",
                        duration_label(ms),
                        thousands(checks_total.into())
                    ),
                );
            }
            AuditEvent::CheckComplete {
                url,
                status,
                checks_done,
                checks_total,
                ..
            } => {
                run.checks_done = checks_done;
                run.checks_from.get_or_insert(run.elapsed());
                let found = run.open.entry(url.clone()).or_default();
                match status {
                    Status::Warn => found.warn += 1,
                    Status::Fail => found.fail += 1,
                    _ => {}
                }
                if run.checking.last() != Some(&url) {
                    run.checking.retain(|u| *u != url);
                    run.checking.push(url);
                }
                run.checks_total = checks_total;
                match status {
                    Status::Pass => run.pass += 1,
                    Status::Warn => run.warn += 1,
                    Status::Fail => run.fail += 1,
                    _ => {}
                }
            }
            AuditEvent::PageComplete {
                url,
                score,
                findings,
                ms,
                ..
            } => {
                run.log(
                    LogLevel::Info,
                    format!(
                        "Checked {}: score {score}, {findings} findings ({ms} ms)",
                        path_of(&url)
                    ),
                );
                run.checking.retain(|u| *u != url);
                let found = run.open.remove(&url).unwrap_or_default();
                run.completed.push((url, score, found));
            }
            AuditEvent::AuditComplete { report, score, .. } => {
                run.log(
                    LogLevel::Info,
                    format!("Audit done: score {score}. Saving to history"),
                );
                run.status = RunStatus::Saving;
                run.elapsed_ms = run.elapsed();
                run.handle = None;
                let compare = run.settings.compare_with_last;
                let task = cx.background_spawn(async move {
                    let mut report = *report;
                    let saved = history::save_report(&mut report, compare);
                    (report, saved)
                });
                cx.spawn(async move |this, cx| {
                    let (report, saved) = task.await;
                    let _ = this.update(cx, |app, cx| app.on_saved(idx, report, saved, cx));
                })
                .detach();
            }
            _ => {}
        }
    }

    /// The event channel closed. Without an `AuditComplete` that means the audit failed;
    /// the handle says why.
    fn on_events_closed(&mut self, idx: usize, cx: &mut Context<Self>) {
        if self.runs[idx].status != RunStatus::Running {
            return;
        }
        let Some(handle) = self.runs[idx].handle.take() else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let err = handle
                .report()
                .await
                .err()
                .map_or_else(|| "The audit stopped".to_string(), |e| e.to_string());
            let _ = this.update(cx, |app, cx| {
                let run = &mut app.runs[idx];
                if run.status == RunStatus::Running {
                    run.elapsed_ms = run.elapsed();
                    run.log(LogLevel::Fail, format!("Stopped: {err}"));
                    run.status = RunStatus::Failed(err);
                }
                app.pump_batch(cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn on_saved(
        &mut self,
        idx: usize,
        report: AuditReport,
        saved: Result<RunId, String>,
        cx: &mut Context<Self>,
    ) {
        let run = &mut self.runs[idx];
        run.settle(&report);
        run.report = Some(Arc::new(report));
        run.status = match saved {
            Ok(_) => {
                run.log(LogLevel::Info, "Saved to history");
                RunStatus::Done
            }
            Err(e) => {
                run.log(LogLevel::Fail, format!("Saving to history failed: {e}"));
                RunStatus::Failed(format!("Finished, but saving to history failed: {e}"))
            }
        };
        self.reload_sites(cx);
        self.pump_batch(cx);
        cx.notify();
    }

    /// Opens the report of a finished run on its overview.
    pub fn open_report(&mut self, idx: usize, cx: &mut Context<Self>) {
        let origin = origin_of(&self.runs[idx].url);
        self.selected = None;
        self.tab = Tab::Overview;
        self.open_site(&origin, cx);
    }

    /// Back to the form with this run's address and settings, to fix the address.
    pub fn change_address(
        &mut self,
        idx: usize,
        window: &mut gpui_kit::Window,
        cx: &mut Context<Self>,
    ) {
        let (url, settings) = (self.runs[idx].url.clone(), self.runs[idx].settings.clone());
        self.form.several = false;
        self.form.editor.load(&settings, window, cx);
        self.form
            .start_url
            .update(cx, |s, cx| s.set_value(url, window, cx));
        self.form.tried = false;
        self.screen = Screen::NewAudit;
        self.focus_next = Some(super::Focus::StartUrl);
        cx.notify();
    }

    /// About how long audits of these addresses take, from each site's last run.
    pub fn estimate_ms(&self, urls: &[&str], parallel: usize) -> Option<u64> {
        let known: Vec<u64> = self.sites.iter().map(|s| s.latest.duration_ms).collect();
        let usual = known.iter().sum::<u64>().checked_div(known.len() as u64)?;
        let total: u64 = urls
            .iter()
            .map(|u| self.site_for(u).map_or(usual, |s| s.latest.duration_ms))
            .sum();
        Some(total / parallel.max(1) as u64)
    }

    /// Repaints a few times a second while audits run, so elapsed times tick.
    fn ensure_ticker(&mut self, cx: &mut Context<Self>) {
        if self.ticking {
            return;
        }
        self.ticking = true;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
                let keep = this
                    .update(cx, |app, cx| {
                        cx.notify();
                        app.runs
                            .iter()
                            .any(|r| matches!(r.status, RunStatus::Running | RunStatus::Saving))
                    })
                    .unwrap_or(false);
                if !keep {
                    let _ = this.update(cx, |app, _| app.ticking = false);
                    return;
                }
            }
        })
        .detach();
    }
}
