//! Settings: the defaults every new audit starts from, and what this app is.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::Ui;
use super::components::*;
use super::new_audit::with_panel;
use super::options;
use super::theme::TextStyles;
use crate::model::format::count;
use crate::model::settings::engine_version;
use crate::view_model::form::{Which, problems_line};

const GITHUB: &str = "https://github.com/Abdulkader-Safi/SiteVet-DesktopAPP";
const PORTFOLIO: &str = "https://abdulkadersafi.com";
const ENGINE: &str = "https://crates.io/crates/sitevet";

pub fn screen(ui: &Ui) -> AnyElement {
    let p = &ui.p;
    let body = col()
        .flex_none()
        .gap(px(24.))
        .child(heading(
            "Audit defaults",
            "Every new audit starts from these. You can still change them for a single audit.",
            p,
        ))
        .child(options::form(
            ui,
            Which::Defaults,
            true,
            "Shows what was fixed and what is new since the last run.".into(),
        ));
    let panel = col().gap(px(24.)).child(save_card(ui)).child(about(ui));
    col()
        .size_full()
        .child(page_header(ui, "Settings", ""))
        .child(with_panel("settings-form", body, panel, p))
        .into_any_element()
}

fn save_card(ui: &Ui) -> Div {
    let (vm, p) = (ui.vm, &ui.p);
    let ed = &vm.defaults_editor;
    let changes = ed.changes(&vm.defaults, ui.cx);
    let problems = ed.read(ui.cx).1.len() + usize::from(ed.nothing_picked());
    let failed = vm.settings_error.as_ref().filter(|_| !changes.is_empty());
    let (title, color) = match (failed, changes.len()) {
        (Some(_), _) => ("Could not save your defaults".to_string(), p.fail),
        (_, 0) if vm.settings_saved => ("Defaults saved".into(), p.pass),
        (_, 0) => ("No changes".into(), p.text),
        (_, n) => (count(n, "unsaved change"), p.text),
    };
    panel(p)
        .gap(px(12.))
        .p(px(16.))
        .child(text(title, color).title())
        .children(failed.map(|e| small(format!("{e} Your change is still here."), p.muted)))
        .when(changes.is_empty(), |d| {
            d.child(small("New audits start from these.", p.muted))
        })
        .children(changes.iter().take(6).map(|c| small(c.clone(), p.muted)))
        .when(changes.len() > 6, |d| {
            d.child(small(format!("and {} more", changes.len() - 6), p.muted))
        })
        .when(!changes.is_empty(), |d| {
            let save = if failed.is_some() {
                "Try again"
            } else {
                "Save defaults"
            };
            d.child(
                row()
                    .gap(px(8.))
                    .child(
                        primary("save-defaults", save, Btn::Medium, p)
                            .flex_1()
                            .when(problems > 0, |d| d.opacity(0.5))
                            .on_click(ui.on(|vm, window, cx| vm.save_settings(window, cx))),
                    )
                    .child(
                        secondary("discard", "Discard", Btn::Medium, p)
                            .flex_1()
                            .on_click(ui.on(|vm, window, cx| vm.open_settings(window, cx))),
                    ),
            )
            .when(problems > 0, |d| {
                d.child(small(
                    problems_line(problems, 1).replace("run this audit", "save"),
                    p.muted,
                ))
            })
        })
        .child(
            div().flex().child(
                link("sdk-defaults", "Go back to sitevet's own defaults", p)
                    .on_click(ui.on(|vm, window, cx| vm.sdk_defaults(window, cx))),
            ),
        )
}

fn about(ui: &Ui) -> Div {
    let p = &ui.p;
    let links = [
        ("GitHub", GITHUB),
        ("crates.io", ENGINE),
        ("abdulkadersafi.com", PORTFOLIO),
    ];
    panel(p)
        .child(card_head(
            "About",
            "Runs are kept in the same history as the sitevet command line, on this computer.",
            p,
        ))
        .child(
            lines()
                .child(key_value("App version", env!("CARGO_PKG_VERSION"), p))
                .child(key_value("Engine version", engine_version(), p))
                .child(key_value("Licence", env!("CARGO_PKG_LICENSE"), p))
                .child(
                    row()
                        .gap(px(16.))
                        .py(px(12.))
                        .children(links.map(|(name, url)| {
                            link(name, name, p).on_click(move |_, _, cx| cx.open_url(url))
                        })),
                ),
        )
}
