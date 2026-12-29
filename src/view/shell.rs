//! Around the screens: the sidebar, a report's header and tabs, the export menu and its
//! result, and the delete dialog.

use std::collections::HashSet;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sitevet::Status;

use super::components::*;
use super::theme::{self, TextStyles};
use super::{Ui, changes, history, issues, overview, pages, site_wide};
use crate::model::export::FORMATS;
use crate::model::format::{count, duration_label, host_of, origin_of, thousands, time};
use crate::model::report::{self, totals};
use crate::model::settings::{has_scored_checks, partial_label};
use crate::view_model::export::ExportStatus;
use crate::view_model::menu::Menu;
use crate::view_model::runs::{RunStatus, Stage};
use crate::view_model::{Delete, Screen, Tab};

// ---- Sidebar ----

pub fn sidebar(ui: &Ui) -> Div {
    let (vm, p) = (ui.vm, &ui.p);
    // One main button per screen, so New audit steps back when the screen has its own.
    let has_main = match vm.screen {
        Screen::NewAudit | Screen::FirstRun | Screen::Settings => true,
        Screen::Running(i) => vm.runs[i].status == RunStatus::Done,
        _ => vm.pending_delete.is_some(),
    };
    let new_audit = if has_main { secondary } else { primary };
    let rows = site_rows(ui);
    let query = vm.site_search.read(ui.cx).value();
    let query = query.trim();
    let total = vm.sites.len();
    let count_line = match (query.is_empty(), total) {
        (_, 0) => String::new(),
        (true, n) => count(n, "site"),
        (false, n) => format!("{} of {}", rows.len(), count(n, "site")),
    };
    let nothing = if let Some(e) = &vm.sites_error {
        Some(small(
            "Your history could not be read. Close other copies of SiteVet, then open it again.",
            p.fail,
        )
        .child(small(e.clone(), p.muted).pt(px(8.))))
    } else if rows.is_empty() && !query.is_empty() {
        Some(small(format!("No site matches \"{query}\""), p.muted))
    } else if rows.is_empty() && vm.sites_loaded {
        Some(small("No sites yet", p.muted))
    } else {
        None
    };
    let settings_on = vm.screen == Screen::Settings;
    let raised = p.bg_raised;

    col()
        .flex_none()
        .w(px(261.))
        .h_full()
        .bg(p.bg_sunken)
        .border_r_1()
        .border_color(p.border)
        .child(
            row()
                .flex_none()
                .h(px(64.))
                .px(px(16.))
                .child(
                    text("SITEVET", p.text)
                        .flex_1()
                        .font_family(theme::BRAND)
                        .text_size(px(17.))
                        .line_height(px(22.)),
                )
                .child(
                    icon_button("hide-sidebar", "Hide the sidebar", "layout-sidebar", 28., p)
                        .on_click(ui.on(|vm, _, cx| {
                            vm.sidebar = false;
                            cx.notify();
                        })),
                ),
        )
        .child(
            col()
                .flex_none()
                .gap(px(12.))
                .p(px(16.))
                .pt_0()
                .child(
                    new_audit("new-audit", "New audit", Btn::Medium, p)
                        .w_full()
                        .on_click(ui.on(|vm, window, cx| vm.new_audit(window, cx))),
                )
                .when(total > 0, |d| {
                    d.child(div().flex().child(search(&vm.site_search, Some("P"), ui)))
                }),
        )
        .when(!count_line.is_empty(), |d| {
            d.child(
                text(count_line, p.muted)
                    .small_medium()
                    .flex_none()
                    .px(px(16.))
                    .py(px(8.)),
            )
        })
        .child(
            col()
                .id("site-list")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .children(rows)
                .children(nothing.map(|d| d.px(px(16.)).py(px(8.)))),
        )
        .children(vm.update.clone().map(|u| {
            col()
                .flex_none()
                .gap(px(4.))
                .px(px(16.))
                .py(px(12.))
                .border_t_1()
                .border_color(p.border)
                .child(small(format!("SiteVet {} is out", u.version), p.text))
                .child(
                    row()
                        .gap(px(12.))
                        .child(
                            link("update", "Download", p).on_click(ui.on(move |vm, _, cx| {
                                cx.open_url(&u.url);
                                vm.update = None;
                                cx.notify();
                            })),
                        )
                        .child(
                            link("update-later", "Later", p)
                                .text_color(p.muted)
                                .on_click(ui.on(|vm, _, cx| {
                                    vm.update = None;
                                    cx.notify();
                                })),
                        ),
                )
        }))
        .child(
            row()
                .flex_none()
                .gap(px(4.))
                .h(px(56.))
                .pl(px(12.))
                .pr(px(16.))
                .border_t_1()
                .border_color(p.border)
                .child(
                    press("settings", Role::Button, "Settings", p)
                        .gap(px(6.))
                        .h(px(32.))
                        .px(px(8.))
                        .small_medium()
                        .text_color(if settings_on { p.text } else { p.muted })
                        .when(settings_on, |d| d.bg(raised))
                        .hover(move |s| s.bg(raised))
                        .child(icon(
                            "settings",
                            16.,
                            if settings_on { p.text } else { p.muted },
                        ))
                        .child("Settings")
                        .on_click(ui.on(|vm, window, cx| vm.open_settings(window, cx))),
                )
                .child(rest())
                .child(small(env!("CARGO_PKG_VERSION"), p.muted))
                .child(
                    icon_button(
                        "theme",
                        if ui.dark {
                            "Use the light theme"
                        } else {
                            "Use the dark theme"
                        },
                        if ui.dark { "sun" } else { "moon" },
                        28.,
                        p,
                    )
                    .on_click(|_, _, cx| theme::toggle(cx)),
                ),
        )
}

/// Sites in history, then sites being audited for the first time.
fn site_rows(ui: &Ui) -> Vec<AnyElement> {
    let (vm, p) = (ui.vm, &ui.p);
    let query = vm.site_search.read(ui.cx).value().trim().to_lowercase();
    let fits = |host: &str| query.is_empty() || host.contains(&query);
    let mut rows: Vec<AnyElement> = Vec::new();
    for (i, site) in vm.sites.iter().enumerate().filter(|(_, s)| fits(s.host())) {
        let active = match vm.screen {
            Screen::Running(r) => origin_of(&vm.runs[r].url) == site.origin,
            Screen::Report => vm.selected.as_deref() == Some(site.origin.as_str()),
            _ => false,
        };
        if let Some(run) = vm.run_for(&site.origin) {
            rows.push(running_row(ui, run, site.host(), active));
            continue;
        }
        let (_, warn, fail) = totals(&site.latest);
        let counts = report::Counts {
            fail: fail as usize,
            warn: warn as usize,
            ..Default::default()
        };
        let detail = match partial_label(&site.latest.options) {
            Some(_) => format!("Partial run, {}", counts.label().to_lowercase()),
            None => counts.label(),
        };
        let group = SharedString::from(format!("site-row-{i}"));
        let (open, del) = (site.origin.clone(), site.origin.clone());
        let host = site.host().to_string();
        rows.push(
            list_row(("site", i), host.clone(), active, p)
                .group(group.clone())
                .border_b_0()
                .child(two_lines(
                    text(host.clone(), p.text).mono(),
                    small(detail, p.muted),
                ))
                .child(
                    trash(("delete-site", i), format!("Delete {host}"), group, p)
                        .absolute()
                        .right(px(66.))
                        .bg(p.bg_raised)
                        .on_click(ui.inside(move |vm, _, cx| {
                            vm.ask_delete(
                                Delete::Site {
                                    origin: del.clone(),
                                },
                                cx,
                            );
                        })),
                )
                .child(run_chip(&site.latest, p))
                .on_click(ui.on(move |vm, _, cx| vm.open_site(&open, cx)))
                .into_any_element(),
        );
    }
    let known: HashSet<&str> = vm.sites.iter().map(|s| s.origin.as_str()).collect();
    let mut shown = HashSet::new();
    for (i, run) in vm.runs.iter().enumerate().rev() {
        let origin = origin_of(&run.url);
        let host = host_of(&run.url);
        if run.active() && !known.contains(origin.as_str()) && shown.insert(origin) && fits(host) {
            rows.push(running_row(ui, i, host, vm.screen == Screen::Running(i)));
        }
    }
    rows
}

/// The score chip of a run, which a run of categories that only measure does not have.
pub fn run_chip(report: &sitevet::AuditReport, p: &theme::Palette) -> Div {
    if has_scored_checks(&report.options) {
        score_chip(report.score, p)
    } else {
        no_score(p)
    }
}

fn running_row(ui: &Ui, idx: usize, host: &str, active: bool) -> AnyElement {
    let p = &ui.p;
    let run = &ui.vm.runs[idx];
    let (done, total) = run.pages();
    let (detail, right) = match (&run.status, run.stage()) {
        (RunStatus::Queued, _) => ("Waiting for a free slot".to_string(), String::new()),
        (RunStatus::Saving, _) => ("Saving to history".into(), String::new()),
        (_, Stage::Find) => (format!("Finding pages, {done} so far"), String::new()),
        (_, stage) => {
            let what = if stage == Stage::Render {
                "Rendering page"
            } else {
                "Page"
            };
            let at = (done + 1).min(total);
            (
                format!("{what} {at} of {total}"),
                format!("{:.0}%", run.fraction() * 100.),
            )
        }
    };
    let color = if run.status == RunStatus::Queued {
        p.muted
    } else {
        p.accent_text
    };
    list_row(("run", idx), host.to_string(), active, p)
        .border_b_0()
        .child(two_lines(
            text(host.to_string(), p.text).mono(),
            small(detail, color),
        ))
        .child(text(right, p.accent_text).mono())
        .on_click(ui.on(move |vm, _, cx| vm.go(Screen::Running(idx), cx)))
        .into_any_element()
}

// ---- A site's report ----

pub fn report(ui: &Ui) -> AnyElement {
    let (vm, p) = (ui.vm, &ui.p);
    let Some(site) = vm.site() else {
        return col()
            .size_full()
            .child(page_header(ui, "Opening your history", ""))
            .child(overview::loading(ui))
            .into_any_element();
    };
    let r = &site.latest;
    let last = site.latest_run();
    let runs = site.runs.len();
    let detail = if vm.tab == Tab::History {
        match runs {
            1 => format!("1 run, {}", time::date(&last.started_at)),
            n => format!("{n} runs since {}", time::date(&site.runs[0].started_at)),
        }
    } else {
        let pages = count(r.pages.len(), "page");
        let took = duration_label(r.duration_ms);
        let what = match partial_label(&r.options) {
            Some(part) => format!("{part}, {pages} in {took}"),
            None => format!("{pages} in {took}"),
        };
        format!("Run {runs}, {}. {what}", time::date_time(&last.started_at))
    };
    let list = report::issues(r);
    let site_count = r
        .site
        .findings
        .iter()
        .filter(|f| matches!(f.finding.status, Status::Fail | Status::Warn))
        .count();
    let changed = r
        .changes
        .as_ref()
        .map_or(0, |c| c.fixed.len() + c.new_failures.len());
    let tabs = [
        (Tab::Overview, "Overview", 0),
        (Tab::Issues, "Issues", list.len()),
        (Tab::Pages, "Pages", r.pages.len()),
        (Tab::SiteWide, "Site-wide", site_count),
        (Tab::Changes, "Changes", changed),
        (Tab::History, "History", runs),
    ];
    col()
        .size_full()
        .child(
            header(ui)
                .child(run_chip(r, p))
                .child(text(site.host().to_string(), p.text).title().flex_none())
                .child(small(detail, p.muted).flex_1().min_w_0().truncate())
                .child(export_button(ui))
                .child(
                    secondary("rerun", "Run again", Btn::Small, p)
                        .on_click(ui.on(|vm, _, cx| vm.rerun(cx))),
                ),
        )
        .child(
            row()
                .id("tabs")
                .role(Role::TabList)
                .flex_none()
                .gap(px(24.))
                .h(px(45.))
                .px(px(24.))
                .bg(p.bg_sunken)
                .border_b_1()
                .border_color(p.border)
                .children(tabs.map(|(t, name, n)| {
                    tab(name, (n > 0).then_some(n), vm.tab == t, p)
                        .on_click(ui.on(move |vm, _, cx| vm.set_tab(t, cx)))
                })),
        )
        .child(match vm.tab {
            Tab::Overview => overview::tab(ui, site, &list),
            Tab::Issues => issues::tab(ui, &list),
            Tab::Pages => pages::tab(ui, r, &list),
            Tab::SiteWide => site_wide::tab(ui, r),
            Tab::Changes => changes::tab(ui, site),
            Tab::History => history::tab(ui, site),
        })
        .into_any_element()
}

// ---- Export ----

fn export_button(ui: &Ui) -> Div {
    let (vm, p) = (ui.vm, &ui.p);
    let open = vm.menu == Some(Menu::Export);
    let menu = open.then(|| {
        let raised = p.bg_raised;
        let items = FORMATS.iter().enumerate().map(|(i, (_, name, what, ext))| {
            col()
                .id(("export", i))
                .role(Role::MenuItem)
                .aria_label(*name)
                .gap(px(2.))
                .px(px(12.))
                .py(px(10.))
                .cursor_pointer()
                .when(i > 0, |d| d.border_t_1().border_color(p.border))
                .when(vm.menu_at == i, |d| d.bg(raised))
                .hover(move |s| s.bg(raised))
                .child(
                    row()
                        .child(text(*name, p.text).body_medium().flex_1())
                        .child(text(format!(".{ext}").to_uppercase(), p.muted).mono_small()),
                )
                .child(small(*what, p.muted))
                .on_click(ui.on(move |vm, _, cx| vm.export(i, cx)))
        });
        deferred(
            anchored()
                .anchor(Anchor::TopRight)
                .snap_to_window_with_margin(px(8.))
                .child(
                    popup(px(36.), Some(px(302.)), ui)
                        .id("export-menu")
                        .role(Role::Menu)
                        .child(
                            text("EXPORT THIS RUN", p.muted)
                                .mono_label()
                                .px(px(12.))
                                .py(px(10.))
                                .border_b_1()
                                .border_color(p.border),
                        )
                        .children(items),
                ),
        )
        .with_priority(1)
    });
    // The menu is laid out after the button, so their right edges line up.
    div()
        .flex()
        .flex_none()
        .child(
            secondary("export-button", "Export", Btn::Small, p)
                .aria_expanded(open)
                .when(open, |d| d.bg(p.bg_raised))
                .on_click(ui.on(|vm, _, cx| vm.open_menu(Menu::Export, cx))),
        )
        .children(menu)
}

/// Bottom-right card after an export: where the file went, or why there is none.
pub fn export_toast(ui: &Ui) -> Option<Stateful<Div>> {
    let p = &ui.p;
    let head = |color, word: &'static str| {
        row()
            .gap(px(8.))
            .child(marker(color, 8.))
            .child(text(word, p.muted).mono_label().flex_1())
            .child(
                icon_button("export-close", "Close", "close", 24., p)
                    .on_click(ui.on(|vm, _, cx| vm.close_export(cx))),
            )
    };
    let handle = ui.handle.clone();
    let card = panel(p)
        .id("export-toast")
        .role(Role::Status)
        .absolute()
        .right(px(24.))
        .bottom(px(24.))
        .w(px(320.))
        .gap(px(8.))
        .p(px(16.))
        .border_color(p.border_strong)
        .occlude()
        .on_hover(move |on, _, cx| handle.update(cx, |vm, _| vm.export_hovered = *on));
    Some(match ui.vm.export_status.as_ref()? {
        ExportStatus::Saved { path, label } => {
            let (open, show) = (path.clone(), path.clone());
            let reveal = if cfg!(target_os = "macos") {
                "Show in Finder"
            } else {
                "Show in folder"
            };
            card.child(head(p.pass, "EXPORTED"))
                .child(text(format!("{label} saved"), p.text).title())
                .child(text(path.display().to_string(), p.muted).mono_small())
                .child(
                    row()
                        .gap(px(8.))
                        .pt(px(4.))
                        .child(
                            secondary("export-open", "Open", Btn::Small, p)
                                .on_click(move |_, _, cx| cx.open_with_system(&open)),
                        )
                        .child(
                            secondary("export-show", reveal, Btn::Small, p)
                                .on_click(move |_, _, cx| cx.reveal_path(&show)),
                        ),
                )
        }
        ExportStatus::Failed(why) => card
            .child(head(p.fail, "EXPORT FAILED"))
            .child(text("The report was not saved", p.text).title())
            .child(small(why.clone(), p.muted)),
    })
}

// ---- Deleting ----

/// Confirms a delete. The command line shares this history, so it says so.
pub fn delete_dialog(ui: &Ui) -> Option<Stateful<Div>> {
    let (vm, p) = (ui.vm, &ui.p);
    let what = vm.pending_delete.as_ref()?;
    let ids = vm.delete_ids(what);
    let origin = match what {
        Delete::Site { origin } | Delete::Run { origin, .. } => origin,
    };
    let site = vm.sites.iter().find(|s| &s.origin == origin)?;
    let host = site.host();
    let total = site.runs.len();
    let from = "this computer and from the sitevet command line, because both use the same history";
    let (title, body, export, keep, delete) = match what {
        Delete::Site { .. } => (
            format!("Delete {host} and its {}?", count(total, "run")),
            match total {
                1 => format!("Its report goes from {from}."),
                n => format!("All {n} reports go from {from}."),
            },
            "Export the latest report",
            "Keep the site",
            format!("Delete {}", count(total, "run")),
        ),
        Delete::Run { id, .. } => {
            let number = site.run_number(*id)?;
            let when = time::date(&site.runs[number - 1].started_at);
            let rest = match total - 1 {
                0 => "It is the only run, so the site leaves the list too.".to_string(),
                1 => "The other run stays.".into(),
                n => format!("The other {} runs stay.", thousands(n as u64)),
            };
            (
                format!("Delete run {number} of {host}?"),
                format!("The report from {when} goes from {from}. {rest}"),
                "Export this report",
                "Keep the run",
                "Delete run".to_string(),
            )
        }
    };
    let export_id = *ids.last()?;
    let failed = vm.delete_error.clone();
    let delete = if failed.is_some() {
        "Try again".to_string()
    } else {
        delete
    };
    let close = |ui: &Ui| ui.on(|vm, _, cx| vm.close_delete(cx));
    Some(
        div()
            .id("delete-scrim")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(hsla(0., 0., 0., 0.6))
            .occlude()
            .on_click(close(ui))
            .child(
                panel(p)
                    .id("delete-dialog")
                    .role(Role::AlertDialog)
                    .aria_label(title.clone())
                    .w(px(520.))
                    .border_color(p.border_strong)
                    // Clicks inside the dialog do not reach the scrim.
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(
                        col()
                            .gap(px(12.))
                            .p(px(24.))
                            .child(text(title, p.text).h2())
                            .children(failed.map(|why| {
                                banner(p.fail, "Could not delete", why, p).bg(p.bg_app)
                            }))
                            .child(text(body, p.text).body())
                            .child(
                                text(
                                    "You cannot undo this. Export a report first if you may need it.",
                                    p.muted,
                                )
                                .body(),
                            ),
                    )
                    .child(
                        row()
                            .gap(px(12.))
                            .px(px(24.))
                            .py(px(16.))
                            .border_t_1()
                            .border_color(p.border)
                            .child(
                                link("delete-export", export, p).on_click(
                                    ui.on(move |vm, _, cx| vm.export_run(export_id, 0, cx)),
                                ),
                            )
                            .child(rest())
                            .child(
                                secondary("delete-keep", keep, Btn::Medium, p)
                                    .track_focus(&ui.view.keep)
                                    .on_click(close(ui)),
                            )
                            .child(
                                danger("delete-confirm", delete, p)
                                    .on_click(ui.on(|vm, _, cx| vm.confirm_delete(cx))),
                            ),
                    ),
            ),
    )
}
