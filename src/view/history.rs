//! History: the score of every run, two runs side by side, and the list of runs.

use std::collections::HashMap;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sitevet::{FindingRef, RunId, RunSummary};

use super::Ui;
use super::changes::by_rule;
use super::components::*;
use super::theme::{Appearance, Palette, TextStyles};
use crate::model::format::{count, signed, time};
use crate::model::history::Site;
use crate::model::report::totals;
use crate::model::settings::{category_name, coverage, has_scored_checks};
use crate::view_model::Delete;
use crate::view_model::menu::Menu;
use crate::view_model::report::Range;

/// The score a run needs for "Good".
const GOOD: f32 = 90.;

pub fn tab(ui: &Ui, site: &Site) -> AnyElement {
    let p = &ui.p;
    let one = site.runs.len() == 1;
    let main = col().gap(px(24.)).child(stats(ui, site)).map(|d| {
        if one {
            d.child(
                panel(p).child(
                    empty(
                        "One run so far",
                        "Audit this site again to see the score move and to compare two runs.",
                        p,
                    )
                    .child(
                        secondary("history-rerun", "Run again", Btn::Small, p)
                            .on_click(ui.on(|vm, _, cx| vm.rerun(cx))),
                    ),
                ),
            )
        } else {
            d.child(score_card(ui, site))
                .children(compare_card(ui, site))
        }
    });
    content("history")
        .child(columns(
            main,
            col()
                .gap(px(24.))
                .child(runs_card(ui, site))
                .children(between_card(ui, site)),
        ))
        .into_any_element()
}

fn stats(ui: &Ui, site: &Site) -> Div {
    let (vm, p) = (ui.vm, &ui.p);
    let (first, last) = (&site.runs[0], site.latest_run());
    let days = time::days_between(&first.started_at, &last.started_at);
    let like = vm.covered(first.id) == vm.covered(last.id);
    let diff = (site.runs.len() > 1)
        .then(|| vm.diff(first.id, last.id))
        .flatten();
    let known = |n: Option<usize>| n.map_or("None".to_string(), |n| n.to_string());
    let (fixed, new) = (
        diff.as_ref().map(|d| d.fixed.len()),
        diff.as_ref().map(|d| d.new_failures.len()),
    );
    let some = |n: Option<usize>, color: Hsla| if n.unwrap_or(0) > 0 { color } else { p.text };
    let change = if like {
        signed(last.score as i64 - first.score as i64)
    } else {
        "None".into()
    };
    let cells = [
        (
            last.score.to_string(),
            format!("Latest, run {}", site.runs.len()),
            p.text,
        ),
        (first.score.to_string(), "First, run 1".into(), p.text),
        (
            change,
            "Change in points".into(),
            match last.score as i64 - first.score as i64 {
                _ if !like => p.text,
                0 => p.text,
                1.. => p.pass,
                _ => p.fail,
            },
        ),
        (
            site.runs.len().to_string(),
            match days {
                0 => "Runs in one day".into(),
                n => format!("Runs in {}", count(n as usize, "day")),
            },
            p.text,
        ),
        (
            known(fixed),
            "Fixed since run 1".into(),
            some(fixed, p.pass),
        ),
        (known(new), "New since run 1".into(), some(new, p.fail)),
    ];
    panel(p)
        .flex_row()
        .flex_wrap()
        .children(cells.into_iter().map(|(value, name, color)| {
            col()
                .flex_1()
                .min_w(px(116.))
                .gap(px(2.))
                .p(px(16.))
                .child(text(value, color).h2())
                .child(small(name, p.muted))
        }))
}

struct Point {
    number: usize,
    score: u8,
    date: String,
    /// "Run 4, 28 Oct 2026", "2 down from run 3", "12 fail, 230 warn, 100 pages".
    tip: [String; 3],
}

/// The runs on the chart: those that can be compared by score.
fn points(ui: &Ui, site: &Site) -> Vec<Point> {
    let vm = ui.vm;
    let full = coverage(&Default::default());
    // Full runs when there are any, else runs like the latest one.
    let any_full = site.runs.iter().any(|r| vm.covered(r.id) == full);
    let want = if any_full {
        full
    } else {
        vm.covered(site.latest_run().id)
    };
    let limit = match vm.range {
        Range::All => i64::MAX,
        Range::Days30 => 30,
        Range::Days90 => 90,
    };
    let mut out: Vec<Point> = Vec::new();
    for (i, r) in site.runs.iter().enumerate() {
        let report = vm.reports.get(&r.id);
        let score = match &vm.metric {
            None => (vm.covered(r.id) == want).then_some(r.score),
            Some(c) => report
                .and_then(|rep| rep.categories.iter().find(|s| &s.category == c))
                .map(|s| s.score),
        };
        let Some(score) = score else { continue };
        if time::age_days(&r.started_at) > limit {
            continue;
        }
        let moved = match out.last() {
            None => "First on this line".to_string(),
            Some(prev) => match score as i64 - prev.score as i64 {
                0 => format!("Same as run {}", prev.number),
                n if n > 0 => format!("{n} up from run {}", prev.number),
                n => format!("{} down from run {}", -n, prev.number),
            },
        };
        let pages = count(r.pages as usize, "page");
        let found = match report {
            Some(rep) => {
                let (_, warn, fail) = totals(rep);
                format!("{fail} fail, {warn} warn, {pages}")
            }
            None => pages,
        };
        out.push(Point {
            number: i + 1,
            score,
            date: time::short_date(&r.started_at),
            tip: [
                format!("Run {}, {}", i + 1, time::date(&r.started_at)),
                moved,
                found,
            ],
        });
    }
    out
}

fn score_card(ui: &Ui, site: &Site) -> Div {
    let (vm, p) = (ui.vm, &ui.p);
    let points = points(ui, site);
    let name = vm
        .metric
        .as_deref()
        .map_or("Overall".to_string(), category_name);
    let title = match &vm.metric {
        Some(c) => format!("{} score by run", category_name(c)),
        None => "Score by run".into(),
    };
    let total = site.runs.len();
    let moved = match (points.first(), points.last()) {
        (Some(a), Some(b)) if points.len() > 1 => {
            let n = b.score as i64 - a.score as i64;
            match n {
                0 => ", same score as the first one.".to_string(),
                n if n > 0 => format!(", up {} since the first one.", count(n as usize, "point")),
                n => format!(
                    ", down {} since the first one.",
                    count(-n as usize, "point")
                ),
            }
        }
        _ => ".".into(),
    };
    let sub = match vm.range {
        Range::Days30 => format!("{} in the last 30 days{moved}", count(points.len(), "run")),
        Range::Days90 => format!("{} in the last 90 days{moved}", count(points.len(), "run")),
        Range::All if points.len() < total => {
            let out = total - points.len();
            let are = if out == 1 { "is" } else { "are" };
            format!(
                "{}{moved} {} checked other categories and {are} not on this line.",
                count(points.len(), "run"),
                count(out, "run")
            )
        }
        Range::All => format!("{}{moved}", count(total, "run")),
    };
    let ranges = [
        ("All runs", Range::All),
        ("30 days", Range::Days30),
        ("90 days", Range::Days90),
    ];
    panel(p)
        .child(
            card_head(title, sub, p)
                .child(select(Menu::Metric, name, ui).w(px(180.)))
                .children(ranges.map(|(name, r)| {
                    filter(name, name, None, vm.range == r, p)
                        .on_click(ui.on(move |vm, _, cx| vm.set_range(r, cx)))
                })),
        )
        .child(if points.is_empty() {
            let title = if vm.loading.is_empty() {
                "No runs to show"
            } else {
                "Reading the reports"
            };
            empty(title, "", p).h(px(248.))
        } else {
            chart(points, p)
        })
}

/// A run's numbers, beside the mouse.
struct Tip([String; 3], u8);

impl Render for Tip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = cx.global::<Appearance>().pal;
        let [run, moved, found] = self.0.clone();
        col()
            .gap(px(4.))
            .p(px(12.))
            .bg(p.bg_raised)
            .border_1()
            .border_color(p.border_strong)
            .child(small(run, p.muted))
            .child(
                row()
                    .gap(px(8.))
                    .child(text(self.1.to_string(), p.text).h2())
                    .child(small(moved, p.text)),
            )
            .child(small(found, p.muted))
    }
}

fn chart(points: Vec<Point>, p: &Palette) -> Div {
    let lowest = points.iter().map(|p| p.score).min().unwrap_or(60);
    let floor = (lowest / 10 * 10).min(60) as f32;
    let step = if floor < 40. { 20 } else { 10 };
    // 0 at the top of the plot, 1 at the bottom.
    let y = move |score: f32| (100. - score) / (100. - floor);
    let n = points.len();
    let x = move |i: usize| {
        if n == 1 {
            0.5
        } else {
            i as f32 / (n - 1) as f32
        }
    };
    let at: Vec<(f32, f32)> = points
        .iter()
        .enumerate()
        .map(|(i, p)| (x(i), y(p.score as f32)))
        .collect();
    let stroke = p.accent_text;
    let hair = p.border_strong;
    // Labels that would run into each other leave some out, never the last.
    let every = n.div_ceil(10);
    let labelled = move |i: usize| (n - 1 - i).is_multiple_of(every);

    let grid = (floor as i32..=100).step_by(step).map(|v| {
        div()
            .absolute()
            .left(px(-36.))
            .right_0()
            .top(relative(y(v as f32)))
            .child(
                div()
                    .absolute()
                    .left(px(36.))
                    .right_0()
                    .top_0()
                    .h(px(1.))
                    .bg(p.border),
            )
            .child(
                text(v.to_string(), p.muted)
                    .mono_small()
                    .absolute()
                    .left_0()
                    .top(px(-8.)),
            )
    });
    let good = div()
        .absolute()
        .left_0()
        .right_0()
        .top(relative(y(GOOD)))
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .top_0()
                .h(px(1.))
                .bg(p.pass),
        )
        .child({
            // On the side of the line the first runs are not on, clear of the first score.
            let above = at.iter().take(2).all(|(_, fy)| *fy >= y(GOOD));
            let label = small("Good, 90 and up", p.pass)
                .absolute()
                .left(px(if at[0].1 < y(GOOD - 6.) { 64. } else { 8. }));
            if above {
                label.bottom(px(2.))
            } else {
                label.top(px(4.))
            }
        });
    let line_at = at.clone();
    let line = canvas(
        |_, _, _| (),
        move |b, _, window, _| {
            let mut path = PathBuilder::stroke(px(2.));
            for (i, (fx, fy)) in line_at.iter().enumerate() {
                let to = b.origin + point(b.size.width * *fx, b.size.height * *fy);
                if i == 0 {
                    path.move_to(to)
                } else {
                    path.line_to(to)
                }
            }
            if line_at.len() > 1
                && let Ok(path) = path.build()
            {
                window.paint_path(path, stroke);
            }
        },
    )
    .absolute()
    .size_full();
    let dates = points
        .iter()
        .enumerate()
        .filter(|(i, _)| labelled(*i))
        .map(|(i, pt)| {
            col()
                .absolute()
                .left(relative(x(i)))
                .bottom(px(-44.))
                .w(px(80.))
                .ml(px(-40.))
                .items_center()
                .child(small(format!("Run {}", pt.number), p.text))
                .child(small(pt.date.clone(), p.muted))
        });
    let dates: Vec<Div> = dates.collect();
    let markers = points
        .into_iter()
        .enumerate()
        .zip(at)
        .map(|((i, pt), (fx, fy))| {
            let show = labelled(i);
            let label = pt.tip.join(", ");
            let (tip, score) = (pt.tip, pt.score);
            let group = SharedString::from(format!("point-{i}"));
            // The whole height answers to the mouse, and shows a line down to the run's date.
            div()
                .id(("point", i))
                .group(group.clone())
                .role(Role::Image)
                .aria_label(format!("{label}, score {score}"))
                .absolute()
                .left(relative(fx))
                .top_0()
                .h_full()
                .w(px(24.))
                .ml(px(-12.))
                .child(
                    div()
                        .absolute()
                        .left(px(12.))
                        .top_0()
                        .h_full()
                        .w(px(1.))
                        .group_hover(group, move |s| s.bg(hair)),
                )
                .child(
                    marker(stroke, 8.)
                        .absolute()
                        .left(px(8.))
                        .top(relative(fy))
                        .mt(px(-4.)),
                )
                .when(show, |d| {
                    d.child(
                        text(score.to_string(), p.text)
                            .mono_small()
                            .absolute()
                            .top(relative(fy))
                            .mt(px(-22.))
                            .left(px(-8.))
                            .w(px(40.))
                            .text_center(),
                    )
                })
                .tooltip_show_delay(std::time::Duration::ZERO)
                .tooltip(move |_, cx| {
                    let tip = tip.clone();
                    cx.new(|_| Tip(tip, score)).into()
                })
        });
    div().relative().h(px(264.)).child(
        div()
            .absolute()
            .left(px(68.))
            .right(px(16.))
            .top(px(24.))
            .bottom(px(56.))
            .children(grid)
            .child(good)
            .child(
                div()
                    .absolute()
                    .left(px(40.))
                    .right(px(40.))
                    .top_0()
                    .bottom_0()
                    .child(line)
                    .children(dates)
                    .children(markers),
            ),
    )
}

fn compare_card(ui: &Ui, site: &Site) -> Option<Div> {
    let (vm, p) = (ui.vm, &ui.p);
    let (a, b) = vm.compared()?;
    let number = |id| site.run_number(id).unwrap_or(0);
    let (na, nb) = (number(a), number(b));
    let (ca, cb) = (vm.covered(a), vm.covered(b));
    let both = ca.iter().filter(|c| cb.contains(c)).count();
    let sub = if ca == cb {
        "Biggest change first.".to_string()
    } else {
        format!("Only the {} both runs checked.", count(both, "category"))
    };
    let head = card_head("Compare two runs", sub, p)
        .child(select(Menu::CompareA, format!("Run {na}"), ui).w(px(104.)))
        .child(small("to", p.muted))
        .child(select(Menu::CompareB, format!("Run {nb}"), ui).w(px(104.)));
    let card = panel(p).child(head);
    if a == b {
        return Some(card.child(empty(
            "The same run twice",
            "Pick another run to compare it with.",
            p,
        )));
    }
    let failed = [a, b].into_iter().find_map(|id| vm.load_failed.get(&id));
    if let Some(why) = failed {
        return Some(card.child(empty("A report could not be read", why.clone(), p)));
    }
    let Some(diff) = vm.diff(a, b) else {
        return Some(card.child(empty("Reading the reports", "", p)));
    };
    let mut rows: Vec<(&str, u8, u8)> = diff
        .categories
        .iter()
        .filter_map(|c| Some((c.category.as_str(), c.before?, c.after?)))
        .collect();
    rows.sort_by_key(|(_, x, y)| std::cmp::Reverse(x.abs_diff(*y)));
    let moved = rows.iter().filter(|(_, x, y)| x != y).count();
    let open = vm.open.contains("compare-all");
    let shown = if open { rows.len() } else { moved };
    let still = rows.len() - moved;
    let only = |ran: &[&'static str], other: &[&'static str]| {
        ran.iter().filter(|c| !other.contains(c)).count()
    };
    let only_in = [(na, only(&ca, &cb)), (nb, only(&cb, &ca))];
    let cell = |t: String, color: Hsla| text(t, color).mono().w(px(72.)).flex_none().text_right();
    let head = |t: String| small(t, p.muted).w(px(72.)).flex_none().text_right();
    let mismatch = (ca != cb).then(|| {
        let what = |id| match vm.covered(id).len() {
            n if n == sitevet::categories().len() => format!("all {n} categories"),
            n => count(n, "category"),
        };
        banner(
            p.warn,
            "These two runs checked different things",
            format!(
                "Run {na} covered {} and run {nb} covered {}. Their total scores do not compare.",
                what(a),
                what(b)
            ),
            p,
        )
        .bg(p.bg_app)
        .mx(px(16.))
        .mb(px(12.))
        .children(vm.like_pair(site).map(|(x, y)| {
            secondary(
                "like-pair",
                format!("Compare run {} and run {}", number(x), number(y)),
                Btn::Small,
                p,
            )
            .on_click(ui.on(move |vm, _, cx| vm.compare_runs(x, y, cx)))
        }))
    });
    Some(
        card.children(mismatch).child(
            lines()
                .child(
                    line(p)
                        .gap(px(16.))
                        .h(px(32.))
                        .child(small("Category", p.muted).flex_1())
                        .child(head(format!("Run {na}")))
                        .child(head(format!("Run {nb}")))
                        .child(head("Change".into())),
                )
                .children(rows[..shown].iter().map(|(id, x, y)| {
                    let change = *y as i64 - *x as i64;
                    let color = match change {
                        0 => p.muted,
                        1.. => p.pass,
                        _ => p.fail,
                    };
                    line(p)
                        .gap(px(16.))
                        .h(px(41.))
                        .child(text(category_name(id), p.text).body().flex_1())
                        .child(cell(x.to_string(), p.muted))
                        .child(cell(y.to_string(), p.text))
                        .child(cell(signed(change), color))
                }))
                .when(still > 0, |d| {
                    d.child(
                        line(p)
                            .h(px(41.))
                            .gap(px(8.))
                            .child(
                                small(
                                    format!("{} did not change", count(still, "category")),
                                    p.muted,
                                )
                                .flex_1(),
                            )
                            .child(
                                link(
                                    "compare-all",
                                    if open { "Hide them" } else { "Show them" },
                                    p,
                                )
                                .on_click(ui.on(|vm, _, cx| vm.toggle_open("compare-all", cx))),
                            ),
                    )
                })
                .children(only_in.into_iter().filter(|(_, n)| *n > 0).map(|(run, n)| {
                    line(p).h(px(41.)).child(small(
                        format!("{} ran only in run {run}", count(n, "category")),
                        p.muted,
                    ))
                })),
        ),
    )
}

fn runs_card(ui: &Ui, site: &Site) -> Div {
    let (vm, p) = (ui.vm, &ui.p);
    let pair = vm.compared();
    let sub = match site.runs.len() {
        1 => "Two runs are needed to compare.",
        _ => "Click two runs to compare them.",
    };
    let full = coverage(&Default::default());
    // A partial run follows on from its own kind, so each set of categories has its own last score.
    let mut prev: HashMap<Vec<&str>, u8> = HashMap::new();
    let mut rows: Vec<AnyElement> = Vec::new();
    for (i, r) in site.runs.iter().enumerate() {
        let covered = vm.covered(r.id);
        let partial = covered != full;
        let change = match prev.insert(covered, r.score) {
            _ if partial => "Partial".to_string(),
            Some(s) => signed(r.score as i64 - s as i64),
            None => "First".into(),
        };
        let mark = match pair {
            Some((a, _)) if a == r.id => Some(("FROM", false)),
            Some((_, b)) if b == r.id => Some(("TO", true)),
            _ => None,
        };
        rows.push(run_row(ui, site, i + 1, r, change, mark));
    }
    rows.reverse();
    panel(p)
        .child(
            card_head("Runs", sub, p)
                .border_b_1()
                .border_color(p.border),
        )
        .child(
            col()
                .id("runs")
                .max_h(px(520.))
                .overflow_y_scroll()
                .children(rows),
        )
}

fn run_row(
    ui: &Ui,
    site: &Site,
    number: usize,
    r: &RunSummary,
    change: String,
    mark: Option<(&'static str, bool)>,
) -> AnyElement {
    let (vm, p) = (ui.vm, &ui.p);
    let id: RunId = r.id;
    let group = SharedString::from(format!("run-row-{id}"));
    let origin = site.origin.clone();
    let scored = vm
        .reports
        .get(&id)
        .is_none_or(|rep| has_scored_checks(&rep.options));
    let raised = p.bg_raised;
    press(
        ("run-row", id as u64),
        Role::ListBoxOption,
        format!("Run {number}"),
        p,
    )
    .group(group.clone())
    .relative()
    .aria_selected(mark.is_some())
    .gap(px(12.))
    .h(px(64.))
    .px(px(16.))
    .border_b_1()
    .border_color(p.border)
    .when(mark.is_some(), |d| d.bg(raised))
    .hover(move |s| s.bg(raised))
    .child(
        col()
            .flex_1()
            .min_w_0()
            .gap(px(2.))
            .child(
                row()
                    .gap(px(8.))
                    .child(text(format!("Run {number}"), p.text).body_medium())
                    .children(mark.map(|(word, to)| {
                        let tag = row().px(px(6.)).label_text().child(word);
                        if to {
                            tag.bg(p.accent_bg).text_color(p.accent_on)
                        } else {
                            tag.border_1().border_color(p.muted).text_color(p.text)
                        }
                    })),
            )
            .child(
                small(
                    format!(
                        "{}, {}",
                        time::date(&r.started_at),
                        count(r.pages as usize, "page")
                    ),
                    p.muted,
                )
                .truncate(),
            ),
    )
    .child(
        trash(
            ("delete-run", id as u64),
            format!("Delete run {number}"),
            group,
            p,
        )
        .on_click(ui.inside(move |vm, _, cx| {
            vm.ask_delete(
                Delete::Run {
                    id,
                    origin: origin.clone(),
                },
                cx,
            );
        })),
    )
    .child(text(change, p.muted).mono())
    .child(if scored {
        score_chip(r.score, p)
    } else {
        no_score(p)
    })
    .on_click(ui.on(move |vm, _, cx| vm.click_run(id, cx)))
    .into_any_element()
}

/// What was fixed and what is new between the two picked runs.
fn between_card(ui: &Ui, site: &Site) -> Option<Div> {
    let (vm, p) = (ui.vm, &ui.p);
    let (a, b) = vm.compared().filter(|(a, b)| a != b)?;
    let diff = vm.diff(a, b)?;
    let number = |id| site.run_number(id).unwrap_or(0);
    // The issues that moved on the most pages, fixed or new.
    let mut rows: Vec<(FindingRef, usize, &str)> =
        [(&diff.fixed, "fixed"), (&diff.new_failures, "new")]
            .into_iter()
            .flat_map(|(list, word)| {
                by_rule(list)
                    .into_iter()
                    .map(move |(f, n)| (f.clone(), n, word))
            })
            .collect();
    rows.sort_by_key(|(_, n, _)| std::cmp::Reverse(*n));
    let raised = p.bg_raised;
    Some(
        panel(p)
            .child(
                card_head(
                    format!("From run {} to run {}", number(a), number(b)),
                    format!(
                        "{} fixed, {} new",
                        diff.fixed.len(),
                        diff.new_failures.len()
                    ),
                    p,
                )
                .pb(px(4.))
                .child(
                    secondary("see-all-changes", "See all", Btn::Small, p)
                        .on_click(ui.on(move |vm, _, cx| vm.show_changes_between(a, b, cx))),
                ),
            )
            .child(
                lines().children(
                    rows.into_iter()
                        .take(3)
                        .enumerate()
                        .map(|(ix, (f, n, word))| {
                            press(("moved", ix), Role::Link, f.title.clone(), p)
                                .gap(px(12.))
                                .h(px(62.))
                                .border_b_1()
                                .border_color(p.border)
                                .hover(move |s| s.bg(raised))
                                .child(two_lines(
                                    text(f.title.clone(), p.text).body_medium(),
                                    text(f.rule_id.clone(), p.muted).mono_small(),
                                ))
                                .child(small(format!("{n} {word}"), p.muted))
                                .child(icon("chevron-right", 16., p.muted))
                                .on_click(ui.on(move |vm, _, cx| vm.show_changes_between(a, b, cx)))
                        }),
                ),
            ),
    )
}
