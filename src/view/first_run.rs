//! The first thing a new install shows: one field and a button.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::Ui;
use super::components::*;
use super::theme::TextStyles;
use crate::view_model::Screen;

pub fn screen(ui: &Ui) -> AnyElement {
    let (vm, p) = (ui.vm, &ui.p);
    let check = vm.check_form(ui.cx);
    let error = check.address.filter(|_| vm.form.tried);
    col()
        .size_full()
        .child(page_header(ui, "Welcome to SiteVet", ""))
        .child(
            content("first-run").items_center().justify_center().child(
                col()
                    .flex_none()
                    .w(px(560.))
                    .gap(px(24.))
                    .child(
                        col()
                            .gap(px(8.))
                            .child(text("Audit your first site", p.text).display())
                            .child(
                                text(
                                    format!(
                                        "SiteVet crawls up to {} pages, checks each one and lists what to fix first.",
                                        check.settings.options.max_pages
                                    ),
                                    p.muted,
                                )
                                .body(),
                            ),
                    )
                    .child(
                        field(
                            "Website address",
                            "Only pages on this address are checked.",
                            error,
                            &vm.form.start_url,
                            ui,
                        )
                        .flex_none(),
                    )
                    .child(
                        row()
                            .gap(px(20.))
                            .child(
                                primary("run", "Run audit", Btn::Large, p)
                                    .when(check.problems > 0, |d| d.opacity(0.5))
                                    .on_click(ui.on(|vm, window, cx| vm.run_from_form(window, cx))),
                            )
                            .child(
                                link("full-form", "Set limits and checks first", p)
                                    .on_click(ui.on(|vm, _, cx| vm.go(Screen::NewAudit, cx))),
                            ),
                    )
                    .child(
                        col()
                            .gap(px(4.))
                            .pt(px(24.))
                            .border_t_1()
                            .border_color(p.border)
                            .child(
                                text("Already use the sitevet command line?", p.text).body_medium(),
                            )
                            .child(small(
                                "Its runs are in the same history, so your sites show up in the sidebar by themselves.",
                                p.muted,
                            )),
                    ),
            ),
        )
        .into_any_element()
}
