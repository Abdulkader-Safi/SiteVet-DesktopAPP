//! What the report tabs show: filters, the open issue and page, and which runs are compared.

use std::sync::Arc;

use gpui_kit::{Context, Window};
use sitevet::{AuditReport, ReportDiff, RunId, Status, ValueStatus};

use super::{Tab, ViewModel};
use crate::model::history::Site;
use crate::model::report::{Counts, Issue, PageFilter, is_table, pages};
use crate::model::settings::{coverage, partial_label};

#[derive(Clone, Copy, PartialEq)]
pub enum DetailTab {
    ToFix,
    Measurements,
    Passed,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum MetricFilter {
    All,
    NeedsALook,
    Values,
    Tables,
}

impl MetricFilter {
    pub fn takes(self, m: &sitevet::Metric) -> bool {
        match self {
            Self::All => true,
            Self::NeedsALook => {
                matches!(m.status, Some(ValueStatus::Warn | ValueStatus::Bad))
            }
            Self::Values => !is_table(m),
            Self::Tables => is_table(m),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum SiteFilter {
    All,
    ToFix,
    Measurements,
    Passed,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Range {
    All,
    Days30,
    Days90,
}

/// Which issues a filter lists. "Clean" has no meaning here.
fn issue_fits(filter: PageFilter, status: Status) -> bool {
    match filter {
        PageFilter::Fail => status == Status::Fail,
        PageFilter::Warn => status == Status::Warn,
        PageFilter::Info => !matches!(status, Status::Fail | Status::Warn),
        _ => true,
    }
}

/// The Issues tab's list and the counts on its filters.
pub struct IssueList<'b, 'a> {
    pub rows: Vec<&'b Issue<'a>>,
    pub counts: Counts,
    pub open: Option<&'b Issue<'a>>,
}

impl ViewModel {
    // ---- Issues ----

    /// The filters count what the category and search leave, so a filter's number is the
    /// length of the list behind it.
    pub fn issue_list<'b, 'a>(
        &self,
        issues: &'b [Issue<'a>],
        cx: &gpui_kit::App,
    ) -> IssueList<'b, 'a> {
        let query = self.issue_search.read(cx).value().trim().to_lowercase();
        let found = issues.iter().filter(|i| {
            self.category.as_deref().is_none_or(|c| c == i.category)
                && (query.is_empty()
                    || i.title.to_lowercase().contains(&query)
                    || i.rule_id.contains(&query))
        });
        let mut counts = Counts::default();
        let mut rows = Vec::new();
        for i in found {
            counts.add(i.status);
            if issue_fits(self.issue_filter, i.status) {
                rows.push(i);
            }
        }
        let picked = self.issue.as_deref();
        let open = rows
            .iter()
            .find(|i| Some(i.rule_id) == picked)
            .or(rows.first())
            .copied();
        IssueList { rows, counts, open }
    }

    pub fn show_issue(&mut self, rule: &str, cx: &mut Context<Self>) {
        if self.issue.as_deref() != Some(rule) {
            self.open.retain(|name| !name.starts_with("group-"));
        }
        self.issue = Some(rule.to_string());
        cx.notify();
    }

    /// Opens an issue on its tab from somewhere else, with filters that would hide it off.
    pub fn go_to_issue(&mut self, rule: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.category = None;
        self.issue_filter = PageFilter::All;
        self.issue_search
            .update(cx, |s, cx| s.set_value("", window, cx));
        self.show_issue(rule, cx);
        self.set_tab(Tab::Issues, cx);
    }

    pub fn go_to_issues(
        &mut self,
        filter: PageFilter,
        category: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.issue_filter = filter;
        self.set_category(category, cx);
        self.set_tab(Tab::Issues, cx);
    }

    pub fn set_issue_filter(&mut self, filter: PageFilter, cx: &mut Context<Self>) {
        self.issue_filter = filter;
        cx.notify();
    }

    pub fn set_category(&mut self, category: Option<String>, cx: &mut Context<Self>) {
        self.category = category;
        // The last filter is "Clean" without a category and "Info" inside one.
        if matches!(self.page_filter, PageFilter::Clean | PageFilter::Info) {
            self.page_filter = PageFilter::All;
        }
        cx.notify();
    }

    // ---- Pages ----

    /// The row about the whole site leads the list of a category that has such findings. A
    /// search is for pages, so it hides that row.
    pub fn site_row<'b, 'a>(
        &self,
        issues: &'b [Issue<'a>],
        cx: &gpui_kit::App,
    ) -> Vec<&'b Issue<'a>> {
        let searching = !self.page_search.read(cx).value().trim().is_empty();
        let Some(c) = self.category.as_deref().filter(|_| !searching) else {
            return Vec::new();
        };
        issues
            .iter()
            .filter(|i| i.site_wide && i.category == c && issue_fits(self.page_filter, i.status))
            .filter(|_| self.page_filter != PageFilter::Clean)
            .collect()
    }

    pub fn show_page(&mut self, url: &str, cx: &mut Context<Self>) {
        self.page = Some(url.to_string());
        self.open.retain(|name| !name.starts_with("page-"));
        self.detail_category = None;
        cx.notify();
    }

    /// Opens a page on its tab from somewhere else, with filters that would hide it off.
    pub fn go_to_page(&mut self, url: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.category = None;
        self.page_filter = PageFilter::All;
        self.detail = DetailTab::ToFix;
        self.page_search
            .update(cx, |s, cx| s.set_value("", window, cx));
        self.show_page(url, cx);
        self.set_tab(Tab::Pages, cx);
    }

    /// The "Site-wide" row of a category.
    pub fn show_site_row(&mut self, cx: &mut Context<Self>) {
        self.page = None;
        cx.notify();
    }

    pub fn set_page_filter(&mut self, filter: PageFilter, cx: &mut Context<Self>) {
        self.page_filter = filter;
        cx.notify();
    }

    pub fn set_detail(&mut self, tab: DetailTab, cx: &mut Context<Self>) {
        self.detail = tab;
        self.detail_category = None;
        cx.notify();
    }

    pub fn set_metric_filter(&mut self, filter: MetricFilter, cx: &mut Context<Self>) {
        self.metric_filter = filter;
        cx.notify();
    }

    pub fn set_site_filter(&mut self, filter: SiteFilter, cx: &mut Context<Self>) {
        self.site_filter = filter;
        cx.notify();
    }

    /// Empties the search and filters of the open tab.
    pub fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let search = match self.tab {
            Tab::Issues => {
                self.issue_filter = PageFilter::All;
                &self.issue_search
            }
            _ => {
                self.page_filter = PageFilter::All;
                &self.page_search
            }
        };
        search
            .clone()
            .update(cx, |s, cx| s.set_value("", window, cx));
        self.category = None;
        cx.notify();
    }

    /// Pages in list order for the tab, before the filter, with the counts the filters show.
    pub fn page_list<'a>(
        &self,
        report: &'a AuditReport,
        cx: &gpui_kit::App,
    ) -> Vec<(&'a sitevet::PageResult, Counts)> {
        pages(
            report,
            self.category.as_deref(),
            &self.page_search.read(cx).value(),
            self.page_sort,
        )
    }

    // ---- Runs compared ----

    /// The categories a run covered. A run that is not loaded counts as a full one.
    pub fn covered(&self, id: RunId) -> Vec<&'static str> {
        let options = self.reports.get(&id).map(|r| &r.options);
        options.map_or_else(|| coverage(&Default::default()), coverage)
    }

    /// The two runs under "Compare two runs": the picked ones, else the first and the latest.
    pub fn compared(&self) -> Option<(RunId, RunId)> {
        let site = self.site()?;
        self.compare.or_else(|| {
            let (a, b) = (site.runs.first()?.id, site.runs.last()?.id);
            (a != b).then_some((a, b))
        })
    }

    /// Keeps the older run first, whichever was picked first.
    pub(super) fn set_compare(&mut self, a: RunId, b: RunId) {
        let at = |id| self.site().and_then(|s| s.run_number(id));
        self.compare = Some(if at(a) > at(b) { (b, a) } else { (a, b) });
    }

    pub fn compare_runs(&mut self, a: RunId, b: RunId, cx: &mut Context<Self>) {
        self.set_compare(a, b);
        cx.notify();
    }

    /// A click on a run compares it with the run clicked before it.
    pub fn click_run(&mut self, id: RunId, cx: &mut Context<Self>) {
        let other = self.last_run_clicked.or(self.compared().map(|(_, b)| b));
        if let Some(other) = other.filter(|o| *o != id) {
            self.set_compare(other, id);
        }
        self.last_run_clicked = Some(id);
        cx.notify();
    }

    /// The newest two runs that covered the same categories, to offer when the picked two
    /// did not.
    pub fn like_pair(&self, site: &Site) -> Option<(RunId, RunId)> {
        let runs = &site.runs;
        (1..runs.len()).rev().find_map(|b| {
            let want = self.covered(runs[b].id);
            let a = (0..b).rev().find(|&a| self.covered(runs[a].id) == want)?;
            Some((runs[a].id, runs[b].id))
        })
    }

    /// What changed from run `a` to run `b`, once both reports are loaded.
    pub fn diff(&self, a: RunId, b: RunId) -> Option<Arc<ReportDiff>> {
        if let Some(d) = self.diffs.borrow().get(&(a, b)) {
            return Some(d.clone());
        }
        let mut diff = sitevet::diff(self.reports.get(&a)?, self.reports.get(&b)?);
        diff.baseline.run_id = Some(a);
        let diff = Arc::new(diff);
        self.diffs.borrow_mut().insert((a, b), diff.clone());
        Some(diff)
    }

    /// The runs and changes on the Changes tab: two picked on History, else the latest run and
    /// the one it was compared with when it was saved.
    pub fn changes(&self) -> Option<(Option<RunId>, RunId, Arc<ReportDiff>)> {
        if let Some((a, b)) = self.changes_between {
            return Some((Some(a), b, self.diff(a, b)?));
        }
        let site = self.site()?;
        let changes = site.latest.changes.as_ref()?;
        let latest = site.latest_run().id;
        // `None` when the baseline was deleted since then.
        let a = changes
            .baseline
            .run_id
            .filter(|id| site.run_number(*id).is_some());
        Some((a, latest, Arc::new(changes.clone())))
    }

    /// "See all" on History.
    pub fn show_changes_between(&mut self, a: RunId, b: RunId, cx: &mut Context<Self>) {
        self.set_tab(Tab::Changes, cx);
        self.changes_between = Some((a, b));
        cx.notify();
    }

    pub fn set_range(&mut self, range: Range, cx: &mut Context<Self>) {
        self.range = range;
        cx.notify();
    }

    /// The last full run before the latest one, when the latest left categories out.
    pub fn last_full_run<'s>(&self, site: &'s Site) -> Option<(usize, &'s sitevet::RunSummary)> {
        let full = coverage(&Default::default());
        site.runs
            .iter()
            .enumerate()
            .rev()
            .skip(1)
            .find(|(_, r)| {
                self.reports
                    .get(&r.id)
                    .is_some_and(|rep| coverage(&rep.options) == full)
            })
            .map(|(i, r)| (i + 1, r))
    }

    pub fn is_partial(report: &AuditReport) -> bool {
        partial_label(&report.options).is_some()
    }
}
