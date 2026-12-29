//! Everything the app reads from or writes to the sitevet SDK, kept free of UI code.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

use sitevet::{
    AuditReport, Finding, History, Options, PageResult, RunSummary, SiteFinding, Status,
};

/// One audited site in the left pane: its runs (oldest first) and the latest report.
#[derive(Clone)]
pub struct Site {
    pub origin: String,
    /// Oldest first, so `runs[i]` is "Run i+1".
    pub runs: Vec<RunSummary>,
    pub latest: Arc<AuditReport>,
}

impl Site {
    pub fn latest_run(&self) -> &RunSummary {
        self.runs.last().expect("a site has at least one run")
    }

    /// "Run n" label for a history ID, counted per site.
    pub fn run_number(&self, id: sitevet::RunId) -> Option<usize> {
        self.runs.iter().position(|r| r.id == id).map(|i| i + 1)
    }

    /// A note for comparing two runs made by different sitevet versions: the checks change
    /// between versions, so an issue can come or go on a site nobody touched.
    pub fn engine_note(&self, a: sitevet::RunId, b: sitevet::RunId) -> Option<String> {
        let run = |id| self.runs.iter().find(|r| r.id == id);
        let (va, vb) = (&run(a)?.sitevet_version, &run(b)?.sitevet_version);
        (va != vb).then(|| {
            format!(
                "Run {} used sitevet {va} and run {} used {vb}. Some of these changes may come from updated checks.",
                self.run_number(a).unwrap_or(0),
                self.run_number(b).unwrap_or(0),
            )
        })
    }

    pub fn host(&self) -> &str {
        host_of(&self.origin)
    }
}

/// Fail and warn counts for one page: "9 ISSUES · 2 FAIL".
pub struct Issues {
    pub issues: usize,
    pub fail: usize,
}

/// Counts for one page, in one category or (with `None`) in all of them.
pub fn page_issues(page: &PageResult, category: Option<&str>) -> Issues {
    count_issues(page.findings.iter(), category)
}

fn count_issues<'a>(findings: impl Iterator<Item = &'a Finding>, category: Option<&str>) -> Issues {
    let mut n = Issues { issues: 0, fail: 0 };
    for f in findings.filter(|f| category.is_none_or(|c| f.category == c)) {
        n.issues += usize::from(matches!(f.status, Status::Fail | Status::Warn));
        n.fail += usize::from(f.status == Status::Fail);
    }
    n
}

/// The pages to list for a category, worst first: pages that fail in it, then pages that only
/// warn, each by score. With no category, every page by score.
pub fn pages_worst_first<'a>(
    report: &'a AuditReport,
    category: Option<&str>,
) -> Vec<(&'a PageResult, Issues)> {
    let mut pages: Vec<_> = report
        .pages
        .iter()
        .map(|p| (p, page_issues(p, category)))
        .filter(|(_, i)| category.is_none() || i.issues > 0)
        .collect();
    pages.sort_by(|(a, ai), (b, bi)| {
        let passes = |i: &Issues| category.is_some() && i.fail == 0;
        (passes(ai), a.score, &a.url).cmp(&(passes(bi), b.score, &b.url))
    });
    pages
}

/// Failing and warning site-wide findings of a category. The category's own counts include
/// them, but no page does.
pub fn site_findings_in<'a>(report: &'a AuditReport, category: &str) -> Vec<&'a SiteFinding> {
    let mut found: Vec<_> = report
        .site
        .findings
        .iter()
        .filter(|f| f.finding.category == category)
        .filter(|f| matches!(f.finding.status, Status::Fail | Status::Warn))
        .collect();
    found.sort_by_key(|f| status_rank(f.finding.status));
    found
}

pub fn site_finding_issues(findings: &[&SiteFinding]) -> Issues {
    count_issues(findings.iter().map(|f| &f.finding), None)
}

/// Sort order for findings: fail, warn, info, pass.
pub fn status_rank(status: Status) -> u8 {
    match status {
        Status::Fail => 0,
        Status::Warn => 1,
        Status::Pass => 3,
        _ => 2,
    }
}

/// A finding as plain text, for pasting into a chat or a ticket. `urls` are the pages it is on.
pub fn finding_text(f: &Finding, urls: &[String]) -> String {
    let status = match f.status {
        Status::Fail => "FAIL",
        Status::Warn => "WARN",
        Status::Pass => "PASS",
        _ => "INFO",
    };
    let mut lines = vec![
        format!("[{status}] {} ({})", f.title, f.rule_id),
        f.message.clone(),
    ];
    lines.extend(f.evidence.clone());
    lines.extend(f.fix.as_ref().map(|fix| format!("Fix: {fix}")));
    match urls {
        [] => {}
        [url] => lines.push(format!("Page: {url}")),
        _ => {
            lines.push("Pages:".into());
            lines.extend(urls.iter().map(|u| format!("- {u}")));
        }
    }
    lines.join("\n")
}

pub fn pages_label(n: usize) -> String {
    format!("{n} {}", if n == 1 { "PAGE" } else { "PAGES" })
}

/// For a whole site, issues are distinct failing or warning rules and fail counts every
/// failing finding, so "9 ISSUES · 29 FAIL" reads as nine problems found 29 times.
pub fn site_issues(report: &AuditReport) -> Issues {
    let site = report.site.findings.iter().map(|f| &f.finding);
    let findings = report.pages.iter().flat_map(|p| &p.findings).chain(site);
    let mut rules = BTreeSet::new();
    let mut fail = 0;
    for f in findings {
        if matches!(f.status, Status::Fail | Status::Warn) {
            rules.insert(f.rule_id.as_str());
        }
        if f.status == Status::Fail {
            fail += 1;
        }
    }
    Issues {
        issues: rules.len(),
        fail,
    }
}

/// Totals across categories: (pass, warn, fail).
pub fn totals(report: &AuditReport) -> (u32, u32, u32) {
    report.categories.iter().fold((0, 0, 0), |(p, w, f), c| {
        (p + c.pass, w + c.warn, f + c.fail)
    })
}

pub fn issues_label(i: &Issues) -> String {
    let noun = if i.issues == 1 { "ISSUE" } else { "ISSUES" };
    match i.fail {
        0 => format!("{} {noun}", i.issues),
        n => format!("{} {noun} · {n} FAIL", i.issues),
    }
}

pub fn category_name(id: &str) -> String {
    sitevet::categories()
        .iter()
        .find(|c| c.id == id)
        .map_or(id, |c| c.name)
        .to_string()
}

/// `options.only` for the picked categories. None or all picked runs everything.
pub fn only_for(picked: &BTreeSet<&str>) -> Vec<String> {
    let all = sitevet::categories();
    if picked.len() == all.len() {
        return Vec::new();
    }
    all.iter()
        .filter(|c| picked.contains(c.id))
        .map(|c| c.id.to_string())
        .collect()
}

/// The categories an audit with these options runs, in report order.
pub fn coverage(o: &Options) -> Vec<&'static str> {
    let has = |list: &[String], id: &str| list.iter().any(|c| c == id);
    sitevet::categories()
        .iter()
        .map(|c| c.id)
        .filter(|id| (o.only.is_empty() || has(&o.only, id)) && !has(&o.skip, id))
        .collect()
}

/// "Core SEO, Links only" for an audit that left categories out, `None` for a full one.
pub fn partial_label(o: &Options) -> Option<String> {
    let ran = coverage(o);
    let names = |ids: Vec<&str>| {
        ids.into_iter()
            .map(category_name)
            .collect::<Vec<_>>()
            .join(", ")
    };
    let all = sitevet::categories();
    match (ran.len(), all.len() - ran.len()) {
        (_, 0) => None,
        (0, _) => Some("No categories".into()),
        (1..=3, _) => Some(format!("{} only", names(ran))),
        (_, 1..=3) => {
            let left_out = all.iter().map(|c| c.id).filter(|c| !ran.contains(c));
            Some(format!("All except {}", names(left_out.collect())))
        }
        (n, _) => Some(format!("{n} of {} categories", all.len())),
    }
}

/// A picked category does nothing without Chrome, and there is no PageSpeed key to stand in
/// for it. Such an audit could run no checks at all and score 100.
pub fn needs_chrome(o: &Options) -> bool {
    let key = o
        .psi_key
        .clone()
        .or_else(|| std::env::var("SITEVET_PSI_KEY").ok())
        .is_some_and(|k| !k.is_empty());
    let ran = coverage(o);
    !o.only.is_empty()
        && !key
        && sitevet::categories()
            .iter()
            .any(|c| c.needs_browser && ran.contains(&c.id))
}

/// Whether any category in the audit has something to gain from rendered checks.
pub fn uses_chrome(o: &Options) -> bool {
    let ran = coverage(o);
    let rendered = |category, stage| stage == sitevet::Stage::Rendered && ran.contains(&category);
    sitevet::all_rules()
        .iter()
        .any(|r| rendered(r.meta().category, r.meta().stage))
        || sitevet::all_collectors()
            .iter()
            .any(|c| rendered(c.meta().category, c.meta().stage))
}

/// Whether the audit runs anything that can move the score. Some categories only measure.
pub fn has_scored_checks(o: &Options) -> bool {
    let ran = coverage(o);
    sitevet::all_rules()
        .iter()
        .any(|r| ran.contains(&r.meta().category))
}

/// Makes saved options safe to run and to show in the picker: unknown categories go (sitevet
/// refuses them since 0.9), and `skip`, which has no field any more, becomes `only`.
fn clean_categories(o: &mut Options) {
    let known = |c: &String| sitevet::categories().iter().any(|k| k.id == c);
    o.only.retain(known);
    o.skip.retain(known);
    o.only = only_for(&coverage(o).into_iter().collect());
    o.skip.clear();
    o.browser |= needs_chrome(o);
}

/// `https://example.com` for any URL on that site, the way the history database groups
/// runs: scheme, host and port, lowercased. The URL itself when it does not parse.
pub fn origin_of(url: &str) -> String {
    url::Url::parse(url.trim()).map_or_else(
        |_| url.trim().to_string(),
        |u| u.origin().ascii_serialization(),
    )
}

/// `abdulkadersafi.com` from `https://abdulkadersafi.com/blog`.
pub fn host_of(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    rest.split(['/', '?', '#']).next().unwrap_or(rest)
}

/// `/work/vouch` from a full page URL, `/` for the home page.
pub fn path_of(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    match rest.find('/') {
        Some(i) => rest[i..].to_string(),
        None => "/".into(),
    }
}

/// Loads every site in history with its newest report. Blocking: call it off the UI thread.
pub fn load_sites() -> Result<Vec<Site>, String> {
    let history = History::open(None).map_err(|e| e.to_string())?;
    load_sites_from(&history)
}

pub fn load_sites_from(history: &History) -> Result<Vec<Site>, String> {
    let all = history
        .list(None, usize::MAX >> 1)
        .map_err(|e| e.to_string())?;
    // `list` is newest first; group by origin keeping that order for the site list.
    let mut origins: Vec<String> = Vec::new();
    for r in &all {
        if !origins.contains(&r.origin) {
            origins.push(r.origin.clone());
        }
    }
    let mut sites = Vec::new();
    for origin in origins {
        let mut runs: Vec<RunSummary> =
            all.iter().filter(|r| r.origin == origin).cloned().collect();
        runs.reverse();
        let latest_id = runs.last().map(|r| r.id).unwrap_or_default();
        // A run saved by a newer sitevet can't be read; skip the site rather than fail the list.
        let Ok(report) = history.load(latest_id) else {
            continue;
        };
        sites.push(Site {
            origin,
            runs,
            latest: Arc::new(report),
        });
    }
    Ok(sites)
}

/// Reads one stored report. Blocking.
pub fn load_report(id: sitevet::RunId) -> Result<AuditReport, String> {
    History::open(None)
        .and_then(|h| h.load(id))
        .map_err(|e| e.to_string())
}

/// Saves a finished report, first attaching a diff against the site's last run of the same
/// categories when `compare` is on. Returns the new run ID. Blocking.
pub fn save_report(report: &mut AuditReport, compare: bool) -> Result<sitevet::RunId, String> {
    let history = History::open(None).map_err(|e| e.to_string())?;
    save_report_to(&history, report, compare)
}

pub fn save_report_to(
    history: &History,
    report: &mut AuditReport,
    compare: bool,
) -> Result<sitevet::RunId, String> {
    if compare && let Some((prev, baseline)) = last_like(history, report)? {
        let mut diff = sitevet::diff(&baseline, report);
        diff.baseline.run_id = Some(prev);
        report.changes = Some(diff);
    }
    history.save(report).map_err(|e| e.to_string())
}

/// The site's newest run that covered the same categories as `report`. The score counts only
/// the categories that ran, so any other run says nothing about it.
// ponytail: loads reports newest first until one matches, since summaries don't carry the
// options. Usually the first one; a site's first partial audit reads its whole history once.
fn last_like(
    history: &History,
    report: &AuditReport,
) -> Result<Option<(sitevet::RunId, AuditReport)>, String> {
    let want = coverage(&report.options);
    let runs = history
        .list(Some(&report.start_url), usize::MAX >> 1)
        .map_err(|e| e.to_string())?;
    Ok(runs
        .into_iter()
        .filter_map(|r| Some((r.id, history.load(r.id).ok()?)))
        .find(|(_, r)| coverage(&r.options) == want))
}

/// Removes runs from history. Returns how many were there to remove. Blocking.
pub fn delete_runs(ids: &[sitevet::RunId]) -> Result<usize, String> {
    let history = History::open(None).map_err(|e| e.to_string())?;
    delete_runs_from(&history, ids)
}

pub fn delete_runs_from(history: &History, ids: &[sitevet::RunId]) -> Result<usize, String> {
    let mut removed = 0;
    for &id in ids {
        if history.delete(id).map_err(|e| e.to_string())? {
            removed += 1;
        }
    }
    Ok(removed)
}

/// What the new audit form edits. `options` holds every SDK setting; the two flags below
/// are app-level switches with no field of their own in `Options`.
#[derive(Clone)]
pub struct AuditSettings {
    pub options: Options,
    pub check_external_links: bool,
    pub compare_with_last: bool,
    pub sites_at_a_time: usize,
}

impl Default for AuditSettings {
    fn default() -> Self {
        Self {
            options: Options::default(),
            check_external_links: true,
            compare_with_last: true,
            sites_at_a_time: 2,
        }
    }
}

const EXTERNAL_LINKS_RULE: &str = "links/broken-external";

impl AuditSettings {
    /// These settings with the categories an earlier run covered.
    pub fn with_categories_of(&self, run: &Options) -> Self {
        let mut s = self.clone();
        s.options.only = run.only.clone();
        s.options.skip = run.skip.clone();
        clean_categories(&mut s.options);
        s
    }

    /// The options one audit runs with.
    // ponytail: the link checker still sends HEAD requests to external links when this is
    // off; only the rule's verdict is dropped. Skipping the requests needs an SDK option.
    pub fn options_for_run(&self) -> Options {
        let mut options = self.options.clone();
        if !self.check_external_links {
            let rules = sitevet::all_rules()
                .into_iter()
                .filter(|r| r.meta().id != EXTERNAL_LINKS_RULE)
                .collect();
            options.rules = Some(rules);
        }
        options
    }
}

/// `defaults.toml` next to the history database: the SDK's own `sitevet.toml` keys plus a
/// `[desktop]` table for the app-level switches.
fn defaults_path() -> Option<PathBuf> {
    History::default_path().and_then(|p| p.parent().map(|d| d.join("desktop-defaults.toml")))
}

#[derive(serde::Serialize, serde::Deserialize)]
struct DesktopKeys {
    check_external_links: bool,
    compare_with_last: bool,
    sites_at_a_time: usize,
}

pub fn settings_to_toml(s: &AuditSettings) -> Result<String, String> {
    let mut table = toml::Table::try_from(&s.options).map_err(|e| e.to_string())?;
    let desktop = DesktopKeys {
        check_external_links: s.check_external_links,
        compare_with_last: s.compare_with_last,
        sites_at_a_time: s.sites_at_a_time,
    };
    table.insert(
        "desktop".into(),
        toml::Value::try_from(desktop).map_err(|e| e.to_string())?,
    );
    toml::to_string(&table).map_err(|e| e.to_string())
}

pub fn settings_from_toml(text: &str) -> Result<AuditSettings, String> {
    let mut table: toml::Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
    let desktop = table.remove("desktop");
    let mut options = Options::from_toml_str(&toml::to_string(&table).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    clean_categories(&mut options);
    let mut s = AuditSettings {
        options,
        ..Default::default()
    };
    if let Some(d) = desktop.and_then(|d| d.try_into::<DesktopKeys>().ok()) {
        s.check_external_links = d.check_external_links;
        s.compare_with_last = d.compare_with_last;
        s.sites_at_a_time = d.sites_at_a_time.max(1);
    }
    Ok(s)
}

/// Saved defaults, or the SDK defaults when there are none or the file is unreadable.
pub fn load_defaults() -> AuditSettings {
    defaults_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| settings_from_toml(&t).ok())
        .unwrap_or_default()
}

pub fn save_defaults(s: &AuditSettings) -> Result<(), String> {
    let path = defaults_path().ok_or("no home folder found")?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, settings_to_toml(s)?).map_err(|e| e.to_string())
}

/// Splits pasted text into URLs: one per line, blanks dropped, `https://` added when the
/// scheme is missing.
pub fn parse_urls(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| {
            if l.contains("://") {
                l.to_string()
            } else {
                format!("https://{l}")
            }
        })
        .collect()
}

/// Local-time helpers over the SDK's RFC 3339 UTC timestamps.
pub mod time {
    use jiff::{Timestamp, tz::TimeZone};

    fn local(rfc3339: &str) -> Option<jiff::ZonedDateTime> {
        rfc3339
            .parse::<Timestamp>()
            .ok()
            .map(|t| t.to_zoned_datetime(TimeZone::system()))
    }

    /// `2026-11-13 14:39`
    pub fn date_time(rfc3339: &str) -> String {
        local(rfc3339).map_or_else(
            || rfc3339.to_string(),
            |z| z.strftime("%Y-%m-%d %H:%M").to_string(),
        )
    }

    /// `2026-11-13`
    pub fn date(rfc3339: &str) -> String {
        local(rfc3339).map_or_else(
            || rfc3339.to_string(),
            |z| z.strftime("%Y-%m-%d").to_string(),
        )
    }

    /// `14:52` for now.
    pub fn now_clock() -> String {
        jiff::ZonedDateTime::now().strftime("%H:%M").to_string()
    }

    /// Whole days between two timestamps.
    pub fn days_between(a: &str, b: &str) -> i64 {
        match (a.parse::<Timestamp>(), b.parse::<Timestamp>()) {
            (Ok(a), Ok(b)) => (b.as_second() - a.as_second()).abs() / 86_400,
            _ => 0,
        }
    }

    /// Days since a timestamp, for the "30 days" and "90 days" filters.
    pub fn age_days(rfc3339: &str) -> i64 {
        rfc3339.parse::<Timestamp>().map_or(i64::MAX, |t| {
            (Timestamp::now().as_second() - t.as_second()) / 86_400
        })
    }
}

/// `189.4 S`, `2 min 14 s`.
pub fn duration_label(ms: u64) -> String {
    if ms < 60_000 {
        format!("{:.1} s", ms as f64 / 1000.0)
    } else {
        format!("{} min {} s", ms / 60_000, ms / 1000 % 60)
    }
}

/// `13,156`
pub fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// `+17`, `-2`, `±0`
pub fn signed(n: i64) -> String {
    match n {
        0 => "±0".into(),
        n if n > 0 => format!("+{n}"),
        n => n.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(score: u8, pages: &[(&str, &[(&str, &str)])]) -> AuditReport {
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

    #[test]
    fn issue_counts() {
        let r = report(
            90,
            &[
                (
                    "https://a.com/",
                    &[("a/x", "fail"), ("a/y", "warn"), ("a/z", "pass")],
                ),
                ("https://a.com/b", &[("a/x", "fail")]),
            ],
        );
        let page = page_issues(&r.pages[0], None);
        assert_eq!((page.issues, page.fail), (2, 1));
        assert_eq!(issues_label(&page), "2 ISSUES · 1 FAIL");
        let site = site_issues(&r);
        assert_eq!((site.issues, site.fail), (2, 2));
        assert_eq!(issues_label(&Issues { issues: 1, fail: 0 }), "1 ISSUE");
    }

    #[test]
    fn a_category_lists_everything_it_counts() {
        let mut r = report(
            90,
            &[
                ("https://a.com/warns", &[("links/x", "warn")]),
                ("https://a.com/fails", &[("links/y", "fail")]),
                ("https://a.com/other", &[("links/z", "fail")]),
                ("https://a.com/info", &[("links/x", "info")]),
            ],
        );
        r.pages[0].score = 50;
        r.pages[2].score = 10;
        r.pages[2].findings[0].category = "images".into();
        let urls = |cat| -> Vec<&str> {
            pages_worst_first(&r, cat)
                .iter()
                .map(|(p, _)| p.url.rsplit('/').next().unwrap())
                .collect()
        };
        // The failing page leads although the warning one has the lower score.
        assert_eq!(urls(Some("links")), ["fails", "warns"]);
        assert_eq!(urls(None), ["other", "warns", "fails", "info"]);
        // Another category's failure is left out of the count.
        assert_eq!(page_issues(&r.pages[2], Some("links")).fail, 0);

        // A warning found only across the site still has somewhere to show.
        let site = |category: &str, status: &str| -> SiteFinding {
            serde_json::from_str(&format!(
                r#"{{"rule_id":"r","category":"{category}","title":"t","status":"{status}","severity":"warning",
                   "message":"m","details":null,"evidence":null,"fix":null,"key":"k","urls":[]}}"#
            ))
            .unwrap()
        };
        r.site.findings = vec![
            site("crawlability", "pass"),
            site("crawlability", "warn"),
            site("links", "fail"),
        ];
        assert!(pages_worst_first(&r, Some("crawlability")).is_empty());
        let found = site_findings_in(&r, "crawlability");
        assert_eq!(issues_label(&site_finding_issues(&found)), "1 ISSUE");
        // The site's own count has them too: three rules on pages, one across the site.
        assert_eq!(issues_label(&site_issues(&r)), "4 ISSUES · 3 FAIL");
    }

    #[test]
    fn urls_and_numbers() {
        assert_eq!(
            host_of("https://dsrpt.com.au/think-tank?x=1"),
            "dsrpt.com.au"
        );
        assert_eq!(origin_of("https://A.com/x?y"), "https://a.com");
        assert_ne!(origin_of("http://a.com"), origin_of("https://a.com"));
        assert_eq!(path_of("https://a.com"), "/");
        assert_eq!(path_of("https://a.com/work/vouch"), "/work/vouch");
        assert_eq!(
            parse_urls("a.com\n\n  https://b.org  \n"),
            vec!["https://a.com", "https://b.org"]
        );
        assert_eq!(thousands(13156), "13,156");
        assert_eq!(thousands(100), "100");
        assert_eq!(signed(0), "±0");
        assert_eq!(signed(17), "+17");
        assert_eq!(duration_label(189_400), "3 min 9 s");
        assert_eq!(duration_label(38_200), "38.2 s");
    }

    #[test]
    fn defaults_round_trip() {
        let mut s = AuditSettings::default();
        s.options.max_pages = 42;
        s.check_external_links = false;
        s.sites_at_a_time = 3;
        let back = settings_from_toml(&settings_to_toml(&s).unwrap()).unwrap();
        assert_eq!(back.options.max_pages, 42);
        assert!(!back.check_external_links);
        assert_eq!(back.sites_at_a_time, 3);
    }

    #[test]
    fn picked_categories() {
        let all = sitevet::categories();
        assert!(only_for(&BTreeSet::new()).is_empty());
        assert!(only_for(&all.iter().map(|c| c.id).collect()).is_empty());
        // The library's order, not the alphabet's or the order of the clicks.
        assert_eq!(
            only_for(&BTreeSet::from(["accessibility", "links", "core-seo"])),
            ["core-seo", "links", "accessibility"]
        );
        for c in all {
            assert_ne!(category_name(c.id), c.id);
        }

        let label = |only: &[&str], skip: &[&str]| {
            let mut o = Options::default();
            o.only = only.iter().map(|c| c.to_string()).collect();
            o.skip = skip.iter().map(|c| c.to_string()).collect();
            partial_label(&o)
        };
        assert_eq!(label(&[], &[]), None);
        assert_eq!(
            label(&["links", "core-seo"], &[]).unwrap(),
            "Core SEO, Links only"
        );
        assert_eq!(label(&[], &["legal"]).unwrap(), "All except Legal");
        assert_eq!(label(&["links"], &["links"]).unwrap(), "No categories");
        let some = ["core-seo", "content", "links", "images"];
        assert_eq!(
            label(&some, &[]).unwrap(),
            format!("4 of {} categories", all.len())
        );
    }

    #[test]
    fn saved_categories_are_cleaned_on_load() {
        let load = |text: &str| settings_from_toml(text).unwrap().options;
        let o = load(r#"only = ["Core SEO", "links"]"#);
        assert_eq!(o.only, ["links"]);
        assert!(o.validate().is_ok());
        assert!(load(r#"only = ["nope"]"#).only.is_empty());

        // A saved skip list becomes the picks that run the same audit.
        let o = load(r#"skip = ["links", "nope"]"#);
        assert!(o.skip.is_empty());
        assert_eq!(o.only.len(), sitevet::categories().len() - 1);
        assert_eq!(partial_label(&o).unwrap(), "All except Links");
        let o = load("only = [\"links\", \"images\"]\nskip = [\"links\"]");
        assert_eq!(o.only, ["images"]);
    }

    #[test]
    fn accessibility_alone_always_has_a_way_to_run() {
        let o = settings_from_toml(r#"only = ["accessibility"]"#)
            .unwrap()
            .options;
        assert_eq!(o.browser, needs_chrome(&o));
        let mut o = Options::default();
        assert!(!needs_chrome(&o));
        o.only = vec!["accessibility".into()];
        o.psi_key = Some("key".into());
        assert!(!needs_chrome(&o));
        o.psi_key = Some(String::new());
        assert!(needs_chrome(&o));
        o.only = vec!["core-seo".into()];
        assert!(!needs_chrome(&o) && !uses_chrome(&o) && has_scored_checks(&o));
        o.only = vec!["performance".into()];
        assert!(!needs_chrome(&o) && uses_chrome(&o));
        o.only = vec!["site".into(), "answer-engine".into()];
        assert!(!has_scored_checks(&o));
    }

    #[test]
    fn running_again_repeats_the_categories() {
        let mut defaults = AuditSettings::default();
        defaults.options.only = vec!["images".into()];
        defaults.options.max_pages = 7;
        let mut run = Options::default();
        // A full run stays full whatever the defaults pick.
        let again = defaults.with_categories_of(&run).options;
        assert_eq!((partial_label(&again), again.max_pages), (None, 7));
        // A run from the CLI can have a skip list. The new run covers the same categories.
        run.skip = vec!["links".into()];
        let again = defaults.with_categories_of(&run).options;
        assert_eq!(coverage(&again), coverage(&run));
        run = Options::default();
        run.only = vec!["accessibility".into()];
        let again = defaults.with_categories_of(&run).options;
        assert_eq!(again.only, ["accessibility"]);
        assert_eq!(again.browser, needs_chrome(&again));
    }

    #[test]
    fn a_run_is_compared_with_the_last_one_like_it() {
        let dir = tempfile::tempdir().unwrap();
        let h = History::open(Some(dir.path().join("h.db"))).unwrap();
        let save = |score, only: &[&str]| {
            let mut r = report(score, &[]);
            r.options.only = only.iter().map(|c| c.to_string()).collect();
            let id = save_report_to(&h, &mut r, true).unwrap();
            (id, r.changes)
        };
        let (full, none) = save(78, &[]);
        assert!(none.is_none());
        let (links, none) = save(100, &["links"]);
        assert!(none.is_none());
        let change = save(80, &[]).1.unwrap();
        assert_eq!(
            (change.baseline.run_id, change.score_change),
            (Some(full), 2)
        );
        let change = save(90, &["links"]).1.unwrap();
        assert_eq!(
            (change.baseline.run_id, change.score_change),
            (Some(links), -10)
        );
    }

    #[test]
    fn external_links_switch_drops_only_that_rule() {
        let s = AuditSettings {
            check_external_links: false,
            ..Default::default()
        };
        let rules = s.options_for_run().rules.unwrap();
        assert_eq!(rules.len(), sitevet::all_rules().len() - 1);
        assert!(rules.iter().all(|r| r.meta().id != EXTERNAL_LINKS_RULE));
        assert!(AuditSettings::default().options_for_run().rules.is_none());
    }

    #[test]
    fn deleting_runs_and_whole_sites() {
        let dir = tempfile::tempdir().unwrap();
        let h = History::open(Some(dir.path().join("h.db"))).unwrap();
        let mut a = report(80, &[]);
        let a1 = h.save(&a).unwrap();
        a.score = 90;
        let a2 = h.save(&a).unwrap();
        let mut b = report(70, &[]);
        b.start_url = "https://b.org".into();
        let b1 = h.save(&b).unwrap();

        // One run: the site stays, with its other run as the latest.
        assert_eq!(delete_runs_from(&h, &[a2]).unwrap(), 1);
        let sites = load_sites_from(&h).unwrap();
        let a_site = sites.iter().find(|s| s.host() == "a.com").unwrap();
        assert_eq!(a_site.runs.len(), 1);
        assert_eq!(a_site.latest.score, 80);

        // A whole site: every run goes, other sites stay. A missing ID counts as nothing.
        let ids: Vec<_> = a_site.runs.iter().map(|r| r.id).chain([a2]).collect();
        assert_eq!(delete_runs_from(&h, &ids).unwrap(), 1);
        let sites = load_sites_from(&h).unwrap();
        assert_eq!(sites.len(), 1);
        assert_eq!(sites[0].runs[0].id, b1);
        assert!(h.load(a1).is_err());
    }

    #[test]
    fn history_groups_runs_by_site() {
        let dir = tempfile::tempdir().unwrap();
        let h = History::open(Some(dir.path().join("h.db"))).unwrap();
        let mut a = report(74, &[]);
        h.save(&a).unwrap();
        a.score = 91;
        let last = h.save(&a).unwrap();
        let sites = load_sites_from(&h).unwrap();
        assert_eq!(sites.len(), 1);
        assert_eq!(sites[0].runs.len(), 2);
        assert_eq!(sites[0].run_number(last), Some(2));
        assert_eq!(sites[0].latest.score, 91);
        assert_eq!(sites[0].host(), "a.com");
    }

    #[test]
    fn engine_note_only_across_versions() {
        let dir = tempfile::tempdir().unwrap();
        let h = History::open(Some(dir.path().join("h.db"))).unwrap();
        let mut r = report(74, &[]);
        let one = h.save(&r).unwrap();
        let two = h.save(&r).unwrap();
        r.sitevet_version = "0.8.0".into();
        let three = h.save(&r).unwrap();
        let site = &load_sites_from(&h).unwrap()[0];
        assert_eq!(site.engine_note(one, two), None);
        let note = site.engine_note(two, three).unwrap();
        assert!(note.starts_with("Run 2 used sitevet 0.7.0 and run 3 used 0.8.0."));
        assert_eq!(site.engine_note(one, 999), None);
    }
}
