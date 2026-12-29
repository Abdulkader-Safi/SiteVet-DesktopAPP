//! One audit while it runs, and how it ended.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::Ui;
use super::components::*;
use super::theme::TextStyles;
use crate::model::format::{count, duration_label, host_of, path_of, thousands, time};
use crate::view_model::Screen;
use crate::view_model::runs::{LiveRun, LogLevel, RunStatus, Stage};

const STAGES: [Stage; 4] = [Stage::Find, Stage::Render, Stage::Check, Stage::Save];

/// What to try, for the ways a request to a site usually fails.
pub fn fail_hint(why: &str) -> &'static str {
    let why = why.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| why.contains(w));
    if has(&["history"]) {
        "These results are gone when you leave this screen. Close other copies of SiteVet, then try again."
    } else if has(&["dns", "resolve", "lookup"]) {
        "Check the spelling. If the address is right, the domain may have expired."
    } else if has(&["timed out", "timeout"]) {
        "The server is slow or blocks crawlers. Try again, or give it more time under Advanced options."
    } else if has(&["certificate", "tls", "ssl"]) {
        "The site's certificate is not valid. Browsers will warn visitors too."
    } else if has(&["chrome", "browser"]) {
        "Check that Chrome is installed, or turn off rendered checks."
    } else {
        "Open the address in your browser to see if it works there, then try again."
    }
}

pub fn screen(ui: &Ui, idx: usize) -> AnyElement {
    let (vm, p) = (ui.vm, &ui.p);
    let run = &vm.runs[idx];
    let n = run.run_number();
    let took = duration_label(run.elapsed());
    let sub = match &run.status {
        RunStatus::Queued => "Waiting for a free slot".to_string(),
        RunStatus::Running | RunStatus::Saving => {
            format!("Run {n}, started at {}. {took} so far", run.started_clock)
        }
        RunStatus::Done => format!("Run {n}, took {took}"),
        _ => format!("Started at {}, stopped after {took}", run.started_clock),
    };
    let in_batch = vm.batch.as_ref().is_some_and(|b| b.runs.contains(&idx));
    let head = page_header(ui, host_of(&run.url).to_string(), sub)
        .when(in_batch, |d| {
            d.child(
                secondary("all-sites", "All sites", Btn::Small, p)
                    .on_click(ui.on(|vm, _, cx| vm.go(Screen::Batch, cx))),
            )
        })
        .map(|d| match &run.status {
            RunStatus::Queued => d.child(
                secondary("remove-queued", "Remove", Btn::Small, p)
                    .on_click(ui.on(move |vm, _, cx| vm.remove_queued(idx, cx))),
            ),
            RunStatus::Running => d.child(
                secondary("cancel", "Cancel audit", Btn::Small, p)
                    .on_click(ui.on(move |vm, _, cx| vm.cancel(idx, cx))),
            ),
            // Saving takes a moment and cannot be stopped half way.
            RunStatus::Saving => d,
            RunStatus::Done => d.child(
                primary("open-report", "Open report", Btn::Small, p)
                    .on_click(ui.on(move |vm, _, cx| vm.open_report(idx, cx))),
            ),
            RunStatus::Failed(_) => d
                .child(
                    secondary("try-again", "Try again", Btn::Small, p)
                        .on_click(ui.on(move |vm, _, cx| vm.retry(idx, cx))),
                )
                .child(
                    secondary("change-address", "Change address", Btn::Small, p)
                        .on_click(ui.on(move |vm, window, cx| vm.change_address(idx, window, cx))),
                ),
            RunStatus::Cancelled => d.child(
                secondary("run-again", "Run again", Btn::Small, p)
                    .on_click(ui.on(move |vm, _, cx| vm.retry(idx, cx))),
            ),
        });
    col()
        .size_full()
        .child(head)
        .child(
            col()
                .flex_1()
                .min_h_0()
                .p(px(24.))
                .gap(px(24.))
                .child(status_line(run, ui))
                .child(stages(run, ui))
                .children(notice(run, ui))
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_h_0()
                        .gap(px(24.))
                        .child(activity(run, idx, ui))
                        .child(found(run, ui).w(px(376.)).min_w(px(280.)).self_start()),
                ),
        )
        .into_any_element()
}

/// The page the current step is on, counted from 1.
fn page_of(run: &LiveRun) -> String {
    let (done, total) = run.pages();
    format!(
        "page {} of {}",
        (done + 1).min(total),
        thousands(total as u64)
    )
}

fn status_line(run: &LiveRun, ui: &Ui) -> Div {
    let p = &ui.p;
    let title = match (&run.status, run.stage()) {
        (RunStatus::Queued, _) => "Starts when a slot is free".to_string(),
        (RunStatus::Saving, _) => "Saving to history".into(),
        (RunStatus::Failed(_), _) if run.report.is_some() => "The run could not be saved".into(),
        (RunStatus::Failed(_), _) => "The audit stopped".into(),
        (RunStatus::Cancelled, Stage::Find) => {
            "You cancelled this audit while it was finding pages".into()
        }
        (RunStatus::Cancelled, _) => format!("You cancelled this audit at {}", page_of(run)),
        (RunStatus::Done, _) => done_line(run),
        (_, Stage::Find) => format!("Finding pages, {} so far", run.fetched.len()),
        (_, Stage::Render) => format!("Rendering {} in Chrome", page_of(run)),
        _ => format!("Checking {}", page_of(run)),
    };
    let right = match &run.status {
        RunStatus::Saving => "Almost done".to_string(),
        RunStatus::Done => format!("Saved as run {}", run.run_number()),
        RunStatus::Failed(_) | RunStatus::Cancelled => "No run was saved".into(),
        _ => run.quiet_ms().map_or(String::new(), |ms| match ms / 1000 {
            0 => "Last update just now".into(),
            s => format!("Last update {s} s ago"),
        }),
    };
    row()
        .flex_none()
        .gap(px(12.))
        .child(text(title, p.text).h2().flex_1())
        .child(small(right, p.muted))
}

fn done_line(run: &LiveRun) -> String {
    let Some(r) = &run.report else {
        return "Done".into();
    };
    if !crate::model::settings::has_scored_checks(&r.options) {
        return "Done. This run took measurements only".into();
    }
    let moved = match run.prev {
        Some((n, Some(before))) => match r.score as i64 - before as i64 {
            0 => format!(", same as run {n}"),
            d if d > 0 => format!(", up {} since run {n}", count(d as usize, "point")),
            d => format!(", down {} since run {n}", count(-d as usize, "point")),
        },
        _ => String::new(),
    };
    format!("Done. Score {}{moved}", r.score)
}

fn took(what: String, ms: Option<u64>) -> String {
    match ms {
        Some(ms) => format!("{what} in {}", duration_label(ms)),
        None => what,
    }
}

fn stages(run: &LiveRun, ui: &Ui) -> Div {
    let p = &ui.p;
    let now = run.stage();
    let ended = matches!(run.status, RunStatus::Failed(_) | RunStatus::Cancelled);
    let (at, total) = run.pages();
    let total = thousands(total as u64);
    let renders = run.settings.options_for_run().browser;
    let steps = STAGES.iter().enumerate().map(|(i, &s)| {
        let done = run.status == RunStatus::Done || (s < now && run.status != RunStatus::Queued);
        let current = s == now && !matches!(run.status, RunStatus::Queued | RunStatus::Done);
        let color = match (done, current) {
            (true, _) => p.pass,
            (_, true) if matches!(run.status, RunStatus::Failed(_)) => p.fail,
            (_, true) if run.quiet() || ended => p.warn,
            (_, true) => p.accent_text,
            _ => p.border_strong,
        };
        let name = [
            "Find pages",
            "Render in Chrome",
            "Check pages",
            "Save to history",
        ][i];
        let detail = match s {
            _ if ended && !done && !current => "Not started".to_string(),
            _ if ended && current && s == Stage::Find => {
                format!("{} found", count(run.fetched.len(), "page"))
            }
            _ if ended && current => format!("Stopped at {at} of {total}"),
            Stage::Find if done => {
                let pages = count(run.fetched.len(), "page");
                took(pages, run.crawl_ms)
            }
            Stage::Find if current => format!(
                "{}, {} at a time",
                count(run.fetched.len(), "page"),
                count(run.settings.options.concurrency as usize, "request")
            ),
            Stage::Find => "Waiting for a free slot".into(),
            Stage::Render if !renders => "Off for this audit".into(),
            Stage::Render if done => match run.rendered {
                Some((n, _)) => took(count(n as usize, "page"), run.render_ms),
                None => "Nothing to render".into(),
            },
            Stage::Render if current => format!("{at} of {total} done"),
            Stage::Render => "Starts when all pages are found".into(),
            Stage::Check if done => took(
                count(run.completed.len(), "page"),
                run.checks_from
                    .map(|from| run.elapsed_ms.saturating_sub(from)),
            ),
            Stage::Check if current => format!("{at} of {total} done"),
            Stage::Check if renders => "Starts after rendering".into(),
            Stage::Check => "Starts when all pages are found".into(),
            Stage::Save if done => format!("Saved as run {}", run.run_number()),
            Stage::Save if current => "Writing the report".into(),
            Stage::Save => "Then you can open the report".into(),
        };
        col()
            .flex_1()
            .min_w_0()
            .gap(px(4.))
            .pt(px(12.))
            .border_t_4()
            .border_color(color)
            .child(
                row()
                    .gap(px(8.))
                    .child(
                        text(
                            (i + 1).to_string(),
                            if done || current { color } else { p.muted },
                        )
                        .mono(),
                    )
                    .child(
                        text(name, if done || current { p.text } else { p.muted })
                            .body_medium()
                            .flex_1(),
                    )
                    .when(done, |d| d.child(icon("check", 16., p.pass))),
            )
            .child(small(detail, p.muted))
    });
    div().flex().flex_none().gap(px(12.)).children(steps)
}

fn notice(run: &LiveRun, ui: &Ui) -> Option<Div> {
    let p = &ui.p;
    match &run.status {
        RunStatus::Failed(why) => Some(banner(p.fail, why.clone(), fail_hint(why), p)),
        RunStatus::Cancelled => Some(banner(
            p.warn,
            "Nothing was saved",
            "These results are gone when you leave this screen.",
            p,
        )),
        _ if run.quiet() => {
            let ms = run.quiet_ms().unwrap_or(0);
            Some(banner(
                p.warn,
                format!("No update for {}", duration_label(ms / 1000 * 1000)),
                format!(
                    "{} The last step finished at {}.",
                    run.quiet_hint(),
                    time::clock_ago(ms)
                ),
                p,
            ))
        }
        _ => None,
    }
}

#[derive(Clone)]
enum Line {
    Page {
        url: String,
        detail: String,
        score: Option<u8>,
    },
    Log {
        at: String,
        level: LogLevel,
        text: String,
    },
}

fn activity(run: &LiveRun, idx: usize, ui: &Ui) -> Div {
    let (vm, p) = (ui.vm, ui.p);
    let finding = run.completed.is_empty();
    // A run that stopped before any page has only its log to show.
    let show_log = vm.run_log || (!run.active() && run.fetched.is_empty());
    let pages = if finding {
        run.fetched.len()
    } else {
        run.completed.len()
    };
    let tabs = [
        (
            if finding {
                "Found pages"
            } else {
                "Finished pages"
            },
            false,
            pages,
        ),
        ("Activity log", true, run.log.len()),
    ];
    // Newest first, and only the rows on screen are built.
    // ponytail: copies every line on each repaint, at most 10,000 pages four times a second.
    // Hand the list an index into the view model if that ever shows.
    let lines: Vec<Line> = if show_log {
        let log = run.log.iter().rev();
        log.map(|l| Line::Log {
            at: l.at.clone(),
            level: l.level,
            text: l.text.clone(),
        })
        .collect()
    } else if finding {
        let fetched = run.fetched.iter().rev();
        fetched
            .map(|f| Line::Page {
                url: f.url.clone(),
                detail: match f.status {
                    0 => "No response".into(),
                    s => format!(
                        "{s} in {}",
                        if f.ms < 1000 {
                            format!("{} ms", f.ms)
                        } else {
                            duration_label(f.ms)
                        }
                    ),
                },
                score: None,
            })
            .collect()
    } else {
        let done = run.completed.iter().rev();
        done.map(|(url, score, found)| Line::Page {
            url: url.clone(),
            detail: found.label(),
            score: Some(*score),
        })
        .collect()
    };
    let now = run
        .checking
        .last()
        .filter(|_| !show_log && run.status == RunStatus::Running);
    let more = run.checking.len().saturating_sub(1);
    let height = if show_log { 32. } else { 64. };
    let none = lines.is_empty();
    let list = uniform_list(
        ("activity", show_log as usize),
        lines.len(),
        move |range, _, _| {
            range
                .map(|i| {
                    let row = line(&p).w_full().gap(px(12.)).h(px(height)).px(px(16.));
                    match lines[i].clone() {
                        Line::Page { url, detail, score } => row
                            .child(two_lines(
                                text(path_of(&url), p.text).mono(),
                                small(detail, p.muted),
                            ))
                            .children(score.map(|s| score_chip(s, &p))),
                        Line::Log { at, level, text: t } => {
                            let color = match level {
                                LogLevel::Info => p.text,
                                LogLevel::Warn => p.warn,
                                LogLevel::Fail => p.fail,
                            };
                            row.child(text(at, p.muted).mono_small().flex_none())
                                .child(text(t, color).mono().flex_1().min_w_0().truncate())
                        }
                    }
                })
                .collect::<Vec<_>>()
        },
    );
    col()
        .flex_1()
        .min_w_0()
        .min_h_0()
        .child(
            row()
                .id("run-tabs")
                .role(Role::TabList)
                .flex_none()
                .gap(px(24.))
                .border_b_1()
                .border_color(p.border)
                .children(tabs.map(|(name, log, n)| {
                    tab(name, Some(n), show_log == log, &p).on_click(ui.on(move |vm, _, cx| {
                        vm.run_log = log;
                        cx.notify();
                    }))
                }))
                .child(rest())
                .child(small("Newest first", p.muted))
                .when(show_log, |d| {
                    // The log can be long, so it is put together on the click.
                    d.child(
                        secondary("copy-log", "Copy log", Btn::Small, &p).on_click(ui.on(
                            move |vm, _, cx| {
                                let text = vm.runs[idx].log_text();
                                cx.write_to_clipboard(ClipboardItem::new_string(text));
                            },
                        )),
                    )
                }),
        )
        .children(now.map(|url| {
            let also = if more > 0 {
                format!(" and {more} more")
            } else {
                String::new()
            };
            line(&p)
                .gap(px(12.))
                .h(px(41.))
                .px(px(16.))
                .child(marker(p.info, 8.))
                .child(small(format!("Checking {}{also}", path_of(url)), p.text).truncate())
        }))
        .child(if none {
            let what = if matches!(run.status, RunStatus::Running) {
                "Waiting for the first page"
            } else {
                "Nothing here"
            };
            empty(what, "", &p).into_any_element()
        } else {
            list.flex_1().min_h_0().into_any_element()
        })
}

fn found(run: &LiveRun, ui: &Ui) -> Div {
    let p = &ui.p;
    let over = !run.active();
    let color = |n: u32, c: Hsla| if n == 0 { p.text } else { c };
    let count_of = |n: u32, word: &'static str, c: Hsla| {
        col()
            .flex_1()
            .child(text(thousands(n as u64), color(n, c)).h2())
            .child(small(word, p.muted))
    };
    let checks = format!(
        "{} of {} checks done.",
        thousands(run.checks_done as u64),
        thousands(run.checks_total as u64)
    );
    let failed = match run.failed_fetches {
        0 => String::new(),
        n => format!(" {} failed.", count(n as usize, "request")),
    };
    let note = match &run.status {
        RunStatus::Done => {
            let changes = run.report.as_ref().and_then(|r| r.changes.as_ref());
            match (changes, run.prev) {
                (Some(c), Some((n, _))) => format!(
                    "{} fixed and {} new since run {n}.",
                    count(c.fixed.len(), "issue"),
                    c.new_failures.len()
                ),
                _ => format!(
                    "All {} checks are done.",
                    thousands(run.checks_total as u64)
                ),
            }
        }
        RunStatus::Failed(_) | RunStatus::Cancelled if run.checks_done == 0 => {
            "Nothing was checked.".into()
        }
        RunStatus::Failed(_) | RunStatus::Cancelled => checks,
        RunStatus::Saving => format!(
            "All {} checks are done.",
            thousands(run.checks_total as u64)
        ),
        _ if run.checks_total == 0 => {
            format!("Results appear in step 3, once the pages are found.{failed}")
        }
        _ => format!("{checks} You can open the full report when the audit ends.{failed}"),
    };
    panel(p)
        .gap(px(12.))
        .p(px(16.))
        .child(text(if over { "Found" } else { "Found so far" }, p.text).title())
        .child(
            div()
                .flex()
                .gap(px(12.))
                .child(count_of(run.fail, "failures", p.fail))
                .child(count_of(run.warn, "warnings", p.warn))
                .child(count_of(run.pass, "passed", p.text)),
        )
        .child(small(note, p.muted))
}
