//! The exported HTML report: one self-contained file that shows the same report as the app.
//! The page is drawn in the browser by `report.js` from the JSON embedded here.

use serde::Serialize;
use sitevet::AuditReport;

const HTML: &str = include_str!("../../assets/report/report.html");
const CSS: &str = include_str!("../../assets/report/report.css");
const JS: &str = include_str!("../../assets/report/report.js");

#[derive(Serialize)]
struct Data<'a> {
    report: &'a AuditReport,
    /// IDs and display names, in report order.
    categories: &'static [sitevet::Category],
}

pub fn render(report: &AuditReport) -> serde_json::Result<String> {
    // The file goes to clients, so paths on this computer stay out of it.
    let mut report = report.clone();
    report.options.chrome_path = None;
    report.options.screenshot_dir = None;
    if let Some(changes) = &mut report.changes {
        changes.baseline.file = None;
    }
    let json = serde_json::to_string(&Data {
        report: &report,
        categories: sitevet::categories(),
    })?;
    // In JSON `<` only occurs inside strings, so escaping every one keeps the value and leaves
    // nothing that could close the script element or open a comment.
    let json = json.replace('<', r"\u003c");
    // The report goes in last: text in it that looks like a placeholder is left alone.
    Ok(HTML
        .replacen("/*CSS*/", CSS, 1)
        .replacen("/*JS*/", JS, 1)
        .replacen("/*DATA*/", &json, 1))
}

#[cfg(test)]
mod tests {
    use super::render;
    use serde_json::{Value, json};

    const HOSTILE: &str = "</script><script>alert(1)</script><!-- /*JS*/ \u{2028} \"' من نحن";

    fn html() -> (String, sitevet::AuditReport) {
        let report = serde_json::from_value(json!({
            "schema_version": 1, "sitevet_version": "0.10.0", "start_url": "https://a.test/",
            "final_url": "https://a.test/", "generated_at": "2026-11-13T14:39:00Z", "duration_ms": 1,
            "options": {"chrome_path": "/Users/someone/chrome", "screenshot_dir": "/Users/someone/shots"},
            "score": 90, "categories": [], "blocked": [],
            "pages": [{
                "url": "https://a.test/", "final_url": "https://a.test/", "title": HOSTILE,
                "status": 200, "error": null, "depth": 0, "redirect_chain": [], "response_ms": 1,
                "html_bytes": 1, "truncated": false, "score": 90, "metrics": [],
                "findings": [{
                    "rule_id": "x/y", "category": "x", "title": HOSTILE, "status": "fail",
                    "severity": "error", "message": HOSTILE, "details": null, "evidence": HOSTILE,
                    "fix": HOSTILE, "key": "k"
                }]
            }]
        }))
        .unwrap();
        (render(&report).unwrap(), report)
    }

    fn data(html: &str) -> &str {
        let (_, rest) = html.split_once(r#"id="data">"#).unwrap();
        rest.split_once("</script>").unwrap().0
    }

    #[test]
    fn hostile_text_stays_inside_the_data_script() {
        let (html, _) = html();
        assert!(!data(&html).contains('<'));
        assert_eq!(html.matches("<script").count(), 2);
        assert_eq!(html.matches("</script").count(), 2);
        assert!(!html.contains("<!--"));
    }

    #[test]
    fn embedded_report_round_trips_without_local_paths() {
        let (html, report) = html();
        let embedded: Value = serde_json::from_str(data(&html)).unwrap();
        let mut want = serde_json::to_value(&report).unwrap();
        want["options"]["chrome_path"] = Value::Null;
        want["options"]["screenshot_dir"] = Value::Null;
        assert_eq!(embedded["report"], want);
        assert_eq!(embedded["report"]["pages"][0]["title"], HOSTILE);
        assert_eq!(
            embedded["categories"][0],
            json!({"id": "core-seo", "name": "Core SEO", "needs_browser": false})
        );
    }

    #[test]
    fn loads_nothing_from_the_network() {
        let (html, _) = html();
        assert!(html.starts_with("<!doctype html>"));
        let shell = html.replace(data(&html), "");
        for asset in ["http://", "https://", "src=", "<link", "@import", "url("] {
            assert!(!shell.contains(asset), "{asset}");
        }
        assert!(!shell.contains("/*CSS*/") && !shell.contains("/*JS*/"));
    }
}
