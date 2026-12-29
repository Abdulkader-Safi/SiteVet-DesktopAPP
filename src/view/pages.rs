//! Pages: the crawl's pages on the left, what to fix, measurements and passed checks of one on
//! the right.

use std::collections::HashMap;

use gpui_kit::base::SelectableText;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sitevet::{AuditReport, Finding, PageResult, Status};

use super::components::*;
use super::issues::{category_select, list_pane, nothing};
use super::theme::{Palette, TextStyles};
use super::{Ui, finding, measurements};
use crate::model::format::{count, duration_label, path_of};
use crate::model::report::{
    Counts, Issue, PageFilter, PageSort, did_not_answer, finding_text, not_rendered, status_rank,
};
use crate::model::settings::category_name;
use crate::view_model::menu::Menu;
use crate::view_model::report::{DetailTab, MetricFilter};

/// Passed checks before "Show 83 more".
const PASSED: usize = 20;

/// One 64px line of the list. Owned, since the list draws rows after this frame's borrows end.
#[derive(Clone)]
enum Line {
    Site(usize),
    Page {
        url: String,
        detail: String,
        score: Option<u8>,
        active: bool,
    },
    Clean(usize, String),
}

pub fn tab(ui: &Ui, r: &AuditReport, issues: &[Issue]) -> AnyElement {
    let (vm, p) = (ui.vm, &ui.p);
    let category = vm.category.as_deref();
    let inside = category.is_some();
    let list = vm.page_list(r, ui.cx);
    let taken = |f: PageFilter| list.iter().filter(|(_, n)| f.takes(*n, inside)).count();
    let last = if inside {
        PageFilter::Info
    } else {
        PageFilter::Clean
    };
    let filters = [
        ("All", PageFilter::All),
        ("Fail", PageFilter::Fail),
        ("Warn", PageFilter::Warn),
        (if inside { "Info" } else { "Clean" }, last),
    ];
    let site_issues = vm.site_row(issues, ui.cx);
    // Inside a category, pages with nothing in it fold into one line at the end.
    let clean = if inside && vm.page_filter == PageFilter::All {
        list.iter()
            .filter(|(_, n)| !PageFilter::All.takes(*n, true))
            .count()
    } else {
        0
    };
    let show_clean = vm.open.contains("clean-pages");
    let shown: Vec<&(&PageResult, Counts)> = list
        .iter()
        .filter(|(_, n)| vm.page_filter.takes(*n, inside) || (clean > 0 && show_clean))
        .collect();
    let page = vm
        .page
        .as_deref()
        .and_then(|url| shown.iter().find(|(p, _)| p.url == url))
        .or(shown.first().filter(|_| site_issues.is_empty()))
        .map(|(p, _)| *p);

    let unmeasured: Vec<&str> = not_rendered(r).iter().map(|p| p.url.as_str()).collect();
    let mut lines: Vec<Line> = Vec::new();
    if !site_issues.is_empty() {
        lines.push(Line::Site(site_issues.len()));
    }
    lines.extend(shown.iter().map(|(p, n)| {
        let mut detail = match category {
            _ if did_not_answer(p) => "No response, 0 checks".to_string(),
            Some(c) if n.fail + n.warn == 0 && n.info > 0 => {
                format!("{} info in {}", n.info, category_name(c))
            }
            _ => n.label(),
        };
        if unmeasured.contains(&p.url.as_str()) {
            detail.push_str(", not rendered");
        }
        Line::Page {
            url: p.url.clone(),
            detail,
            score: (!did_not_answer(p)).then_some(p.score),
            active: page.is_some_and(|open| open.url == p.url),
        }
    }));
    if clean > 0 && !show_clean {
        lines.push(Line::Clean(
            clean,
            category_name(category.unwrap_or_default()),
        ));
    }

    let sort = match vm.page_sort {
        // "Lowest score" in the menu. The counts beside it can be long.
        PageSort::Lowest => "Lowest",
        PageSort::Path => "Path",
    };
    let tools = col()
        .child(
            row()
                .flex_wrap()
                .gap(px(4.))
                .children(filters.map(|(name, f)| {
                    filter(name, name, Some(taken(f)), vm.page_filter == f, p)
                        .on_click(ui.on(move |vm, _, cx| vm.set_page_filter(f, cx)))
                }))
                .child(select(Menu::PageSort, sort, ui).flex_1().min_w(px(100.))),
        )
        .child(
            row()
                .gap(px(8.))
                .child(search(&vm.page_search, Some("/"), ui))
                .child(category_select(ui)),
        );
    let query = vm.page_search.read(ui.cx).value();
    let body = col()
        .flex_1()
        .min_h_0()
        .children(category.map(|c| {
            row()
                .flex_none()
                .gap(px(12.))
                .px(px(16.))
                .py(px(12.))
                .bg(p.accent_tint)
                .border_b_1()
                .border_color(p.border)
                .child(small(format!("Showing {} only", category_name(c)), p.text).flex_1())
                .child(
                    link("clear-category", "Clear filter", p)
                        .on_click(ui.on(|vm, _, cx| vm.set_category(None, cx))),
                )
        }))
        .child(if lines.is_empty() {
            nothing(ui, "page", query.trim(), r.pages.len()).into_any_element()
        } else {
            page_rows(ui, lines, page.is_none())
        });
    div()
        .flex()
        .flex_1()
        .min_h_0()
        .child(list_pane(tools, body, p))
        .child(match page {
            Some(page) => detail(ui, page, issues),
            None if !site_issues.is_empty() => site_detail(ui, &site_issues),
            None => empty(
                "No page selected",
                "Pick a page to see what to fix on it.",
                p,
            )
            .into_any_element(),
        })
        .into_any_element()
}

/// A crawl can hold 10,000 pages, so only the rows on screen are built.
fn page_rows(ui: &Ui, lines: Vec<Line>, site_open: bool) -> AnyElement {
    let p = ui.p;
    let vm = ui.handle.clone();
    let list = uniform_list("page-list", lines.len(), move |range, _, _| {
        range
            .map(|ix| {
                let vm = vm.clone();
                match lines[ix].clone() {
                    Line::Site(n) => list_row(("page", ix), "Site-wide", site_open, &p)
                        .child(two_lines(
                            text("Site-wide", p.text).body_medium(),
                            small("Findings about the whole site", p.muted),
                        ))
                        .child(small(count(n, "issue"), p.muted))
                        .on_click(move |_, _, cx| vm.update(cx, |vm, cx| vm.show_site_row(cx))),
                    Line::Page {
                        url,
                        detail,
                        score,
                        active,
                    } => {
                        let path = path_of(&url);
                        list_row(("page", ix), path.clone(), active, &p)
                            .child(two_lines(text(path, p.text).mono(), small(detail, p.muted)))
                            .child(match score {
                                Some(s) => score_chip(s, &p),
                                None => no_score(&p),
                            })
                            .on_click(move |_, _, cx| {
                                vm.update(cx, |vm, cx| vm.show_page(&url, cx))
                            })
                    }
                    Line::Clean(n, name) => list_row(("page", ix), "Show clean pages", false, &p)
                        .child(
                            small(
                                format!(
                                    "{} {} nothing to fix in {name}",
                                    count(n, "page"),
                                    if n == 1 { "has" } else { "have" }
                                ),
                                p.muted,
                            )
                            .flex_1(),
                        )
                        .child(text("Show them", p.accent_text).small_medium())
                        .on_click(move |_, _, cx| {
                            vm.update(cx, |vm, cx| vm.toggle_open("clean-pages", cx));
                        }),
                }
            })
            .collect::<Vec<_>>()
    });
    list.flex_1().min_h_0().into_any_element()
}

fn site_detail(ui: &Ui, issues: &[&Issue]) -> AnyElement {
    let p = &ui.p;
    content("site-row")
        .gap(px(16.))
        .child(heading(
            "Site-wide",
            "These findings are about how the pages fit together, so they belong to the site and not to one page.",
            p,
        ))
        .children(issues.iter().enumerate().map(|(ix, i)| {
            let on = if i.pages == 0 { None } else { Some(i.pages) };
            finding::card(("site-finding", ix), i.finding, "", p).children(on.map(|n| {
                let rule = i.rule_id.to_string();
                row()
                    .gap(px(6.))
                    .pt(px(12.))
                    .border_t_1()
                    .border_color(p.border)
                    .child(small(format!("On {}.", count(n, "page")), p.muted))
                    .child(
                        link(("see-issue", ix), "See the issue", p)
                            .on_click(ui.on(move |vm, window, cx| vm.go_to_issue(&rule, window, cx))),
                    )
            }))
        }))
        .into_any_element()
}

fn fact(name: &'static str, value: String, p: &Palette) -> Div {
    row()
        .gap(px(6.))
        .child(small(name, p.muted))
        .child(text(value, p.text).small_medium())
}

fn detail(ui: &Ui, page: &PageResult, issues: &[Issue]) -> AnyElement {
    let (vm, p) = (ui.vm, &ui.p);
    let dead = did_not_answer(page);
    let in_category = |f: &&Finding| vm.category.as_deref().is_none_or(|c| f.category == c);
    let mut open: Vec<&Finding> = page
        .findings
        .iter()
        .filter(|f| f.status != Status::Pass)
        .filter(in_category)
        .collect();
    open.sort_by_key(|f| status_rank(f.status));
    let to_fix = open
        .iter()
        .filter(|f| matches!(f.status, Status::Fail | Status::Warn))
        .count();
    let passed = page
        .findings
        .iter()
        .filter(|f| f.status == Status::Pass)
        .count();
    let tabs = [
        (DetailTab::ToFix, "To fix", to_fix),
        (DetailTab::Measurements, "Measurements", page.metrics.len()),
        (DetailTab::Passed, "Passed", passed),
    ];
    let copy: Vec<String> = open[..to_fix]
        .iter()
        .map(|f| finding_text(f, &page.url))
        .collect();
    let url = page.url.clone();
    let head = row()
        .flex_none()
        .flex_wrap()
        .gap(px(12.))
        .child(if dead {
            no_score(p)
        } else {
            score_chip(page.score, p)
        })
        .child(
            rest_wrapping()
                .h2()
                .text_color(p.text)
                .child(SelectableText::new("path", path_of(&page.url))),
        )
        .when(to_fix > 1, |d| {
            d.child(
                secondary("copy-all", format!("Copy all {to_fix}"), Btn::Small, p)
                    .on_click(copies(copy.join("\n\n"))),
            )
        })
        .child(
            secondary("open-page", "Open page", Btn::Small, p)
                .on_click(move |_, _, cx| cx.open_url(&url)),
        );
    let status = if page.status == 0 {
        "None".into()
    } else {
        page.status.to_string()
    };
    let facts = row()
        .flex_none()
        .flex_wrap()
        .gap(px(24.))
        .child(fact("Status", status, p))
        .child(fact("Clicks from home", page.depth.to_string(), p))
        .when(!dead, |d| {
            d.child(fact("Response", duration_label(page.response_ms), p))
                .child(fact(
                    "Size",
                    format!("{} KB", page.html_bytes.div_ceil(1024)),
                    p,
                ))
        });
    // Keyed by page and tab, so each opens scrolled to its top.
    let id = SharedString::from(format!("page-{}-{}", page.url, vm.detail as u8));
    let shell = content(id).gap(px(16.)).child(head).child(facts);
    if dead {
        let why = page
            .error
            .clone()
            .unwrap_or_else(|| "The request failed.".into());
        return shell
            .child(banner(
                p.fail,
                "This page did not answer",
                format!(
                    "{}. Nothing on it was checked. Open it in your browser to see if it works there.",
                    why.trim_end_matches('.')
                ),
                p,
            ))
            .into_any_element();
    }
    shell
        .child(
            row()
                .id("page-tabs")
                .role(Role::TabList)
                .flex_none()
                .gap(px(24.))
                .border_b_1()
                .border_color(p.border)
                .children(tabs.map(|(t, name, n)| {
                    tab_button(name, n, vm.detail == t, p)
                        .on_click(ui.on(move |vm, _, cx| vm.set_detail(t, cx)))
                })),
        )
        .map(|d| match vm.detail {
            DetailTab::ToFix => to_fix_tab(d, ui, page, &open, to_fix, issues),
            DetailTab::Measurements => measurements_tab(d, ui, page),
            DetailTab::Passed => passed_tab(d, ui, page),
        })
        .into_any_element()
}

fn tab_button(name: &'static str, n: usize, active: bool, p: &Palette) -> Stateful<Div> {
    super::components::tab(name, Some(n), active, p)
}

fn to_fix_tab(
    d: Stateful<Div>,
    ui: &Ui,
    page: &PageResult,
    open: &[&Finding],
    to_fix: usize,
    issues: &[Issue],
) -> Stateful<Div> {
    let (vm, p) = (ui.vm, &ui.p);
    let on: HashMap<&str, usize> = issues.iter().map(|i| (i.rule_id, i.pages)).collect();
    let notes = open.len() - to_fix;
    let show_notes = vm.open.contains("page-info") || (to_fix == 0 && vm.category.is_some());
    let shown = if show_notes { open.len() } else { to_fix };
    d.when(to_fix == 0, |d| {
        let what = match &vm.category {
            Some(c) => format!("No failures or warnings in {}.", category_name(c)),
            None => "No failures or warnings on this page.".into(),
        };
        d.child(panel(p).flex_none().child(empty("Nothing to fix", what, p)))
    })
    .children(open[..shown].iter().enumerate().map(|(ix, f)| {
        let others = on
            .get(f.rule_id.as_str())
            .copied()
            .unwrap_or(1)
            .saturating_sub(1);
        finding::card(("finding", ix), f, &page.url, p)
            .child(finding::also_on(ix, &f.rule_id, others, ui))
    }))
    .when(notes > 0 && shown == to_fix, |d| {
        d.child(
            link(
                "page-info",
                format!("Show {}", count(notes, "info note")),
                p,
            )
            .on_click(ui.on(|vm, _, cx| vm.toggle_open("page-info", cx))),
        )
    })
}

fn detail_select(ui: &Ui) -> Div {
    let name = match &ui.vm.detail_category {
        Some(c) => category_name(c),
        None => "All categories".into(),
    };
    select(Menu::DetailCategory, name, ui).w(px(180.))
}

fn measurements_tab(d: Stateful<Div>, ui: &Ui, page: &PageResult) -> Stateful<Div> {
    let (vm, p) = (ui.vm, &ui.p);
    let mine: Vec<_> = page
        .metrics
        .iter()
        .filter(|m| {
            vm.detail_category
                .as_deref()
                .is_none_or(|c| m.category == c)
        })
        .collect();
    let filters = [
        ("All", MetricFilter::All),
        ("Needs a look", MetricFilter::NeedsALook),
        ("Values", MetricFilter::Values),
        ("Tables", MetricFilter::Tables),
    ];
    let shown: Vec<_> = mine
        .iter()
        .filter(|m| vm.metric_filter.takes(m))
        .copied()
        .collect();
    let empty_card =
        |title: &'static str, why: &'static str| panel(p).flex_none().child(empty(title, why, p));
    d.child(
        row()
            .flex_none()
            .gap(px(8.))
            .children(filters.map(|(name, f)| {
                let n = mine.iter().filter(|m| f.takes(m)).count();
                filter(name, name, Some(n), vm.metric_filter == f, p)
                    .on_click(ui.on(move |vm, _, cx| vm.set_metric_filter(f, cx)))
            }))
            .child(rest())
            .child(detail_select(ui)),
    )
    .child(match (shown.is_empty(), vm.metric_filter) {
        (false, _) => measurements::two_columns(measurements::cards("page-", &shown, ui)),
        (_, MetricFilter::NeedsALook) => empty_card(
            "Nothing needs a look",
            "Every measurement here is in its good range.",
        ),
        (_, MetricFilter::Tables) => empty_card("No tables", "This page has values only."),
        _ => empty_card("No measurements", "Nothing here was measured in this run."),
    })
}

fn passed_tab(d: Stateful<Div>, ui: &Ui, page: &PageResult) -> Stateful<Div> {
    let (vm, p) = (ui.vm, &ui.p);
    let query = vm.passed_search.read(ui.cx).value().trim().to_lowercase();
    let rows: Vec<&Finding> = page
        .findings
        .iter()
        .filter(|f| f.status == Status::Pass)
        .filter(|f| {
            vm.detail_category
                .as_deref()
                .is_none_or(|c| f.category == c)
        })
        .filter(|f| f.title.to_lowercase().contains(&query) || f.rule_id.contains(&query))
        .collect();
    let shown = if vm.open.contains("page-passed") {
        rows.len()
    } else {
        rows.len().min(PASSED)
    };
    let more = rows.len() - shown;
    d.child(
        row()
            .flex_none()
            .gap(px(8.))
            .child(search(&vm.passed_search, None, ui))
            .child(detail_select(ui)),
    )
    .child(if rows.is_empty() {
        panel(p).flex_none().child(empty(
            "No passed check here",
            "Try another search or category.",
            p,
        ))
    } else {
        panel(p)
            .flex_none()
            .children(rows[..shown].iter().map(|f| passed_row(f, p)))
            .when(more > 0, |d| {
                d.child(
                    link("more-passed", format!("Show {more} more"), p)
                        .h(px(40.))
                        .px(px(16.))
                        .on_click(ui.on(|vm, _, cx| vm.toggle_open("page-passed", cx))),
                )
            })
    })
}

pub fn passed_row(f: &Finding, p: &Palette) -> Div {
    line(p)
        .gap(px(12.))
        .h(px(56.))
        .px(px(16.))
        .child(row().w(px(62.)).flex_none().child(badge(f.status, p)))
        .child(two_lines(
            text(f.title.clone(), p.text).body_medium(),
            small(f.message.clone(), p.muted),
        ))
        .child(text(f.rule_id.clone(), p.muted).mono_small().flex_none())
}
