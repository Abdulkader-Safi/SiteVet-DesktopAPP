//! Questions the screens ask of a report: issues by rule, where each one happens, page lists.

use std::collections::{BTreeMap, HashMap, HashSet};

use sitevet::{AuditReport, Finding, Metric, MetricBody, MetricCell, PageResult, Status};

use super::format::{count, path_of};

/// Sort order for findings: fail, warn, info, pass.
pub fn status_rank(status: Status) -> u8 {
    match status {
        Status::Fail => 0,
        Status::Warn => 1,
        Status::Pass => 3,
        _ => 2,
    }
}

pub fn status_word(status: Status) -> &'static str {
    match status {
        Status::Fail => "FAIL",
        Status::Warn => "WARN",
        Status::Pass => "PASS",
        _ => "INFO",
    }
}

/// Totals across categories: (pass, warn, fail).
pub fn totals(report: &AuditReport) -> (u32, u32, u32) {
    report.categories.iter().fold((0, 0, 0), |(p, w, f), c| {
        (p + c.pass, w + c.warn, f + c.fail)
    })
}

/// How many findings of each kind.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Counts {
    pub fail: usize,
    pub warn: usize,
    pub info: usize,
    pub pass: usize,
}

impl Counts {
    pub fn add(&mut self, status: Status) {
        match status {
            Status::Fail => self.fail += 1,
            Status::Warn => self.warn += 1,
            Status::Pass => self.pass += 1,
            _ => self.info += 1,
        }
    }

    /// "2 fail, 7 warn", "7 warn", "Nothing to fix".
    pub fn label(&self) -> String {
        match (self.fail, self.warn) {
            (0, 0) => "Nothing to fix".into(),
            (0, w) => format!("{w} warn"),
            (f, 0) => format!("{f} fail"),
            (f, w) => format!("{f} fail, {w} warn"),
        }
    }
}

/// Counts for one page, in one category or (with `None`) in all of them.
pub fn page_counts(page: &PageResult, category: Option<&str>) -> Counts {
    let mut n = Counts::default();
    for f in &page.findings {
        if category.is_none_or(|c| f.category == c) {
            n.add(f.status);
        }
    }
    n
}

/// One place a rule was hit.
pub struct Hit<'a> {
    /// `None` for something the whole site shares, such as `/llms.txt`.
    pub url: Option<&'a str>,
    pub page: Option<&'a PageResult>,
    pub finding: &'a Finding,
}

/// Every failing, warning or info finding of one rule.
pub struct Issue<'a> {
    pub rule_id: &'a str,
    pub category: &'a str,
    pub title: &'a str,
    /// The worst status any of its findings has.
    pub status: Status,
    /// The worst finding, for the message and the fix.
    pub finding: &'a Finding,
    pub site_wide: bool,
    /// Distinct pages.
    pub pages: usize,
    pub hits: Vec<Hit<'a>>,
}

/// Findings with the same evidence, so one change is likely to clear them all.
pub struct Group<'a> {
    pub evidence: Option<&'a str>,
    pub rows: Vec<GroupRow<'a>>,
}

pub struct GroupRow<'a> {
    pub url: &'a str,
    pub page: Option<&'a PageResult>,
    pub elements: usize,
    pub message: &'a str,
}

/// One entry per rule, fails first, then by how many pages it is on.
pub fn issues<'a>(report: &'a AuditReport) -> Vec<Issue<'a>> {
    let by_url: HashMap<&str, &PageResult> =
        report.pages.iter().map(|p| (p.url.as_str(), p)).collect();
    let mut rules: BTreeMap<&'a str, Issue<'a>> = BTreeMap::new();
    let mut add = |finding: &'a Finding, url: Option<&'a str>, page, site_wide| {
        let hit = Hit { url, page, finding };
        let issue = rules.entry(&finding.rule_id).or_insert_with(|| Issue {
            rule_id: &finding.rule_id,
            category: &finding.category,
            title: &finding.title,
            status: finding.status,
            finding,
            site_wide,
            pages: 0,
            hits: Vec::new(),
        });
        if status_rank(finding.status) < status_rank(issue.status) {
            issue.status = finding.status;
            issue.finding = finding;
        }
        issue.hits.push(hit);
    };
    for page in &report.pages {
        for f in page.findings.iter().filter(|f| f.status != Status::Pass) {
            add(f, Some(&page.url), Some(page), false);
        }
    }
    for sf in &report.site.findings {
        if sf.finding.status == Status::Pass {
            continue;
        }
        for url in &sf.urls {
            add(
                &sf.finding,
                Some(url),
                by_url.get(url.as_str()).copied(),
                true,
            );
        }
        if sf.urls.is_empty() {
            add(&sf.finding, None, None, true);
        }
    }
    let mut issues: Vec<Issue> = rules.into_values().collect();
    for i in &mut issues {
        i.pages = i
            .hits
            .iter()
            .filter_map(|h| h.url)
            .collect::<HashSet<_>>()
            .len();
    }
    issues.sort_by_key(|i| (status_rank(i.status), std::cmp::Reverse(i.pages), i.title));
    issues
}

impl<'a> Issue<'a> {
    /// "21 pages", or "Whole site" when it is about no page in particular.
    pub fn where_label(&self) -> String {
        match self.pages {
            0 => "Whole site".into(),
            n => count(n, "page"),
        }
    }

    /// Hits grouped by what was found, the group on the most pages first. A site-wide finding
    /// is a group of its own, since its pages belong together.
    pub fn groups(&self) -> Vec<Group<'a>> {
        let mut groups: Vec<Group<'a>> = Vec::new();
        let mut at: HashMap<&str, usize> = HashMap::new();
        for h in &self.hits {
            let Some(url) = h.url else { continue };
            let evidence = match h.finding.evidence.as_deref() {
                None if self.site_wide => Some(h.finding.message.as_str()),
                e => e,
            };
            let g = *at.entry(evidence.unwrap_or("")).or_insert_with(|| {
                groups.push(Group {
                    evidence,
                    rows: Vec::new(),
                });
                groups.len() - 1
            });
            match groups[g].rows.last_mut() {
                Some(row) if row.url == url => row.elements += 1,
                _ => groups[g].rows.push(GroupRow {
                    url,
                    page: h.page,
                    elements: 1,
                    message: &h.finding.message,
                }),
            }
        }
        groups.sort_by_key(|g| std::cmp::Reverse(g.rows.len()));
        groups
    }

    /// Title, rule, fix and every page, for a ticket.
    pub fn ticket(&self) -> String {
        let mut urls: Vec<&str> = Vec::new();
        let mut seen = HashSet::new();
        for url in self.hits.iter().filter_map(|h| h.url) {
            if seen.insert(url) {
                urls.push(url);
            }
        }
        let mut lines = vec![
            format!(
                "[{}] {} ({})",
                status_word(self.status),
                self.title,
                self.rule_id
            ),
            self.finding.message.clone(),
        ];
        lines.extend(
            self.finding
                .fix
                .as_ref()
                .map(|fix| format!("How to fix: {fix}")),
        );
        if !urls.is_empty() {
            lines.push(format!("On {}:", count(urls.len(), "page")));
            lines.extend(urls.iter().map(|u| format!("- {u}")));
        }
        lines.join("\n")
    }
}

/// A finding as plain text, for pasting into a chat or a ticket.
pub fn finding_text(f: &Finding, url: &str) -> String {
    let mut lines = vec![
        format!("[{}] {} ({})", status_word(f.status), f.title, f.rule_id),
        f.message.clone(),
    ];
    lines.extend(f.evidence.clone());
    lines.extend(f.fix.as_ref().map(|fix| format!("How to fix: {fix}")));
    if !url.is_empty() {
        lines.push(format!("Page: {url}"));
    }
    lines.join("\n")
}

/// The line under "Fix these first".
pub fn fix_first_line(report: &AuditReport, issues: &[Issue]) -> String {
    let (_, warn, fail) = totals(report);
    let of = |s: Status| issues.iter().filter(|i| i.status == s).count();
    let (fails, warns) = (of(Status::Fail), of(Status::Warn));
    match (fails, warns) {
        (0, 0) => "No failures and no warnings.".into(),
        (0, _) => format!(
            "No failures. {} from {}.",
            come(count(warn as usize, "warning"), warn),
            count(warns, "issue")
        ),
        (1, _) => format!(
            "{} from 1 issue. Fix it and no failures are left.",
            come(all(fail), fail)
        ),
        (2..=5, _) => format!(
            "{} from {fails} issues. Fix those and no failures are left.",
            come(all(fail), fail)
        ),
        _ => format!(
            "{} from {fails} issues. Start with the ones on the most pages.",
            come(count(fail as usize, "failure"), fail)
        ),
    }
}

fn all(fail: u32) -> String {
    match fail {
        1 => "The only failure".into(),
        n => format!("All {}", count(n as usize, "failure")),
    }
}

fn come(what: String, n: u32) -> String {
    format!("{what} {}", if n == 1 { "comes" } else { "come" })
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum PageFilter {
    All,
    Fail,
    /// Warnings and no fails.
    Warn,
    Clean,
    Info,
}

impl PageFilter {
    /// Whether a page belongs under this filter. Inside a category "All" means every page with
    /// something in it.
    pub fn takes(self, n: Counts, in_category: bool) -> bool {
        let clean = n.fail + n.warn == 0;
        match self {
            PageFilter::All => !in_category || !clean || n.info > 0,
            PageFilter::Fail => n.fail > 0,
            PageFilter::Warn => n.fail == 0 && n.warn > 0,
            PageFilter::Clean => clean && (!in_category || n.info == 0),
            PageFilter::Info => clean && n.info > 0,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum PageSort {
    Lowest,
    Path,
}

/// The pages to list, in order. Inside a category, failing pages lead whatever their score.
pub fn pages<'a>(
    report: &'a AuditReport,
    category: Option<&str>,
    query: &str,
    sort: PageSort,
) -> Vec<(&'a PageResult, Counts)> {
    let query = query.trim().to_lowercase();
    let mut list: Vec<_> = report
        .pages
        .iter()
        .filter(|p| query.is_empty() || p.url.to_lowercase().contains(&query))
        .map(|p| (p, page_counts(p, category)))
        .collect();
    match sort {
        PageSort::Path => list.sort_by_cached_key(|(p, _)| path_of(&p.url)),
        PageSort::Lowest => list.sort_by_key(|(p, n)| {
            let rank = match (category.is_some(), n.fail, n.warn) {
                (false, ..) => 0,
                (_, 1.., _) => 0,
                (_, 0, 1..) => 1,
                _ => 2,
            };
            (rank, p.score, p.url.as_str())
        }),
    }
    list
}

/// Pages that answered but have no rendered results, in a run where other pages do.
pub fn not_rendered(report: &AuditReport) -> Vec<&PageResult> {
    let rendered = |p: &PageResult| {
        p.metrics.iter().any(|m| m.id == "performance/load-time")
            || p.findings.iter().any(|f| f.category == "accessibility")
    };
    if !report.pages.iter().any(rendered) {
        return Vec::new();
    }
    report
        .pages
        .iter()
        .filter(|p| p.status == 200 && p.error.is_none() && !rendered(p))
        .collect()
}

pub fn did_not_answer(page: &PageResult) -> bool {
    page.status == 0 || page.error.is_some()
}

pub fn cell_text(c: &MetricCell) -> String {
    match c {
        MetricCell::Number(n) if n.fract() == 0. => format!("{n:.0}"),
        MetricCell::Number(n) => format!("{n:.2}"),
        MetricCell::Text(t) => t.clone(),
    }
}

/// A site-wide table's rows as text, or nothing when the run has no such table.
pub fn site_table(report: &AuditReport, id: &str) -> Vec<Vec<String>> {
    let table = report.site.metrics.iter().find(|m| m.id == id);
    match table.map(|m| &m.body) {
        Some(MetricBody::Table { rows, .. }) => rows
            .iter()
            .map(|r| r.iter().map(cell_text).collect())
            .collect(),
        _ => Vec::new(),
    }
}

pub fn is_table(m: &Metric) -> bool {
    matches!(m.body, MetricBody::Table { .. })
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn report(score: u8, pages: &[(&str, &[(&str, &str)])]) -> AuditReport {
        let pages: Vec<String> = pages
            .iter()
            .map(|(url, findings)| {
                let f: Vec<String> = findings
                    .iter()
                    .map(|(rule, status)| {
                        format!(
                            r#"{{"rule_id":"{rule}","category":"links","title":"t","status":"{status}","severity":"error",
                               "message":"m","details":null,"evidence":null,"fix":null,"key":"{rule}{url}"}}"#
                        )
                    })
                    .collect();
                format!(
                    r#"{{"url":"{url}","final_url":"{url}","status":200,"error":null,"depth":0,"redirect_chain":[],
                       "response_ms":10,"html_bytes":10,"truncated":false,"score":90,"findings":[{}],"metrics":[]}}"#,
                    f.join(",")
                )
            })
            .collect();
        let json = format!(
            r#"{{"schema_version":1,"sitevet_version":"0.7.0","start_url":"https://a.com","final_url":"https://a.com",
               "generated_at":"2026-11-13T10:39:00Z","duration_ms":1200,"options":{{}},"score":{score},
               "categories":[],"pages":[{}],"blocked":[]}}"#,
            pages.join(",")
        );
        serde_json::from_str(&json).unwrap()
    }

    /// Puts evidence on a page's findings, in order.
    fn evidence(r: &mut AuditReport, page: usize, texts: &[&str]) {
        for (f, t) in r.pages[page].findings.iter_mut().zip(texts) {
            f.evidence = Some(t.to_string());
        }
    }

    #[test]
    fn issues_are_grouped_by_rule_then_by_evidence() {
        let mut r = report(
            90,
            &[
                (
                    "https://a.com/",
                    &[("a/x", "fail"), ("a/x", "fail"), ("a/p", "pass")],
                ),
                ("https://a.com/b", &[("a/x", "warn"), ("a/y", "warn")]),
                (
                    "https://a.com/c",
                    &[("a/x", "fail"), ("a/y", "warn"), ("a/i", "info")],
                ),
                ("https://a.com/d", &[("a/z", "fail")]),
            ],
        );
        evidence(&mut r, 0, &["nav", "nav"]);
        evidence(&mut r, 1, &["footer"]);
        evidence(&mut r, 2, &["nav"]);
        r.site.findings = vec![
            serde_json::from_str(
                r#"{"rule_id":"s/dup","category":"site","title":"Dup","status":"warn","severity":"warning",
                   "message":"2 pages share it","details":null,"evidence":null,"fix":null,"key":"k",
                   "urls":["https://a.com/","https://a.com/b"]}"#,
            )
            .unwrap(),
        ];
        let list = issues(&r);
        let seen: Vec<_> = list
            .iter()
            .map(|i| (i.rule_id, i.pages, i.site_wide))
            .collect();
        assert_eq!(
            seen,
            [
                ("a/x", 3, false),
                ("a/z", 1, false),
                ("s/dup", 2, true),
                ("a/y", 2, false),
                ("a/i", 1, false)
            ]
        );
        // The rule warns on one page and fails on others, so the row is a fail.
        assert_eq!(list[0].status, Status::Fail);
        let groups = list[0].groups();
        assert_eq!(groups.len(), 2);
        assert_eq!((groups[0].evidence, groups[0].rows.len()), (Some("nav"), 2));
        assert_eq!(groups[0].rows[0].elements, 2);
        assert_eq!(list[2].groups()[0].evidence, Some("2 pages share it"));
        assert!(
            list[0]
                .ticket()
                .ends_with("On 3 pages:\n- https://a.com/\n- https://a.com/b\n- https://a.com/c")
        );
        r.categories =
            serde_json::from_str(r#"[{"category":"links","score":1,"pass":1,"fail":4,"warn":3}]"#)
                .unwrap();
        assert_eq!(
            fix_first_line(&r, &issues(&r)),
            "All 4 failures come from 2 issues. Fix those and no failures are left."
        );
    }

    #[test]
    fn page_filters_split_the_list() {
        let mut r = report(
            90,
            &[
                ("https://a.com/warns", &[("links/x", "warn")]),
                (
                    "https://a.com/fails",
                    &[("links/y", "fail"), ("links/x", "warn")],
                ),
                ("https://a.com/other", &[("links/z", "fail")]),
                ("https://a.com/info", &[("links/x", "info")]),
            ],
        );
        r.pages[0].score = 50;
        r.pages[2].score = 10;
        r.pages[2].findings[0].category = "images".into();
        let urls = |cat: Option<&str>, f: PageFilter| -> Vec<String> {
            pages(&r, cat, "", PageSort::Lowest)
                .iter()
                .filter(|(_, n)| f.takes(*n, cat.is_some()))
                .map(|(p, _)| path_of(&p.url))
                .collect()
        };
        assert_eq!(
            urls(None, PageFilter::All),
            ["/other", "/warns", "/fails", "/info"]
        );
        assert_eq!(urls(None, PageFilter::Fail), ["/other", "/fails"]);
        assert_eq!(urls(None, PageFilter::Warn), ["/warns"]);
        assert_eq!(urls(None, PageFilter::Clean), ["/info"]);
        // In a category the failing page leads although the warning one scores lower, and a
        // page with nothing in it is left for "Show them".
        let links = Some("links");
        assert_eq!(urls(links, PageFilter::All), ["/fails", "/warns", "/info"]);
        assert_eq!(urls(links, PageFilter::Clean), ["/other"]);
        assert_eq!(urls(links, PageFilter::Info), ["/info"]);
        assert_eq!(page_counts(&r.pages[1], links).label(), "1 fail, 1 warn");
        assert_eq!(pages(&r, None, " FAILS ", PageSort::Path).len(), 1);
    }
}
