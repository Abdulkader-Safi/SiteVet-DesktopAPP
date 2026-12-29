//! Site-wide: findings and tables about how the pages fit together.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sitevet::{AuditReport, Metric, Status};

use super::components::*;
use super::pages::passed_row;
use super::{Ui, finding, measurements};
use crate::model::format::count;
use crate::model::report::{is_table, status_rank};
use crate::view_model::report::SiteFilter;

/// Tables short enough for the side column. Everything else needs the width.
const SHORT: [&str; 5] = [
    "agentic-browsing/checklist",
    "site/click-depth",
    "site/tech-stack",
    "site/orphans",
    "site/sitemap-not-crawlable",
];

pub fn tab(ui: &Ui, r: &AuditReport) -> AnyElement {
    let (vm, p) = (ui.vm, &ui.p);
    let (mut to_fix, passed): (Vec<_>, Vec<_>) = r
        .site
        .findings
        .iter()
        .partition(|f| f.finding.status != Status::Pass);
    to_fix.sort_by_key(|f| status_rank(f.finding.status));
    let metrics: Vec<&Metric> = r.site.metrics.iter().collect();
    if to_fix.is_empty() && passed.is_empty() && metrics.is_empty() {
        return empty(
            "No site-wide checks in this run",
            "They need the whole site, so runs that skip Core SEO, Content, Links and Crawlability leave them out.",
            p,
        )
        .child(
            secondary("run-everything", "Run all categories", Btn::Small, p)
                .on_click(ui.on(|vm, _, cx| vm.run_everything(cx))),
        )
        .into_any_element();
    }
    let filters = [
        (
            "All",
            SiteFilter::All,
            to_fix.len() + metrics.len() + passed.len(),
        ),
        ("To fix", SiteFilter::ToFix, to_fix.len()),
        ("Measurements", SiteFilter::Measurements, metrics.len()),
        ("Passed", SiteFilter::Passed, passed.len()),
    ];
    let on = |f: SiteFilter| vm.site_filter == SiteFilter::All || vm.site_filter == f;
    let (side, wide): (Vec<&Metric>, Vec<&Metric>) = metrics
        .iter()
        .partition(|m| !is_table(m) || SHORT.contains(&m.id.as_str()));
    let nothing = |t: &'static str| panel(p).child(empty(t, "", p));

    let main = col()
        .gap(px(24.))
        .when(on(SiteFilter::ToFix), |d| {
            d.child(
                col()
                    .gap(px(12.))
                    .child(heading(
                        "To fix",
                        "Findings about how pages fit together. They are on the Issues tab too.",
                        p,
                    ))
                    .when(to_fix.is_empty(), |d| d.child(nothing("Nothing to fix")))
                    .children(to_fix.iter().enumerate().map(|(ix, f)| {
                        let rule = f.finding.rule_id.clone();
                        finding::card(("site", ix), &f.finding, "", p).when(
                            !f.urls.is_empty(),
                            |d| {
                                d.child(
                                    row()
                                        .gap(px(6.))
                                        .pt(px(12.))
                                        .border_t_1()
                                        .border_color(p.border)
                                        .child(small(
                                            format!("On {}.", count(f.urls.len(), "page")),
                                            p.muted,
                                        ))
                                        .child(
                                            link(("site-issue", ix), "See the issue", p).on_click(
                                                ui.on(move |vm, window, cx| {
                                                    vm.go_to_issue(&rule, window, cx)
                                                }),
                                            ),
                                        ),
                                )
                            },
                        )
                    })),
            )
        })
        .when(on(SiteFilter::Measurements) && !metrics.is_empty(), |d| {
            d.child(
                col()
                    .gap(px(12.))
                    .child(heading(
                        "Measurements",
                        "Numbers about the whole site. They never change the score.",
                        p,
                    ))
                    .children(
                        wide.iter()
                            .map(|m| measurements::table_card("site-", m, ui)),
                    ),
            )
        })
        .when(on(SiteFilter::Passed), |d| {
            d.child(
                col()
                    .gap(px(12.))
                    .child(heading("Passed", count(passed.len(), "site-wide check"), p))
                    .when(!passed.is_empty(), |d| {
                        d.child(panel(p).children(passed.iter().map(|f| passed_row(&f.finding, p))))
                    }),
            )
        });
    let with_side = on(SiteFilter::Measurements) && !side.is_empty();
    content(("site-wide", vm.site_filter as usize))
        .child(
            row()
                .flex_none()
                .gap(px(8.))
                .children(filters.map(|(name, f, n)| {
                    filter(name, name, Some(n), vm.site_filter == f, p)
                        .on_click(ui.on(move |vm, _, cx| vm.set_site_filter(f, cx)))
                })),
        )
        .child(if with_side {
            let cards = measurements::cards("site-", &side, ui);
            columns(
                main,
                col()
                    .gap(px(16.))
                    .children(cards.into_iter().map(|(_, c)| c)),
            )
        } else {
            main.flex_none()
        })
        .into_any_element()
}
