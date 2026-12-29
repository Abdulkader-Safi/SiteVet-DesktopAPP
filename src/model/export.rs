//! Writing a report to a file as HTML, Markdown or JSON.

use std::path::PathBuf;
use std::sync::Arc;

use sitevet::{AuditReport, Format};

use super::format::{host_of, time};
use super::report_html;

/// The three formats in menu order: format, menu label, what it is for, file extension.
pub const FORMATS: [(Format, &str, &str, &str); 3] = [
    (
        Format::Html,
        "HTML report",
        "One file that opens in any browser. Print it to PDF from there.",
        "html",
    ),
    (
        Format::Markdown,
        "Markdown",
        "Paste into Word, Google Docs, Notion or an email.",
        "md",
    ),
    (
        Format::Json,
        "JSON",
        "Every finding and metric, for scripts and other tools.",
        "json",
    ),
];

/// `sitevet-dsrpt.com.au-2026-11-24.html`
pub fn file_name(report: &AuditReport, ext: &str) -> String {
    let host: String = host_of(&report.start_url)
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
                c
            } else {
                '-'
            }
        })
        .collect();
    format!(
        "sitevet-{host}-{}.{ext}",
        time::iso_date(&report.generated_at)
    )
}

/// Downloads, else home, else the current folder.
pub fn start_dir() -> PathBuf {
    directories::UserDirs::new()
        .map(|d| d.download_dir().unwrap_or(d.home_dir()).to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."))
}

pub async fn write_report(
    report: Arc<AuditReport>,
    format: Format,
    path: PathBuf,
) -> std::io::Result<()> {
    let text = match format {
        Format::Html => report_html::render(&report)?,
        _ => sitevet::render(&report, format),
    };
    std::fs::write(path, text)
}

#[cfg(test)]
mod tests {
    use super::{FORMATS, file_name, write_report};

    #[test]
    fn names_the_file_after_the_site_and_day() {
        let json = r#"{"schema_version":1,"sitevet_version":"0.7.0","start_url":"https://dsrpt.com.au/x","final_url":"https://dsrpt.com.au",
            "generated_at":"2026-11-24T08:51:00Z","duration_ms":1,"options":{},"score":90,"categories":[],"pages":[],"blocked":[]}"#;
        let report: sitevet::AuditReport = serde_json::from_str(json).unwrap();
        let name = file_name(&report, "md");
        assert!(name.starts_with("sitevet-dsrpt.com.au-2026-11-2"), "{name}");
        assert!(name.ends_with(".md"));
    }

    #[test]
    fn writes_every_format() {
        let json = r#"{"schema_version":1,"sitevet_version":"0.7.0","start_url":"https://a.com","final_url":"https://a.com",
            "generated_at":"2026-11-24T08:51:00Z","duration_ms":1,"options":{},"score":90,"categories":[],"pages":[],"blocked":[]}"#;
        let report =
            std::sync::Arc::new(serde_json::from_str::<sitevet::AuditReport>(json).unwrap());
        let dir = tempfile::tempdir().unwrap();
        for (format, _, _, ext) in FORMATS {
            let path = dir.path().join(file_name(&report, ext));
            futures::executor::block_on(write_report(report.clone(), format, path.clone()))
                .unwrap();
            let text = std::fs::read_to_string(&path).unwrap();
            match ext {
                "html" => assert!(text.starts_with("<!doctype html>")),
                "md" => assert!(text.contains("https://a.com")),
                _ => assert_eq!(
                    serde_json::from_str::<serde_json::Value>(&text).unwrap()["score"],
                    90
                ),
            }
        }
    }
}
