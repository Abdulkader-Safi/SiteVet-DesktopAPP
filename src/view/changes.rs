//! Changes: what is new and what was fixed between two runs.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sitevet::{FindingRef, ReportDiff};

use super::Ui;
use super::components::*;
use super::theme::{Palette, TextStyles};
use crate::model::format::{count, path_of, signed, time};
use crate::model::history::Site;
use crate::model::report::status_rank;
use crate::view_model::Tab;

/// The same issue on several pages is one row. Failures first, then the most pages.
pub fn by_rule(list: &[FindingRef]) -> Vec<(&FindingRef, usize)> {
    let mut rows: Vec<(&FindingRef, usize)> = Vec::new();
    for f in list {
        match rows.iter_mut().find(|(r, _)| r.rule_id == f.rule_id) {
            Some((worst, n)) => {
                *n += 1;
                if status_rank(f.status) < status_rank(worst.status) {
                    *worst = f;
                }
            }
            None => rows.push((f, 1)),
        }
    }
    rows.sort_by_key(|(f, n)| (status_rank(f.status), std::cmp::Reverse(*n)));
    rows
}

pub fn tab(ui: &Ui, site: &Site) -> AnyElement {
    let (vm, p) = (ui.vm, &ui.p);
    let rerun = |ui: &Ui| {
        secondary("changes-rerun", "Run again", Btn::Small, p)
            .on_click(ui.on(|vm, _, cx| vm.rerun(cx)))
    };
    let Some((a, b, diff)) = vm.changes() else {
        return if vm.changes_between.is_some() {
            empty("Reading the two reports", "", p).into_any_element()
        } else if site.runs.len() == 1 {
            empty(
                "Nothing to compare yet",
                "A run is compared with the last run of the same categories. This is the only one so far.",
                p,
            )
            .child(rerun(ui))
            .into_any_element()
        } else {
            empty(
                "Not compared",
                "No earlier run covers the same categories as this one, or comparing was off.",
                p,
            )
            .child(
                secondary("pick-runs", "Compare other runs", Btn::Small, p)
                    .on_click(ui.on(|vm, _, cx| vm.set_tab(Tab::History, cx))),
            )
            .into_any_element()
        };
    };
    let number = |id| site.run_number(id);
    let before = a
        .and_then(number)
        .map_or("the run before".to_string(), |n| format!("run {n}"));
    let after = number(b).map_or("this run".to_string(), |n| format!("run {n}"));
    let note = a.and_then(|a| site.engine_note(a, b));
    let covers = a.filter(|a| vm.covered(*a) != vm.covered(b)).map(|_| {
        "They covered different categories. Only what both checked is listed, and the scores do not compare."
    });
    let same = diff.new_failures.is_empty() && diff.fixed.is_empty();
    let main = col()
        .gap(px(24.))
        .when(same, |d| {
            d.child(panel(p).child(empty(
                format!("Same issues as {before}"),
                "Nothing was fixed and nothing new came up.",
                p,
            )))
        })
        .when(!same, |d| {
            d.child(list_card(
                ui,
                "new",
                &diff.new_failures,
                p.fail,
                format!("These were not in {before}. Look at them first."),
            ))
            .child(list_card(
                ui,
                "fixed",
                &diff.fixed,
                p.pass,
                format!("Gone since {before}."),
            ))
        });
    let when = |id| {
        site.runs
            .iter()
            .find(|r| r.id == id)
            .map(|r| time::date(&r.started_at))
    };
    let from_date = a
        .and_then(when)
        .unwrap_or(time::date(&diff.baseline.generated_at));
    let to_date = when(b).unwrap_or_default();
    let mut dates = format!("{before}, {from_date}, to {after}, {to_date}");
    dates[..1].make_ascii_uppercase();
    content("changes")
        .children(note.map(|n| banner(p.info, "The checks were updated between these runs", n, p)))
        .children(covers.map(|n| banner(p.warn, "These two runs checked different things", n, p)))
        .child(columns(
            main,
            col()
                .gap(px(24.))
                .child(score_card(ui, &diff, dates, p))
                .child(pages_card(ui, site, b, &diff)),
        ))
        .into_any_element()
}

fn score_card(ui: &Ui, diff: &ReportDiff, dates: String, p: &Palette) -> Div {
    let change = diff.score_change;
    let color = match change {
        0 => p.text,
        1.. => p.pass,
        _ => p.fail,
    };
    let before = diff.baseline.score as i16;
    panel(p)
        .gap(px(12.))
        .p(px(16.))
        .child(
            row()
                .gap(px(16.))
                .child(text(signed(change as i64), color).score_xl())
                .child(
                    col()
                        .flex_1()
                        .min_w_0()
                        .gap(px(4.))
                        .child(text(format!("{before} to {}", before + change), p.text).title())
                        .child(small(dates, p.muted)),
                ),
        )
        .child(
            div().flex().child(
                secondary("other-runs", "Compare other runs", Btn::Small, p)
                    .on_click(ui.on(|vm, _, cx| vm.set_tab(Tab::History, cx))),
            ),
        )
}

fn pages_card(ui: &Ui, site: &Site, b: sitevet::RunId, diff: &ReportDiff) -> Div {
    let (vm, p) = (ui.vm, &ui.p);
    let total = site
        .runs
        .iter()
        .find(|r| r.id == b)
        .map_or(0, |r| r.pages as usize);
    let both = total.saturating_sub(diff.pages_added.len());
    let urls = |name: &'static str, list: &[String]| {
        let open = vm.open.contains(name);
        let shown = if open { list.len() } else { list.len().min(5) };
        let more = list.len() - shown;
        col()
            .children(
                list[..shown]
                    .iter()
                    .map(|u| text(path_of(u), p.muted).mono_small().py(px(2.)).truncate()),
            )
            .when(more > 0, |d| {
                d.child(
                    link(name, format!("Show {more} more"), p)
                        .on_click(ui.on(move |vm, _, cx| vm.toggle_open(name, cx))),
                )
            })
    };
    panel(p).child(card_head("Pages", "", p).pb(px(8.))).child(
        lines()
            .child(key_value("Added", diff.pages_added.len().to_string(), p))
            .child(urls("pages-added", &diff.pages_added))
            .child(key_value(
                "Removed",
                diff.pages_removed.len().to_string(),
                p,
            ))
            .child(urls("pages-removed", &diff.pages_removed))
            .child(key_value("In both runs", both.to_string(), p)),
    )
}

fn list_card(ui: &Ui, word: &'static str, list: &[FindingRef], color: Hsla, sub: String) -> Div {
    let (vm, p) = (ui.vm, &ui.p);
    let rows = by_rule(list);
    let open = vm.open.contains(word);
    let shown = if open { rows.len() } else { rows.len().min(20) };
    let more = rows.len() - shown;
    let fixed = word == "fixed";
    panel(p)
        .child(
            row()
                .gap(px(12.))
                .px(px(16.))
                .child(marker(if list.is_empty() { p.skip } else { color }, 8.))
                .child(
                    card_head(
                        format!("{} {word}", list.len()),
                        if list.is_empty() { String::new() } else { sub },
                        p,
                    )
                    .px_0()
                    .flex_1(),
                ),
        )
        .when(!rows.is_empty(), |d| {
            d.child(
                lines()
                    .children(rows[..shown].iter().enumerate().map(|(ix, (f, n))| {
                        let (rule, url) = (f.rule_id.clone(), f.url.clone());
                        let place = if *n == 1 {
                            path_of(&f.url)
                        } else {
                            count(*n, "page")
                        };
                        let raised = p.bg_raised;
                        // What was fixed has no issue to open, so it opens the page.
                        let latest = vm.changes_between.is_none();
                        press(
                            SharedString::from(format!("{word}-{ix}")),
                            Role::Link,
                            f.title.clone(),
                            p,
                        )
                        .gap(px(12.))
                        .h(px(62.))
                        .border_b_1()
                        .border_color(p.border)
                        .hover(move |s| s.bg(raised))
                        .child(two_lines(
                            text(f.title.clone(), p.text).body_medium(),
                            text(f.rule_id.clone(), p.muted).mono_small(),
                        ))
                        .child(small(place, p.muted).max_w(px(280.)).truncate())
                        .child(icon("chevron-right", 16., p.muted))
                        .on_click(ui.on(move |vm, window, cx| {
                            if fixed || !latest {
                                vm.go_to_page(&url, window, cx);
                            } else {
                                vm.go_to_issue(&rule, window, cx);
                            }
                        }))
                    }))
                    .when(more > 0, |d| {
                        d.child(
                            link(word, format!("Show {more} more"), p)
                                .h(px(36.))
                                .on_click(ui.on(move |vm, _, cx| vm.toggle_open(word, cx))),
                        )
                    }),
            )
        })
}
