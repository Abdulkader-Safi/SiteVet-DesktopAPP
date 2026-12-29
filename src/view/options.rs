//! What an audit checks and its limits. New audit and Settings show the same form.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::Ui;
use super::components::*;
use super::theme::TextStyles;
use crate::model::format::count;
use crate::model::settings::{needs_chrome, uses_chrome};
use crate::view_model::form::{
    FIELDS, OptionsEditor, Picks, SITES_AT_A_TIME, Section, TOGGLES, Which, advanced_count,
};

fn section(title: &'static str, note: Option<&'static str>, ui: &Ui) -> Div {
    let p = &ui.p;
    col().flex_none().gap(px(12.)).child(
        row()
            .gap(px(12.))
            .child(text(title, p.text).title().flex_1())
            .children(note.map(|n| small(n, p.muted))),
    )
}

/// All sections. `several` adds the field for how many sites run at once.
pub fn form(ui: &Ui, which: Which, several: bool, compare: String) -> Div {
    let p = &ui.p;
    let ed = ui.vm.editor(which);
    let (now, wrong) = ed.read(ui.cx);
    let fields = |section: Section| {
        let mut shown: Vec<Div> = Vec::new();
        for (i, f) in FIELDS
            .iter()
            .enumerate()
            .filter(|(_, f)| f.section == section)
        {
            if i == SITES_AT_A_TIME && !several {
                continue;
            }
            let error = wrong.iter().find(|(w, _)| *w == i).map(|(_, e)| e.as_str());
            shown.push(field(f.label, f.hint, error, &ed.inputs[i], ui));
        }
        div().flex().items_start().gap(px(16.)).children(shown)
    };
    let toggles = |advanced: bool| {
        panel(p).children(
            TOGGLES
                .iter()
                .enumerate()
                .filter(|(_, t)| t.advanced == advanced)
                .map(|(i, t)| {
                    let on = (t.get)(&now);
                    let about = match t.id {
                        "browser" => chrome_line(&now.options),
                        "robots" => "Skips pages the site asks crawlers to leave alone.".into(),
                        "external" => "One request per link, shared across pages.".into(),
                        "compare" => compare.clone(),
                        "sitemap" => "Starts from sitemap.xml as well as the start page.".into(),
                        "render-crawl" => "Needs rendered checks.".into(),
                        _ => "Saves one per page. Needs rendered checks.".into(),
                    };
                    let raised = p.bg_raised;
                    press(t.id, Role::Switch, t.title, p)
                        .aria_toggled(on.into())
                        .gap(px(16.))
                        .min_h(px(65.))
                        .px(px(16.))
                        .py(px(12.))
                        .border_b_1()
                        .border_color(p.border)
                        .hover(move |s| s.bg(raised))
                        .child(
                            col()
                                .flex_1()
                                .min_w_0()
                                .gap(px(2.))
                                .child(text(t.title, p.text).body_medium())
                                .child(small(about, p.muted)),
                        )
                        .child(switch(on, p))
                        .on_click(ui.on(move |vm, _, cx| vm.flip(which, i, cx)))
                }),
        )
    };
    let each = several
        .then_some("For each site.")
        .filter(|_| which == Which::Form);
    col()
        .flex_none()
        .gap(px(24.))
        .child(picks(ui, which, ed))
        .child(section("Limits", each, ui).child(fields(Section::Limits)))
        .child(section("Checks", None, ui).child(toggles(false)))
        .when(!ed.show_all, |d| {
            let raised = p.bg_raised;
            let mine = which == Which::Form;
            d.child(
                press("advanced", Role::Button, "Advanced options", p)
                    .gap(px(12.))
                    .p(px(16.))
                    .bg(p.bg_surface)
                    .border_1()
                    .border_color(p.border)
                    .hover(move |s| s.bg(raised))
                    .child(
                        col()
                            .flex_1()
                            .gap(px(2.))
                            .child(text("Advanced options", p.text).body_medium())
                            .child(small(advanced_note(ui, ed, mine), p.muted)),
                    )
                    .child(icon("chevron-down", 16., p.muted))
                    .on_click(ui.on(move |vm, _, cx| {
                        vm.editor_mut(which).show_all = true;
                        cx.notify();
                    })),
            )
        })
        .when(ed.show_all, |d| {
            d.child(
                section("Advanced: crawling", None, ui)
                    .child(fields(Section::Crawling))
                    .child(toggles(true)),
            )
            .child(section("Advanced: speed and Chrome", None, ui).child(fields(Section::Chrome)))
            .child(div().flex().child(
                link("hide-advanced", "Hide advanced options", p).on_click(ui.on(
                    move |vm, _, cx| {
                        vm.editor_mut(which).show_all = false;
                        cx.notify();
                    },
                )),
            ))
        })
}

fn advanced_note(ui: &Ui, ed: &OptionsEditor, mine: bool) -> String {
    let n = advanced_count();
    let base = &ui.vm.defaults;
    let changed = TOGGLES
        .iter()
        .filter(|t| t.advanced && (t.get)(base) != (t.get)(&ed.settings))
        .count()
        + ed.changed_fields(base, ui.cx);
    match (mine, changed) {
        (false, _) => format!("{n} more settings."),
        (_, 0) => format!("{n} more settings, all on your defaults."),
        (_, c) => format!("{n} more settings, {c} changed."),
    }
}

/// What the Chrome switch does for the picked categories.
fn chrome_line(o: &sitevet::Options) -> String {
    if needs_chrome(o) {
        "On because Accessibility needs it. Unpick Accessibility or add a PageSpeed key to turn this off."
    } else if !uses_chrome(o) {
        "None of the picked categories need this. Turn it off for a faster audit."
    } else {
        "Accessibility and speed results. Uses the Chrome you have installed."
    }
    .into()
}

fn picks(ui: &Ui, which: Which, ed: &OptionsEditor) -> Div {
    let p = &ui.p;
    let all = sitevet::categories().len();
    let cards = [
        (
            Picks::Everything,
            "Everything",
            format!("All {all} categories."),
        ),
        (
            Picks::AiSearch,
            "AI search",
            "The 8 categories that matter to AI search and agents.".into(),
        ),
        (
            Picks::Own,
            "Pick categories",
            format!("Choose from the list of {all}."),
        ),
    ];
    let picked = &ed.settings.options.only;
    let line = match (ed.picks, picked.len()) {
        (Picks::AiSearch, n) => {
            format!("AI search picks these {n}. Change one and it becomes your own list.")
        }
        (_, 0) => "Pick at least one category.".into(),
        (_, n) => format!("{n} of {all} picked. The score will cover only these."),
    };
    section("What to check", None, ui)
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(16.))
                .children(cards.map(|(kind, name, about)| {
                    let on = ed.picks == kind;
                    press(name, Role::RadioButton, name, p)
                        .aria_toggled(on.into())
                        .flex_1()
                        .min_w(px(148.))
                        .items_start()
                        .gap(px(12.))
                        .p(px(16.))
                        .bg(if on { p.accent_tint } else { p.bg_surface })
                        .border_1()
                        .border_color(if on { p.accent_text } else { p.border })
                        .hover(|s| s.border_color(p.border_strong))
                        .child(
                            row()
                                .flex_none()
                                .justify_center()
                                .mt(px(2.))
                                .size(px(16.))
                                .rounded_full()
                                .border_1()
                                .border_color(if on { p.accent_text } else { p.muted })
                                .when(on, |d| {
                                    d.child(div().size(px(8.)).rounded_full().bg(p.accent_text))
                                }),
                        )
                        .child(
                            col()
                                .flex_1()
                                .min_w_0()
                                .gap(px(4.))
                                .child(text(name, p.text).body_medium())
                                .child(small(about, p.muted)),
                        )
                        .on_click(ui.on(move |vm, _, cx| vm.pick(which, kind, cx)))
                })),
        )
        .when(ed.picks != Picks::Everything, |d| {
            let bad = ed.nothing_picked();
            d.child(
                panel(p)
                    .gap(px(12.))
                    .p(px(16.))
                    .when(bad, |d| d.border_color(p.fail))
                    .child(
                        row()
                            .gap(px(12.))
                            .child(small(line, if bad { p.fail } else { p.muted }).flex_1())
                            .when(!picked.is_empty(), |d| {
                                d.child(
                                    link("clear-picks", "Clear", p).on_click(
                                        ui.on(move |vm, _, cx| vm.clear_picks(which, cx)),
                                    ),
                                )
                            }),
                    )
                    .child(div().flex().flex_wrap().gap(px(8.)).children(
                        sitevet::categories().iter().map(|c| {
                            chip(c.id, c.name, picked.iter().any(|id| id == c.id), p)
                                .on_click(ui.on(move |vm, _, cx| vm.pick_category(which, c.id, cx)))
                        }),
                    )),
            )
        })
}

/// "Everything", "AI search", "Core SEO and Links only".
pub fn checks_line(ed: &OptionsEditor) -> String {
    match ed.picks {
        Picks::Everything => format!("All {}", count(sitevet::categories().len(), "category")),
        Picks::AiSearch => "AI search, 8 categories".into(),
        Picks::Own if ed.nothing_picked() => "None picked".into(),
        Picks::Own => count(ed.settings.options.only.len(), "category"),
    }
}
