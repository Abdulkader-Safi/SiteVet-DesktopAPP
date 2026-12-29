//! Numbers and tables a run measured, on a page or the whole site.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sitevet::{Metric, MetricBody, ValueStatus};

use super::Ui;
use super::components::*;
use super::theme::{Palette, TextStyles};
use crate::model::format::count;
use crate::model::report::{cell_text, is_table};
use crate::model::settings::category_name;

/// Table rows before "Show 12 more".
const ROWS: usize = 8;

fn value_color(status: Option<ValueStatus>, p: &Palette) -> Hsla {
    match status {
        Some(ValueStatus::Ok) => p.pass,
        Some(ValueStatus::Warn) => p.warn,
        Some(ValueStatus::Bad) => p.fail,
        _ => p.skip,
    }
}

fn value_row(m: &Metric, p: &Palette) -> Div {
    let value = match &m.body {
        MetricBody::Value { value, unit } => {
            let v = value.as_ref().map_or("None".to_string(), cell_text);
            match unit {
                Some(u) if value.is_some() => format!("{v} {u}"),
                _ => v,
            }
        }
        _ => String::new(),
    };
    line(p)
        .gap(px(12.))
        .py(px(8.))
        .child(marker(value_color(m.status, p), 8.))
        .child(
            col()
                .flex_1()
                .min_w_0()
                .gap(px(2.))
                .child(text(m.label.clone(), p.text).small_medium())
                .children(m.note.clone().map(|n| small(n, p.muted))),
        )
        .child(text(value, p.text).mono().max_w(relative(0.5)).text_right())
}

/// A card of the values of one category.
fn values_card(category: &str, values: &[&Metric], p: &Palette) -> Div {
    panel(p)
        .child(
            row()
                .gap(px(12.))
                .p(px(16.))
                .child(text(category_name(category), p.text).title().flex_1())
                .child(small(count(values.len(), "value"), p.muted)),
        )
        .child(lines().children(values.iter().map(|m| value_row(m, p))))
}

/// One table with its own heading. `scope` keeps its "Show more" apart from other pages'.
pub fn table_card(scope: &str, m: &Metric, ui: &Ui) -> Div {
    let p = &ui.p;
    let MetricBody::Table {
        columns,
        rows,
        total,
    } = &m.body
    else {
        return div();
    };
    let name = format!("{scope}{}", m.id);
    let all = ui.vm.open.contains(&name);
    let shown = if all {
        rows.len()
    } else {
        rows.len().min(ROWS)
    };
    let hidden = rows.len() - shown;
    // The engine keeps the first 100 rows of a long table.
    let cut = (*total as usize).saturating_sub(rows.len());
    let is_number = |i: &usize| {
        rows.iter().all(|r| {
            r.get(*i)
                .is_some_and(|c| cell_text(c).parse::<f64>().is_ok())
        })
    };
    let numbers: Vec<usize> = (1..columns.len())
        .filter(|i| !rows.is_empty() && is_number(i))
        .collect();
    let cell = |i: usize, t: String| {
        // The first column is what the row is about, so it gets the room.
        let d = div().min_w_0().truncate().child(t);
        if i == 0 {
            d.flex_grow(2.).flex_basis(px(0.))
        } else if numbers.contains(&i) {
            d.flex_none().w(px(76.)).text_right()
        } else {
            d.flex_1()
        }
    };
    panel(p)
        .child(
            col()
                .gap(px(2.))
                .p(px(16.))
                .pb(px(8.))
                .child(
                    row()
                        .gap(px(8.))
                        .when(m.status.is_some(), |d| {
                            d.child(marker(value_color(m.status, p), 8.))
                        })
                        .child(text(m.label.clone(), p.text).body_medium()),
                )
                .children(m.note.clone().map(|n| small(n, p.muted))),
        )
        .child(
            lines()
                .child(
                    line(p)
                        .gap(px(12.))
                        .h(px(32.))
                        .small_medium()
                        .text_color(p.muted)
                        .children(columns.iter().enumerate().map(|(i, c)| cell(i, c.clone()))),
                )
                .when(rows.is_empty(), |d| {
                    d.child(small("None found.", p.muted).py(px(8.)))
                })
                .children(rows[..shown].iter().map(|r| {
                    line(p).gap(px(12.)).h(px(32.)).text_color(p.text).children(
                        r.iter().enumerate().map(|(i, c)| {
                            let c = cell(i, cell_text(c));
                            if i == 0 { c.mono() } else { c.small() }
                        }),
                    )
                }))
                .when(hidden > 0 || (all && rows.len() > ROWS), |d| {
                    let label = if all {
                        "Show fewer".into()
                    } else {
                        format!("Show {hidden} more")
                    };
                    let id = SharedString::from(name.clone());
                    d.child(
                        link(id, label, p)
                            .h(px(36.))
                            .on_click(ui.on(move |vm, _, cx| vm.toggle_open(&name, cx))),
                    )
                })
                .when(cut > 0 && hidden == 0, |d| {
                    d.child(
                        small(
                            format!("The report keeps {} of {total} rows.", rows.len()),
                            p.muted,
                        )
                        .py(px(8.)),
                    )
                }),
        )
}

/// Values in cards by category, then a card for each table.
pub fn cards(scope: &str, metrics: &[&Metric], ui: &Ui) -> Vec<(f32, Div)> {
    let p = &ui.p;
    let mut out = Vec::new();
    for c in sitevet::categories().iter().map(|c| c.id).chain(["site"]) {
        let values: Vec<_> = metrics
            .iter()
            .filter(|m| m.category == c && !is_table(m))
            .copied()
            .collect();
        if !values.is_empty() {
            let noted = values.iter().filter(|m| m.note.is_some()).count();
            let height = 60. + 36. * values.len() as f32 + 18. * noted as f32;
            out.push((height, values_card(c, &values, p)));
        }
    }
    for m in metrics.iter().filter(|m| is_table(m)) {
        let MetricBody::Table { rows, .. } = &m.body else {
            continue;
        };
        let height = 100. + 32. * rows.len().min(ROWS + 1) as f32;
        out.push((height, table_card(scope, m, ui)));
    }
    out
}

/// Puts cards in two columns, each into the shorter one so far.
pub fn two_columns(cards: Vec<(f32, Div)>) -> Div {
    let (mut a, mut b) = ((0., col()), (0., col()));
    for (height, card) in cards {
        let side: &mut (f32, Div) = if a.0 <= b.0 { &mut a } else { &mut b };
        side.0 += height;
        let so_far = std::mem::replace(&mut side.1, div());
        side.1 = so_far.child(card);
    }
    let column = |d: Div| d.flex_1().min_w_0().gap(px(16.));
    div()
        .flex()
        .flex_none()
        .items_start()
        .gap(px(16.))
        .child(column(a.1))
        .child(column(b.1))
}
