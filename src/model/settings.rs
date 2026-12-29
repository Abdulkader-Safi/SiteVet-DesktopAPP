//! What an audit runs with: options, categories and the saved defaults.

use std::collections::BTreeSet;
use std::path::PathBuf;

use sitevet::{History, Options};

use super::format::join_and;

/// The sitevet version this app was built with. The crate does not export it, so it comes from
/// the lock file. Read by line, because Git on Windows checks it out with CRLF.
pub fn engine_version() -> &'static str {
    version_in(include_str!("../../Cargo.lock")).unwrap_or("unknown")
}

fn version_in(lock: &str) -> Option<&str> {
    let mut lines = lock.lines();
    lines.find(|l| *l == "name = \"sitevet\"")?;
    lines
        .next()?
        .strip_prefix("version = \"")?
        .strip_suffix('"')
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

/// "Core SEO, Links and Content"
pub fn join_names(ids: &[&str]) -> String {
    join_and(&ids.iter().map(|id| category_name(id)).collect::<Vec<_>>())
}

/// "Core SEO and Links only" for an audit that left categories out, `None` for a full one.
pub fn partial_label(o: &Options) -> Option<String> {
    let ran = coverage(o);
    let all = sitevet::categories();
    match (ran.len(), all.len() - ran.len()) {
        (_, 0) => None,
        (0, _) => Some("No categories".into()),
        (1..=3, _) => Some(format!("{} only", join_names(&ran))),
        (_, 1..=3) => {
            let left_out = all.iter().map(|c| c.id).filter(|c| !ran.contains(c));
            Some(format!(
                "All except {}",
                join_names(&left_out.collect::<Vec<_>>())
            ))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_version_is_read_from_the_lock_file() {
        assert!(engine_version().starts_with(|c: char| c.is_ascii_digit()));
        let windows = "name = \"sitevet\"\r\nversion = \"0.10.0\"\r\n";
        assert_eq!(version_in(windows), Some("0.10.0"));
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
            "Core SEO and Links only"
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
}
