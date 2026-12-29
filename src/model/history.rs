//! The run history shared with the sitevet command line. Everything here blocks: call it off
//! the UI thread.

use std::sync::Arc;

use sitevet::{AuditReport, History, RunSummary};

use super::format::host_of;
use super::settings::coverage;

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
                "Run {} used sitevet {va} and run {} used {vb}, so some changes may come from the checks and not from your site.",
                self.run_number(a).unwrap_or(0),
                self.run_number(b).unwrap_or(0),
            )
        })
    }

    pub fn host(&self) -> &str {
        host_of(&self.origin)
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

#[cfg(test)]
mod tests {
    use super::super::report::tests::report;
    use super::*;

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
        assert!(note.starts_with("Run 2 used sitevet 0.7.0 and run 3 used 0.8.0, so"));
        assert_eq!(site.engine_note(one, 999), None);
    }
}
