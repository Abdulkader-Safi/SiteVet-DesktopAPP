//! Several sites at once. The ones that need a decision stay on top.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::Ui;
use super::components::*;
use super::running::fail_hint;
use super::theme::TextStyles;
use crate::model::format::{count, duration_label, host_of, signed};
use crate::model::report::{Counts, totals};
use crate::model::settings::has_scored_checks;
use crate::view_model::Screen;
use crate::view_model::runs::{LiveRun, RunStatus, Stage};

pub fn screen(ui: &Ui) -> AnyElement {
    let (vm, p) = (ui.vm, &ui.p);
    let Some(batch) = &vm.batch else {
        return empty("No audits running", "", p).into_any_element();
    };
    let of = |f: fn(&LiveRun) -> bool| -> Vec<usize> {
        batch
            .runs
            .iter()
            .copied()
            .filter(|&i| f(&vm.runs[i]))
            .collect()
    };
    let needs = of(|r| matches!(r.status, RunStatus::Failed(_) | RunStatus::Cancelled));
    let running = of(|r| matches!(r.status, RunStatus::Running | RunStatus::Saving));
    let waiting = of(|r| r.status == RunStatus::Queued);
    let done = of(|r| r.status == RunStatus::Done);
    let total = batch.runs.len();
    let over = running.is_empty() && waiting.is_empty();

    let took = vm.batch_ms();
    let left: Vec<&str> = waiting.iter().map(|&i| vm.runs[i].url.as_str()).collect();
    let left_ms = vm.estimate_ms(&left, batch.parallel).unwrap_or(0)
        + running
            .iter()
            .map(|&i| {
                let r = &vm.runs[i];
                let usual = vm.estimate_ms(&[r.url.as_str()], 1).unwrap_or(0);
                usual.saturating_sub(r.elapsed())
            })
            .max()
            .unwrap_or(0);
    let sub = if over {
        format!(
            "Started at {}, took {}",
            batch.started_clock,
            duration_label(took)
        )
    } else {
        let about = match left_ms {
            0 => String::new(),
            ms => format!(", about {} min left", ms.div_ceil(60_000)),
        };
        format!(
            "Started at {}. {} so far{about}",
            batch.started_clock,
            duration_label(took)
        )
    };
    let title = match needs.len() {
        0 => format!("{} of {} done", done.len(), count(total, "site")),
        1 => format!(
            "{} of {} done, 1 needs you",
            done.len(),
            count(total, "site")
        ),
        n => format!(
            "{} of {} done, {n} need you",
            done.len(),
            count(total, "site")
        ),
    };
    let line = if over {
        let (warn, fail) = done
            .iter()
            .filter_map(|&i| vm.runs[i].report.as_ref())
            .map(|r| totals(r))
            .fold((0, 0), |(w, f), (_, warn, fail)| (w + warn, f + fail));
        format!(
            "{fail} fail and {warn} warn across {}",
            count(done.len(), "site")
        )
    } else {
        format!(
            "{} at a time. One failed site does not stop the others.",
            match batch.parallel {
                1 => "1 site runs".to_string(),
                n => format!("{n} sites run"),
            }
        )
    };
    let progress: f32 = batch
        .runs
        .iter()
        .map(|&i| {
            if vm.runs[i].active() {
                vm.runs[i].fraction()
            } else {
                1.
            }
        })
        .sum::<f32>()
        / total.max(1) as f32;
    let group = |name: &'static str, ids: Vec<usize>, color: Hsla| {
        (!ids.is_empty()).then(|| {
            col()
                .flex_none()
                .child(
                    row()
                        .gap(px(8.))
                        .h(px(32.))
                        .child(text(name, color).title())
                        .child(small(count(ids.len(), "site"), p.muted)),
                )
                .child(panel(p).children(ids.into_iter().map(|i| queue_row(ui, i))))
        })
    };
    col()
        .size_full()
        .child(page_header(ui, count(total, "site"), sub).map(|d| {
            if over {
                d.child(
                    secondary("new-from-batch", "New audit", Btn::Small, p)
                        .on_click(ui.on(|vm, window, cx| vm.new_audit(window, cx))),
                )
            } else {
                d.child(
                    secondary("cancel-all", "Cancel all", Btn::Small, p)
                        .on_click(ui.on(|vm, _, cx| vm.cancel_all(cx))),
                )
            }
        }))
        .child(
            content("batch")
                .child(
                    col()
                        .flex_none()
                        .gap(px(12.))
                        .child(heading(title, line, p))
                        .child(bar(
                            progress,
                            if over { p.pass } else { p.accent_text },
                            6.,
                            p,
                        )),
                )
                .children(group("Needs you", needs, p.fail))
                .children(group("Running", running, p.text))
                .children(group("Waiting", waiting, p.text))
                .children(group("Done", done, p.text)),
        )
        .into_any_element()
}

fn queue_row(ui: &Ui, idx: usize) -> Stateful<Div> {
    let (vm, p) = (ui.vm, &ui.p);
    let r = &vm.runs[idx];
    let site = vm.site_for(&r.url);
    let last = || match site {
        Some(s) => {
            let (_, warn, fail) = totals(&s.latest);
            let n = Counts {
                fail: fail as usize,
                warn: warn as usize,
                ..Default::default()
            };
            format!("{} last time", n.label())
        }
        None => "First audit of this site".into(),
    };
    let (at, total) = r.pages();
    let (detail, color) = match &r.status {
        RunStatus::Failed(why) => {
            let hint = fail_hint(why)
                .split(". ")
                .next()
                .unwrap_or_default()
                .trim_end_matches('.');
            (format!("{}. {hint}.", why.trim_end_matches('.')), p.fail)
        }
        RunStatus::Cancelled => (
            format!("You cancelled this one at page {at} of {total}."),
            p.muted,
        ),
        _ if r.quiet() => {
            let ms = r.quiet_ms().unwrap_or(0) / 1000 * 1000;
            (
                format!("No update for {}. {}", duration_label(ms), r.quiet_hint()),
                p.warn,
            )
        }
        RunStatus::Done => (
            format!(
                "{}, {}",
                count(r.completed.len(), "page"),
                Counts {
                    fail: r.fail as usize,
                    warn: r.warn as usize,
                    ..Default::default()
                }
                .label()
            ),
            p.muted,
        ),
        _ => (last(), p.muted),
    };
    let (status, mark) = match (&r.status, r.stage()) {
        (RunStatus::Failed(_), _) => ("Stopped", p.fail),
        (RunStatus::Cancelled, _) => ("Cancelled", p.warn),
        (RunStatus::Queued, _) => ("Starts when a slot is free", p.skip),
        (RunStatus::Done, _) => ("Done", p.pass),
        (RunStatus::Saving, _) => ("Saving to history", p.info),
        (_, Stage::Find) => ("Finding pages", p.info),
        (_, Stage::Render) => ("Rendering in Chrome", p.info),
        _ => ("Checking pages", p.info),
    };
    let pages = match &r.status {
        RunStatus::Running if r.stage() == Stage::Find => format!("{at} so far"),
        RunStatus::Running => format!("{at} of {total}"),
        _ => String::new(),
    };
    let score = r.report.as_ref().filter(|_| r.status == RunStatus::Done);
    let change = match (score, r.prev) {
        (None, _) => String::new(),
        (Some(_), None) => "First run".into(),
        (Some(rep), Some((n, Some(before)))) => match rep.score as i64 - before as i64 {
            0 => "No change".into(),
            d => format!("{} since run {n}", signed(d)),
        },
        _ => "Not compared".into(),
    };
    let small_button =
        |id: &'static str, name: &'static str| secondary((id, idx), name, Btn::Small, p);
    let action = match &r.status {
        RunStatus::Failed(_) | RunStatus::Cancelled => small_button("retry", "Try again")
            .on_click(ui.inside(move |vm, _, cx| vm.retry(idx, cx)))
            .into_any_element(),
        RunStatus::Queued => small_button("remove", "Remove")
            .on_click(ui.inside(move |vm, _, cx| vm.remove_queued(idx, cx)))
            .into_any_element(),
        RunStatus::Running => small_button("cancel", "Cancel")
            .on_click(ui.inside(move |vm, _, cx| vm.cancel(idx, cx)))
            .into_any_element(),
        RunStatus::Saving => div().into_any_element(),
        RunStatus::Done => small_button("report", "Open report")
            .on_click(ui.inside(move |vm, _, cx| vm.open_report(idx, cx)))
            .into_any_element(),
    };
    let moving = matches!(
        r.status,
        RunStatus::Running | RunStatus::Saving | RunStatus::Done
    );
    let host = host_of(&r.url).to_string();
    let raised = p.bg_raised;
    press(("queue", idx), Role::Button, host.clone(), p)
        .gap(px(24.))
        .h(px(64.))
        .px(px(16.))
        .border_b_1()
        .border_color(p.border)
        .hover(move |s| s.bg(raised))
        .child(two_lines(text(host, p.text).mono(), small(detail, color)))
        .child(
            col()
                .flex_none()
                .w(px(240.))
                .gap(px(6.))
                .child(
                    row()
                        .gap(px(8.))
                        .child(marker(mark, 8.))
                        .child(text(status, p.text).small_medium().flex_1())
                        .child(small(pages, p.muted)),
                )
                .when(moving, |d| {
                    let c = if r.status == RunStatus::Done {
                        p.pass
                    } else {
                        p.accent_text
                    };
                    d.child(bar(r.fraction(), c, 4., p))
                }),
        )
        .child(
            row()
                .flex_none()
                .w(px(64.))
                .justify_end()
                .children(score.map(|rep| {
                    if has_scored_checks(&rep.options) {
                        score_chip(rep.score, p)
                    } else {
                        no_score(p)
                    }
                })),
        )
        .child(small(change, p.muted).flex_none().w(px(120.)))
        .child(row().flex_none().w(px(112.)).justify_end().child(action))
        .on_click(ui.on(move |vm, _, cx| vm.go(Screen::Running(idx), cx)))
}
