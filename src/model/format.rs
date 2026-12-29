//! Addresses, times and numbers as the app writes them.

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

/// The address to audit for what was typed, with `https://` added when it is missing. `None`
/// when it is not a website address.
pub fn site_url(typed: &str) -> Option<String> {
    let typed = typed.trim();
    if typed.is_empty() || typed.contains(char::is_whitespace) {
        return None;
    }
    let url = if typed.contains("://") {
        typed.to_string()
    } else {
        format!("https://{typed}")
    };
    let parsed = url::Url::parse(&url).ok()?;
    let host = parsed.host_str()?;
    // The address is kept in history and in exported reports, so it must not hold a password.
    let ok = matches!(parsed.scheme(), "http" | "https")
        && parsed.username().is_empty()
        && parsed.password().is_none()
        && (host == "localhost" || host.contains(['.', ':']));
    ok.then_some(url)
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

    /// `13 Nov 2026 at 14:39`
    pub fn date_time(rfc3339: &str) -> String {
        local(rfc3339).map_or_else(
            || rfc3339.to_string(),
            |z| z.strftime("%-d %b %Y at %H:%M").to_string(),
        )
    }

    /// `13 Nov 2026`
    pub fn date(rfc3339: &str) -> String {
        date_as(rfc3339, "%-d %b %Y")
    }

    /// `13 Nov`, for chart labels.
    pub fn short_date(rfc3339: &str) -> String {
        date_as(rfc3339, "%-d %b")
    }

    /// `2026-11-13`, for file names.
    pub fn iso_date(rfc3339: &str) -> String {
        date_as(rfc3339, "%Y-%m-%d")
    }

    fn date_as(rfc3339: &str, format: &str) -> String {
        local(rfc3339).map_or_else(|| rfc3339.to_string(), |z| z.strftime(format).to_string())
    }

    /// `14:53:07`, `ms_ago` milliseconds before now.
    pub fn clock_ago(ms_ago: u64) -> String {
        let at = Timestamp::now().as_second() - (ms_ago / 1000) as i64;
        Timestamp::from_second(at).map_or_else(
            |_| String::new(),
            |t| {
                t.to_zoned_datetime(TimeZone::system())
                    .strftime("%H:%M:%S")
                    .to_string()
            },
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

/// `2.4 s`, `41 s`, `2 min 14 s`.
pub fn duration_label(ms: u64) -> String {
    match ms {
        ..10_000 => format!("{:.1} s", ms as f64 / 1000.0),
        10_000..60_000 => format!("{} s", ms / 1000),
        _ => format!("{} min {} s", ms / 60_000, ms / 1000 % 60),
    }
}

/// `1 page`, `1,204 pages`, `3 categories`.
pub fn count(n: usize, noun: &str) -> String {
    let number = thousands(n as u64);
    match noun.strip_suffix("ry") {
        _ if n == 1 => format!("{number} {noun}"),
        Some(stem) => format!("{number} {stem}ries"),
        None => format!("{number} {noun}s"),
    }
}

/// `Core SEO, Links and Content`
pub fn join_and(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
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

/// `+17`, `-2`, `0`
pub fn signed(n: i64) -> String {
    if n > 0 {
        format!("+{n}")
    } else {
        n.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(site_url(" a.com/x ").as_deref(), Some("https://a.com/x"));
        assert_eq!(
            site_url("http://localhost:3000").as_deref(),
            Some("http://localhost:3000")
        );
        for bad in [
            "",
            "example",
            "a b.com",
            "ftp://a.com",
            "https://",
            "https://me:pw@a.com",
        ] {
            assert_eq!(site_url(bad), None, "{bad}");
        }
        assert_eq!(thousands(13156), "13,156");
        assert_eq!(thousands(100), "100");
        assert_eq!(signed(0), "0");
        assert_eq!(signed(17), "+17");
        assert_eq!(duration_label(189_400), "3 min 9 s");
        assert_eq!(duration_label(38_200), "38 s");
        assert_eq!(duration_label(2_440), "2.4 s");
        assert_eq!(count(1, "page"), "1 page");
        assert_eq!(count(1204, "page"), "1,204 pages");
        let names = ["A", "B", "C"].map(String::from);
        assert_eq!(join_and(&names), "A, B and C");
        assert_eq!(join_and(&names[..1]), "A");
        assert_eq!(time::date("not a date"), "not a date");
    }
}
