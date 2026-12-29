//! Overview: what to fix first, the categories, and the score with what is behind it.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sitevet::{AuditReport, Metric, MetricBody, Status};

use super::Ui;
use super::components::*;
use super::issues::issue_row;
use super::theme::TextStyles;
use crate::model::format::{count, duration_label, path_of, thousands, time};
use crate::model::history::Site;
use crate::model::report::{
    Issue, PageFilter, cell_text, fix_first_line, not_rendered, site_table, totals,
};
use crate::model::settings::{
    category_name, coverage, has_scored_checks, join_names, partial_label,
};
use crate::view_model::Tab;

/// Issues under "Fix these first".
const FIRST: usize = 5;

pub fn band_word(score: u8) -> &'static str {
    match score {
        90.. => "Good",
        50.. => "Fair",
        _ => "Poor",
    }
}

pub fn tab(ui: &Ui, site: &Site, list: &[Issue]) -> AnyElement {
    let r = &site.latest;
    content("overview")
        .children(top_banner(ui, site))
        .child(columns(
            col()
                .gap(px(24.))
                .child(fix_first(ui, site, list))
                .child(categories(ui, r)),
            col()
                .gap(px(24.))
                .child(score_card(ui, site))
                .children(since_card(ui, site))
                .children(agents_card(ui, r))
                .children(not_measured(ui, r)),
        ))
        .into_any_element()
}

/// Grey blocks where the cards will be, while history loads.
pub fn loading(ui: &Ui) -> impl IntoElement + use<> {
    let p = &ui.p;
    let card = |rows: usize| {
        panel(p)
            .p(px(16.))
            .gap(px(16.))
            .child(div().w(px(180.)).h(px(16.)).bg(p.bg_raised))
            .children((0..rows).map(|_| div().w_full().h(px(28.)).bg(p.bg_raised)))
    };
    content("loading").child(columns(
        col().gap(px(24.)).child(card(5)).child(card(9)),
        col().gap(px(24.)).child(card(3)).child(card(2)),
    ))
}

fn top_banner(ui: &Ui, site: &Site) -> Option<Div> {
    let p = &ui.p;
    let r = &site.latest;
    let all = |ui: &Ui| {
        secondary("run-everything", "Run all categories", Btn::Small, p)
            .on_click(ui.on(|vm, _, cx| vm.run_everything(cx)))
    };
    if !has_scored_checks(&r.options) {
        let names = join_names(&coverage(&r.options));
        return Some(
            banner(
                p.info,
                "This run has measurements but no score",
                format!(
                    "{names}: only counts, no pass or fail checks. Open a page to read its values."
                ),
                p,
            )
            .child(all(ui)),
        );
    }
    if let Some(part) = partial_label(&r.options) {
        let ran = coverage(&r.options).len();
        let not_like = match ui.vm.last_full_run(site) {
            Some((n, run)) => format!(
                ", so it is not comparable with run {n} ({}, all categories).",
                run.score
            ),
            None => " and says nothing about the rest of the site.".into(),
        };
        return Some(
            banner(
                p.info,
                format!(
                    "This run checked {ran} of {} categories",
                    sitevet::categories().len()
                ),
                format!("The score covers {part}{not_like}"),
                p,
            )
            .child(all(ui)),
        );
    }
    (site.runs.len() == 1).then(|| {
        banner(
            p.info,
            "This is the first audit of this site",
            "Run it again after you fix something, and the Changes tab will show what improved.",
            p,
        )
    })
}

fn fix_first(ui: &Ui, site: &Site, list: &[Issue]) -> Div {
    let p = &ui.p;
    let r = &site.latest;
    let to_fix: Vec<&Issue> = list
        .iter()
        .filter(|i| matches!(i.status, Status::Fail | Status::Warn))
        .collect();
    if !has_scored_checks(&r.options) {
        return panel(p)
            .child(card_head(
                "Nothing to pass or fail",
                "This run only took measurements.",
                p,
            ))
            .child(
                div().px(px(16.)).pb(px(16.)).flex().child(
                    secondary("see-pages", "See the pages", Btn::Small, p)
                        .on_click(ui.on(|vm, _, cx| vm.set_tab(Tab::Pages, cx))),
                ),
            );
    }
    if to_fix.is_empty() {
        let (pass, ..) = totals(r);
        let fixed = r.changes.as_ref().map_or(0, |c| c.fixed.len());
        let mut message = format!(
            "{} passed on {}.",
            count(pass as usize, "check"),
            count(r.pages.len(), "page")
        );
        if fixed > 0 {
            message.push_str(&format!(
                " {} fixed since the run before.",
                count(fixed, "issue")
            ));
        }
        return panel(p)
            .child(card_head(
                "Nothing to fix",
                "No failures and no warnings.",
                p,
            ))
            .child(
                empty("Every check passed", message, p).when(fixed > 0, |d| {
                    d.child(
                        secondary("see-fixed", "See what was fixed", Btn::Small, p)
                            .on_click(ui.on(|vm, _, cx| vm.set_tab(Tab::Changes, cx))),
                    )
                }),
            );
    }
    panel(p)
        .child(
            card_head("Fix these first", fix_first_line(r, list), p)
                .border_b_1()
                .border_color(p.border)
                .child(
                    secondary(
                        "all-issues",
                        format!("See all {}", count(to_fix.len(), "issue")),
                        Btn::Small,
                        p,
                    )
                    .on_click(ui.on(|vm, _, cx| vm.go_to_issues(PageFilter::All, None, cx))),
                ),
        )
        .children(to_fix.iter().take(FIRST).enumerate().map(|(ix, i)| {
            let rule = i.rule_id.to_string();
            issue_row(ix, i, false, p)
                .on_click(ui.on(move |vm, window, cx| vm.go_to_issue(&rule, window, cx)))
        }))
}

fn categories(ui: &Ui, r: &AuditReport) -> Div {
    let p = &ui.p;
    let mut rows: Vec<_> = r
        .categories
        .iter()
        .filter(|c| c.pass + c.warn + c.fail > 0)
        .collect();
    rows.sort_by_key(|c| {
        (
            std::cmp::Reverse((c.fail, c.warn)),
            c.score,
            category_name(&c.category),
        )
    });
    let with_issues = rows.iter().filter(|c| c.fail + c.warn > 0).count();
    let all_open = ui.vm.open.contains("categories");
    // Clean categories fold into one line. A site with nothing to fix still shows a few.
    let shown = if all_open {
        rows.len()
    } else {
        with_issues.max(5).min(rows.len())
    };
    let hidden = rows.len() - shown;
    let not_run = sitevet::categories().len() - coverage(&r.options).len();
    let measured: Vec<&str> = coverage(&r.options)
        .into_iter()
        .filter(|id| !rows.iter().any(|c| c.category == *id))
        .collect();
    let sub = match (not_run, with_issues) {
        _ if rows.is_empty() => format!("{}, no checks.", count(measured.len(), "category")),
        (1.., _) => "Only the categories picked for this run.".to_string(),
        (0, 0) => format!("All {} scored categories passed.", rows.len()),
        _ => "Most failures first, then most warnings.".into(),
    };
    let number =
        |t: String, w: f32, color: Hsla| text(t, color).mono().w(px(w)).flex_none().text_right();
    let head = |t: &'static str, w: f32| small(t, p.muted).w(px(w)).flex_none().text_right();
    let zero = |n: u32, color: Hsla| if n == 0 { p.muted } else { color };
    let note = |t: String| {
        line(p)
            .h(px(41.))
            .gap(px(8.))
            .child(small(t, p.muted).flex_1())
    };

    panel(p).child(card_head("Categories", sub, p)).child(
        lines()
            .when(!rows.is_empty(), |d| {
                d.child(
                    line(p)
                        .gap(px(16.))
                        .h(px(32.))
                        .child(small("Category", p.muted).flex_1())
                        .child(head("Fail", 64.))
                        .child(head("Warn", 64.))
                        .child(head("Passed", 72.))
                        .child(head("Score", 72.))
                        .child(div().w(px(16.))),
                )
            })
            .children(rows[..shown].iter().map(|c| {
                let id = c.category.clone();
                let name = category_name(&c.category);
                let raised = p.bg_raised;
                press(
                    SharedString::from(format!("category-{id}")),
                    Role::Button,
                    name.clone(),
                    p,
                )
                .gap(px(16.))
                .h(px(41.))
                .border_b_1()
                .border_color(p.border)
                .hover(move |s| s.bg(raised))
                .child(text(name, p.text).body().flex_1())
                .child(number(thousands(c.fail as u64), 64., zero(c.fail, p.fail)))
                .child(number(thousands(c.warn as u64), 64., zero(c.warn, p.warn)))
                .child(number(thousands(c.pass as u64), 72., p.muted))
                .child(
                    row()
                        .w(px(72.))
                        .flex_none()
                        .justify_end()
                        .child(score_chip(c.score, p)),
                )
                .child(icon("chevron-right", 16., p.muted))
                .on_click(ui.on(move |vm, _, cx| {
                    vm.go_to_issues(PageFilter::All, Some(id.clone()), cx);
                }))
            }))
            .when(hidden > 0 || all_open, |d| {
                let what = match (all_open, with_issues) {
                    (true, _) => String::new(),
                    (_, 0) => format!("{hidden} more with nothing to fix"),
                    _ => format!("{} with nothing to fix", count(hidden, "more category")),
                };
                let label = if all_open { "Show fewer" } else { "Show them" };
                d.child(
                    note(what).child(
                        link("more-categories", label, p)
                            .on_click(ui.on(|vm, _, cx| vm.toggle_open("categories", cx))),
                    ),
                )
            })
            .when(!measured.is_empty(), |d| {
                let has = if measured.len() == 1 { "has" } else { "have" };
                d.child(
                    note(format!(
                        "{} {has} measurements only in this run.",
                        join_names(&measured)
                    ))
                    .child(
                        link("see-measurements", "See measurements", p).on_click(ui.on(
                            |vm, _, cx| {
                                vm.set_detail(
                                    crate::view_model::report::DetailTab::Measurements,
                                    cx,
                                );
                                vm.set_tab(Tab::Pages, cx);
                            },
                        )),
                    ),
                )
            })
            .when(not_run > 0, |d| {
                let was = if not_run == 1 { "was" } else { "were" };
                d.child(note(format!(
                    "{} {was} not picked for this run",
                    count(not_run, "category")
                )))
            }),
    )
}

fn score_line(site: &Site) -> String {
    let r = &site.latest;
    if !has_scored_checks(&r.options) {
        return "Nothing in this run is scored".into();
    }
    let Some(c) = &r.changes else {
        return match site.runs.len() {
            1 => "First run, nothing to compare yet".into(),
            _ => "Not compared, no earlier run covers these categories".into(),
        };
    };
    let since = match c.baseline.run_id.and_then(|id| site.run_number(id)) {
        Some(n) => format!("run {n}"),
        None => time::date(&c.baseline.generated_at),
    };
    let points = |n: i16| count(n as usize, "point");
    match c.score_change {
        0 => format!("Same score as {since}"),
        n if n > 0 => format!("{} up since {since}", points(n)),
        n => format!("{} down since {since}", points(-n)),
    }
}

fn score_card(ui: &Ui, site: &Site) -> Div {
    let p = &ui.p;
    let r = &site.latest;
    let (pass, warn, fail) = totals(r);
    let scored = has_scored_checks(&r.options);
    let checks = pass + warn + fail;
    let bands = [
        (0u8, 50., "0 poor"),
        (50, 40., "50 fair"),
        (90, 10., "90 good"),
    ];
    let here = if r.score >= 90 {
        2
    } else {
        usize::from(r.score >= 50)
    };
    let word = match (scored, partial_label(&r.options)) {
        (false, _) => "No score".to_string(),
        (_, Some(_)) => format!("{}, partial run", band_word(r.score)),
        _ => band_word(r.score).into(),
    };
    let tally = |id: &'static str, n: u32, word: &'static str, color: Hsla| {
        press(id, Role::Button, format!("{n} {word}"), p)
            .flex_1()
            .child(
                col()
                    .child(text(thousands(n as u64), if n == 0 { p.text } else { color }).h2())
                    .child(small(word, p.muted)),
            )
    };
    panel(p)
        .p(px(16.))
        .gap(px(16.))
        .child(
            row()
                .gap(px(16.))
                .child(if scored {
                    text(r.score.to_string(), p.band(r.score)).score_xl()
                } else {
                    text("None", p.muted).display()
                })
                .child(
                    col()
                        .flex_1()
                        .min_w_0()
                        .gap(px(4.))
                        .child(text(word, if scored { p.band(r.score) } else { p.text }).title())
                        .child(small(score_line(site), p.muted)),
                ),
        )
        .when(scored, |d| {
            d.child(
                div()
                    .flex()
                    .gap(px(2.))
                    .children(bands.iter().enumerate().map(|(i, (from, share, label))| {
                        let color = p.band(*from);
                        col()
                            .gap(px(6.))
                            .flex_grow(*share)
                            .flex_basis(px(0.))
                            // The narrow band still has to hold its label.
                            .min_w(px(56.))
                            .child(div().h(px(6.)).bg(if i == here {
                                color
                            } else {
                                color.opacity(0.25)
                            }))
                            .child(
                                small(*label, if i == here { p.text } else { p.muted })
                                    .whitespace_nowrap(),
                            )
                    })),
            )
            .child(
                div()
                    .flex()
                    .gap(px(12.))
                    .pt(px(12.))
                    .border_t_1()
                    .border_color(p.border)
                    .child(
                        tally("fails", fail, "failures", p.fail).on_click(
                            ui.on(|vm, _, cx| vm.go_to_issues(PageFilter::Fail, None, cx)),
                        ),
                    )
                    .child(
                        tally("warns", warn, "warnings", p.warn).on_click(
                            ui.on(|vm, _, cx| vm.go_to_issues(PageFilter::Warn, None, cx)),
                        ),
                    )
                    .child(
                        col()
                            .flex_1()
                            .child(text(thousands(pass as u64), p.text).h2())
                            .child(small("passed", p.muted)),
                    ),
            )
            .when(r.score >= 80 && fail > 0, |d| {
                d.child(small(
                    format!(
                        "Most of the {} passed, so {} the score very little. Read both.",
                        count(checks as usize, "check"),
                        match fail {
                            1 => "1 failure moves".to_string(),
                            n => format!("{} failures move", thousands(n as u64)),
                        }
                    ),
                    p.muted,
                ))
            })
        })
        .child(
            col()
                .border_t_1()
                .border_color(p.border)
                .child(key_value("Checks run", thousands(checks as u64), p))
                .child(key_value(
                    "Pages checked",
                    thousands(r.pages.len() as u64),
                    p,
                ))
                .child(key_value("Time taken", duration_label(r.duration_ms), p)),
        )
}

fn since_card(ui: &Ui, site: &Site) -> Option<Div> {
    let p = &ui.p;
    let c = site.latest.changes.as_ref()?;
    let title = match c.baseline.run_id.and_then(|id| site.run_number(id)) {
        Some(n) => format!("Since run {n}"),
        None => "Since the run before".into(),
    };
    let issues = |n: usize| {
        if n == 0 {
            "None".to_string()
        } else {
            count(n, "issue")
        }
    };
    let some = |n: usize, color: Hsla| if n == 0 { p.text } else { color };
    Some(
        panel(p)
            .child(
                card_head(title, time::date(&c.baseline.generated_at), p).child(
                    link("see-changes", "See changes", p)
                        .on_click(ui.on(|vm, _, cx| vm.set_tab(Tab::Changes, cx))),
                ),
            )
            .child(
                lines()
                    .child(key_value_in(
                        "Fixed",
                        issues(c.fixed.len()),
                        some(c.fixed.len(), p.pass),
                        p,
                    ))
                    .child(key_value_in(
                        "New",
                        issues(c.new_failures.len()),
                        some(c.new_failures.len(), p.fail),
                        p,
                    ))
                    .child(key_value("Pages added", c.pages_added.len().to_string(), p))
                    .child(key_value(
                        "Pages removed",
                        c.pages_removed.len().to_string(),
                        p,
                    )),
            ),
    )
}

fn site_value<'a>(r: &'a AuditReport, id: &str) -> Option<(&'a Metric, String)> {
    let m = r.site.metrics.iter().find(|m| m.id == id)?;
    match &m.body {
        MetricBody::Value { value: Some(v), .. } => Some((m, cell_text(v))),
        _ => None,
    }
}

fn agents_card(ui: &Ui, r: &AuditReport) -> Option<Div> {
    let p = &ui.p;
    let rows = site_table(r, "agentic-browsing/checklist");
    if rows.is_empty() {
        return None;
    }
    let sub = site_value(r, "agentic-browsing/checks-passed")
        .map_or(String::new(), |(_, v)| format!("{v} checks passed"));
    Some(
        panel(p)
            .child(card_head("Ready for AI agents", sub, p))
            .child(lines().children(rows.into_iter().map(|r| {
                let mut cells = r.into_iter();
                let (name, result) = (
                    cells.next().unwrap_or_default(),
                    cells.next().unwrap_or_default(),
                );
                let color = match result.to_lowercase() {
                    s if s.starts_with("pass") => p.pass,
                    s if s.starts_with("fail") => p.fail,
                    s if s.starts_with("warn") || s.starts_with("needs") => p.warn,
                    _ => p.skip,
                };
                line(p)
                    .gap(px(12.))
                    .py(px(8.))
                    .child(marker(color, 8.))
                    .child(
                        col()
                            .flex_1()
                            .min_w_0()
                            .gap(px(2.))
                            .child(text(name, p.text).small_medium())
                            .children(
                                cells
                                    .next()
                                    .filter(|d| !d.is_empty())
                                    .map(|d| small(d, p.muted)),
                            ),
                    )
                    .child(text(result, p.text).small_medium().flex_none())
            }))),
    )
}

fn not_measured(ui: &Ui, r: &AuditReport) -> Option<Div> {
    let p = &ui.p;
    let pages = not_rendered(r);
    if pages.is_empty() {
        return None;
    }
    let more = pages.len().saturating_sub(5);
    Some(
        panel(p)
            .child(card_head(
                format!("Not measured on {}", count(pages.len(), "page")),
                "Chrome could not render them, so they have no speed or accessibility results.",
                p,
            ))
            .child(
                lines()
                    .children(pages.iter().take(5).enumerate().map(|(i, page)| {
                        let url = page.url.clone();
                        let path = path_of(&page.url);
                        press(("not-rendered", i), Role::Link, path.clone(), p)
                            .h(px(36.))
                            .border_b_1()
                            .border_color(p.border)
                            .child(text(path, p.text).mono().flex_1().min_w_0().truncate())
                            .hover(|s| s.underline())
                            .on_click(ui.on(move |vm, window, cx| vm.go_to_page(&url, window, cx)))
                    }))
                    .when(more > 0, |d| {
                        d.child(small(format!("and {more} more"), p.muted).py(px(8.)))
                    }),
            ),
    )
}
