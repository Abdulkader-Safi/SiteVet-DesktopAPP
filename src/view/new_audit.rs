//! New audit: the form on the left, what it will do and the button on the right.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::Ui;
use super::components::*;
use super::options::{self, checks_line};
use super::theme::TextStyles;
use crate::model::format::{count, host_of, thousands};
use crate::model::settings::{coverage, has_scored_checks, uses_chrome};
use crate::view_model::form::{FormCheck, Which, problems_line};

/// A form that scrolls beside a panel that stays in view.
pub fn with_panel(id: &'static str, form: impl IntoElement, panel: Div, p: &super::Palette) -> Div {
    div()
        .flex()
        .flex_1()
        .min_h_0()
        .child(content(id).min_w(px(MAIN_MIN)).child(form))
        .child(
            col()
                .id((id, 1usize))
                .w(px(400.))
                .min_w(px(300.))
                .h_full()
                .p(px(24.))
                .pl_0()
                .gap(px(24.))
                .overflow_y_scroll()
                .text_color(p.text)
                .child(panel),
        )
}

pub fn screen(ui: &Ui) -> AnyElement {
    let (vm, p) = (ui.vm, &ui.p);
    let form = &vm.form;
    let check = vm.check_form(ui.cx);
    let site = vm.site_for(&form.start_url.read(ui.cx).value());
    let compare = match site {
        _ if form.several => "Each site is compared with its own last run.".to_string(),
        Some(s) => format!(
            "Shows what was fixed and what is new since run {}.",
            s.runs.len()
        ),
        None => "Shows what was fixed and what is new. This site has no run yet.".into(),
    };
    let kinds = [("One site", false), ("Several sites", true)];
    let body = col()
        .flex_none()
        .gap(px(24.))
        .child(row().gap(px(8.)).children(kinds.map(|(name, several)| {
            filter(name, name, None, form.several == several, p).on_click(ui.on(
                move |vm, _, cx| {
                    vm.form.several = several;
                    vm.form.tried = false;
                    cx.notify();
                },
            ))
        })))
        .child(if form.several {
            sites(ui, &check)
        } else {
            let error = check.address.filter(|_| form.tried);
            col()
                .gap(px(12.))
                .child(text("Site", p.text).title())
                .child(field("Start address", "", error, &form.start_url, ui))
        })
        .child(options::form(ui, Which::Form, form.several, compare));
    col()
        .size_full()
        .child(page_header(
            ui,
            "New audit",
            "Every run is saved to history.",
        ))
        .child(with_panel("new-audit-form", body, summary(ui, &check), p))
        .into_any_element()
}

fn sites(ui: &Ui, check: &FormCheck) -> Div {
    let (vm, p) = (ui.vm, &ui.p);
    let form = &vm.form;
    let error = check.address.filter(|_| form.tried);
    col()
        .gap(px(12.))
        .child(
            row()
                .child(
                    text(
                        if form.sites.is_empty() {
                            "Sites".into()
                        } else {
                            count(form.sites.len(), "site")
                        },
                        p.text,
                    )
                    .title()
                    .flex_1(),
                )
                .when(!form.sites.is_empty(), |d| {
                    d.child(
                        link("clear-sites", "Clear all", p).on_click(ui.on(|vm, _, cx| {
                            vm.form.sites.clear();
                            cx.notify();
                        })),
                    )
                }),
        )
        .child(
            panel(p)
                .when(error.is_some(), |d| d.border_color(p.fail))
                .children(form.sites.iter().enumerate().map(|(i, url)| {
                    let known = vm.site_for(url);
                    line(p)
                        .gap(px(12.))
                        .h(px(48.))
                        .pl(px(16.))
                        .pr(px(8.))
                        .child(
                            text(url.clone(), p.text)
                                .mono()
                                .flex_1()
                                .min_w_0()
                                .truncate(),
                        )
                        .child(small(
                            if known.is_some() {
                                "Last score"
                            } else {
                                "Not audited yet"
                            },
                            p.muted,
                        ))
                        .children(known.map(|s| score_chip(s.latest.score, p)))
                        .child(
                            icon_button(
                                ("remove-site", i),
                                format!("Remove {url}"),
                                "close",
                                32.,
                                p,
                            )
                            .on_click(ui.on(move |vm, _, cx| {
                                vm.form.sites.remove(i);
                                cx.notify();
                            })),
                        )
                }))
                .child(
                    row()
                        .gap(px(12.))
                        .p(px(8.))
                        .child(text_box(&form.paste, false, ui).flex_1())
                        .child(
                            secondary("add-sites", "Add", Btn::Large, p)
                                .on_click(ui.on(|vm, window, cx| vm.add_pasted(window, cx))),
                        ),
                ),
        )
        .children(error.map(|e| small(e, p.fail)))
}

fn summary(ui: &Ui, check: &FormCheck) -> Div {
    let (vm, p) = (ui.vm, &ui.p);
    let form = &vm.form;
    let o = &check.settings.options;
    let bad = |label: &str| {
        check
            .fields
            .iter()
            .any(|(i, _)| crate::view_model::form::FIELDS[*i].label == label)
    };
    let value = |key: &'static str, label: &str, v: String| {
        if bad(label) {
            key_value_in(key, "Not a number", p.fail, p)
        } else {
            key_value(key, v, p)
        }
    };
    let ed = &form.editor;
    let checks = if ed.nothing_picked() {
        key_value_in("Checks", "None picked", p.fail, p)
    } else {
        key_value("Checks", checks_line(ed), p)
    };
    let rendered = match (o.browser, uses_chrome(o)) {
        (false, _) => "No",
        (_, false) => "Yes, not needed",
        _ => "Yes",
    };
    let sites = form.sites.len();
    let changed = ed.changes(&vm.defaults, ui.cx).len();
    let facts = if form.several {
        let urls: Vec<&str> = form.sites.iter().map(String::as_str).collect();
        let parallel = check.settings.sites_at_a_time;
        let takes = vm
            .estimate_ms(&urls, parallel)
            .filter(|_| sites > 0)
            .map(|ms| key_value("Takes", format!("About {} min", ms.div_ceil(60_000)), p));
        lines()
            .child(if sites == 0 {
                key_value_in(
                    "Sites",
                    "None yet",
                    if form.tried { p.fail } else { p.text },
                    p,
                )
            } else {
                key_value("Sites", sites.to_string(), p)
            })
            .child(value("At a time", "Sites at a time", parallel.to_string()))
            .child(checks)
            .child(value(
                "Pages",
                "Max pages",
                format!("Up to {} per site", thousands(o.max_pages as u64)),
            ))
            .child(key_value("Rendered in Chrome", rendered, p))
            .children(takes)
    } else {
        let typed = form.start_url.read(ui.cx).value();
        let site = vm.site_for(&typed);
        let partial = coverage(o).len() < sitevet::categories().len();
        let number = site.map_or(1, |s| s.runs.len() + 1);
        // The last run that covered the same categories is the one it is compared with.
        let like = site.and_then(|s| {
            let at = s
                .runs
                .iter()
                .rposition(|r| vm.covered(r.id) == coverage(o))?;
            Some(at + 1)
        });
        let with = match (check.settings.compare_with_last, site, like) {
            (false, ..) => "Nothing".to_string(),
            (_, None, _) => "No run yet".into(),
            (_, _, Some(n)) => format!("Run {n}"),
            _ if partial => "No run of these yet".into(),
            _ => "No full run yet".into(),
        };
        lines()
            .child(if check.address.is_some() {
                key_value_in(
                    "Site",
                    "Missing",
                    if form.tried { p.fail } else { p.text },
                    p,
                )
            } else {
                key_value(
                    "Site",
                    host_of(&crate::model::format::site_url(&typed).unwrap_or_default())
                        .to_string(),
                    p,
                )
            })
            .child(checks)
            .child(value(
                "Pages",
                "Max pages",
                format!("Up to {}", thousands(o.max_pages as u64)),
            ))
            .child(key_value("Rendered in Chrome", rendered, p))
            .child(key_value(
                "Saved as",
                format!("Run {number}{}", if partial { ", partial" } else { "" }),
                p,
            ))
            .child(key_value("Compared with", with, p))
    };
    let run = if form.several && sites > 1 {
        format!("Run {sites} audits")
    } else {
        "Run audit".into()
    };
    col()
        .gap(px(12.))
        .child(
            panel(p)
                .child(
                    card_head(
                        if form.several {
                            "These audits"
                        } else {
                            "This audit"
                        },
                        "",
                        p,
                    )
                    .pb(px(8.)),
                )
                .child(facts)
                .child(
                    col()
                        .gap(px(12.))
                        .p(px(16.))
                        .pt(px(8.))
                        .child(
                            primary("run", run, Btn::Large, p)
                                .w_full()
                                .when(check.problems > 0, |d| d.opacity(0.5))
                                .on_click(ui.on(|vm, window, cx| vm.run_from_form(window, cx))),
                        )
                        .when(check.problems > 0, |d| {
                            d.child(small(problems_line(check.problems, sites), p.muted))
                        })
                        .when(!has_scored_checks(o) && !ed.nothing_picked(), |d| {
                            d.child(small(
                                "These categories only measure, so this run gets no score.",
                                p.muted,
                            ))
                        })
                        .when(changed > 0, |d| {
                            d.child(
                                secondary("reset-form", "Reset to defaults", Btn::Medium, p)
                                    .w_full()
                                    .on_click(ui.on(|vm, window, cx| vm.reset_form(window, cx))),
                            )
                        }),
                ),
        )
        .child(small(
            match changed {
                0 => "Changes here apply to this audit only.".to_string(),
                n => format!("You changed {} for this audit.", count(n, "setting")),
            },
            p.muted,
        ))
        .child(
            div().flex().child(
                link("edit-defaults", "Edit defaults in Settings", p)
                    .on_click(ui.on(|vm, window, cx| vm.open_settings(window, cx))),
            ),
        )
}
