//! Issues: one row per rule on the left, how to fix it and where it happens on the right.

use gpui_kit::base::SelectableText;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sitevet::Status;

use super::Ui;
use super::components::*;
use super::finding::evidence;
use super::theme::{Palette, TextStyles};
use crate::model::format::{count, path_of};
use crate::model::report::{Group, Issue, PageFilter};
use crate::model::settings::category_name;
use crate::view_model::menu::Menu;

/// Pages listed under a group before "Show 13 more pages".
const PAGES: usize = 5;
/// Groups listed before "Show 12 more".
const GROUPS: usize = 10;

pub fn issue_row(ix: usize, i: &Issue, active: bool, p: &Palette) -> Stateful<Div> {
    let mut place = category_name(i.category);
    if i.site_wide {
        place.push_str(", site-wide");
    }
    list_row(("issue", ix), i.title.to_string(), active, p)
        .child(row().w(px(62.)).flex_none().child(badge(i.status, p)))
        .child(two_lines(
            text(i.title.to_string(), p.text).body_medium(),
            small(place, p.muted),
        ))
        .child(small(i.where_label(), p.muted).whitespace_nowrap())
        .child(icon("chevron-right", 16., p.muted))
}

/// The 440px list beside a detail pane. It narrows in a small window.
pub fn list_pane(tools: Div, list: impl IntoElement, p: &Palette) -> Div {
    col()
        .w(px(440.))
        .min_w(px(360.))
        .h_full()
        .border_r_1()
        .border_color(p.border)
        .child(
            tools
                .flex()
                .flex_col()
                .flex_none()
                .gap(px(12.))
                .p(px(16.))
                .border_b_1()
                .border_color(p.border),
        )
        .child(list)
}

pub fn category_select(ui: &Ui) -> Div {
    let name = match &ui.vm.category {
        Some(c) => category_name(c),
        None => "All categories".into(),
    };
    select(Menu::Category, name, ui).w(px(168.))
}

pub fn tab(ui: &Ui, issues: &[Issue]) -> AnyElement {
    let (vm, p) = (ui.vm, &ui.p);
    let list = vm.issue_list(issues, ui.cx);
    let n = list.counts;
    let filters = [
        ("All", PageFilter::All, n.fail + n.warn + n.info),
        ("Fail", PageFilter::Fail, n.fail),
        ("Warn", PageFilter::Warn, n.warn),
        ("Info", PageFilter::Info, n.info),
    ];
    let tools = col()
        .child(row().gap(px(8.)).children(filters.map(|(name, f, n)| {
            filter(name, name, Some(n), vm.issue_filter == f, p)
                .on_click(ui.on(move |vm, _, cx| vm.set_issue_filter(f, cx)))
        })))
        .child(
            row()
                .gap(px(8.))
                .child(search(&vm.issue_search, Some("/"), ui))
                .child(category_select(ui)),
        );
    let open = list.open.map(|i| i.rule_id);
    let rows = col()
        .id("issue-list")
        .role(Role::ListBox)
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .children(list.rows.iter().enumerate().map(|(ix, i)| {
            let rule = i.rule_id.to_string();
            issue_row(ix, i, Some(i.rule_id) == open, p)
                .on_click(ui.on(move |vm, _, cx| vm.show_issue(&rule, cx)))
        }))
        .when(list.rows.is_empty(), |d| {
            let query = vm.issue_search.read(ui.cx).value();
            d.child(nothing(ui, "issue", query.trim(), issues.len()))
        });
    div()
        .flex()
        .flex_1()
        .min_h_0()
        .child(list_pane(tools, rows, p))
        .child(match list.open {
            Some(i) => detail(ui, i),
            None if issues.is_empty() => {
                empty("No issues", "Every check in this run passed.", p).into_any_element()
            }
            None => empty(
                "Nothing selected",
                "Pick an issue to see how to fix it and where it happens.",
                p,
            )
            .into_any_element(),
        })
        .into_any_element()
}

/// The list is empty because of a search or filter, or because there is nothing.
pub fn nothing(ui: &Ui, noun: &str, query: &str, hidden: usize) -> Div {
    let p = &ui.p;
    if hidden == 0 {
        return empty(
            format!("No {noun}s"),
            format!("This run has no {noun}s to list."),
            p,
        );
    }
    let title = if query.is_empty() {
        format!("No {noun} fits these filters")
    } else {
        format!("No {noun} matches \"{query}\"")
    };
    let are = if hidden == 1 { "is" } else { "are" };
    let by = if query.is_empty() {
        "these filters"
    } else {
        "this search"
    };
    empty(
        title,
        format!("{} {are} hidden by {by}.", count(hidden, noun)),
        p,
    )
    .child(
        secondary(
            "clear-search",
            if query.is_empty() {
                "Clear filters"
            } else {
                "Clear search"
            },
            Btn::Small,
            p,
        )
        .on_click(ui.on(|vm, window, cx| vm.clear_search(window, cx))),
    )
}

/// What the issue is and how far it reaches.
fn summary(i: &Issue) -> String {
    let message = i.finding.message.trim_end_matches('.');
    let mut s = match (i.pages, i.hits.len()) {
        (0, _) => format!("{message}. It is about the whole site."),
        // The message of one page's finding, when there is only one.
        (_, 1) => format!("{message}."),
        (pages, hits) if hits > pages => {
            format!(
                "On {}, {} in total.",
                count(pages, "page"),
                count(hits, "element")
            )
        }
        (pages, _) if i.site_wide => format!("{message}. It is on {}.", count(pages, "page")),
        (pages, _) => format!("On {}.", count(pages, "page")),
    };
    if !matches!(i.status, Status::Fail | Status::Warn) {
        s.push_str(" Info does not change the score.");
    }
    s
}

fn detail(ui: &Ui, i: &Issue) -> AnyElement {
    let (vm, p) = (ui.vm, &ui.p);
    let groups = i.groups();
    let shared = groups
        .first()
        .filter(|g| !i.site_wide && g.evidence.is_some() && g.rows.len() > 2)
        .map(|g| match (g.rows.len(), i.pages) {
            (n, all) if n == all => format!(
                "All {n} pages have the same element. One change in the shared template should clear them."
            ),
            (n, all) => format!(
                "{n} of the {all} pages have the same element. One change in the shared template should clear them."
            ),
        });
    let all_groups = vm.open.contains("group-all");
    let shown = if all_groups {
        groups.len()
    } else {
        groups.len().min(GROUPS)
    };
    let more = groups.len() - shown;
    // Keyed by rule, so each issue opens scrolled to its top.
    content(SharedString::from(format!("issue-{}", i.rule_id)))
        .child(
            col()
                .flex_none()
                .gap(px(8.))
                .child(
                    row()
                        .flex_wrap()
                        .gap(px(12.))
                        .child(badge(i.status, p))
                        .child(
                            rest_wrapping()
                                .h2()
                                .text_color(p.text)
                                .child(SelectableText::new("title", i.title.to_string())),
                        )
                        .child(
                            secondary("ticket", "Copy for a ticket", Btn::Small, p)
                                .on_click(copies(i.ticket())),
                        ),
                )
                .child(
                    div()
                        .body()
                        .text_color(p.text)
                        .child(SelectableText::new("summary", summary(i))),
                )
                .child(
                    div()
                        .mono_small()
                        .text_color(p.muted)
                        .child(SelectableText::new("rule", i.rule_id.to_string())),
                ),
        )
        .children(i.finding.fix.clone().map(|fix| {
            col()
                .flex_none()
                .gap(px(8.))
                .p(px(16.))
                .bg(p.accent_tint)
                .border_l_4()
                .border_color(p.accent_text)
                .child(text("How to fix", p.text).body_medium())
                .child(
                    div()
                        .body()
                        .text_color(p.text)
                        .child(SelectableText::new("fix", fix)),
                )
                .children(shared.map(|s| small(s, p.text)))
        }))
        .when(!groups.is_empty(), |d| {
            d.child(
                col()
                    .flex_none()
                    .gap(px(12.))
                    .child(text("Where it happens", p.text).title())
                    .children(
                        groups[..shown]
                            .iter()
                            .enumerate()
                            .map(|(g, gr)| group(ui, g, gr, i)),
                    )
                    .when(more > 0, |d| {
                        d.child(
                            link("more-groups", format!("Show {more} more"), p)
                                .on_click(ui.on(|vm, _, cx| vm.toggle_open("group-all", cx))),
                        )
                    }),
            )
        })
        .into_any_element()
}

/// The pages that share one piece of evidence. The first group starts open.
fn group(ui: &Ui, g: usize, group: &Group, i: &Issue) -> Div {
    let (vm, p) = (ui.vm, &ui.p);
    let (fold, all) = (format!("group-fold-{g}"), format!("group-pages-{g}"));
    let open = vm.open.contains(&fold) != (g == 0);
    let shown = if vm.open.contains(&all) {
        group.rows.len()
    } else {
        group.rows.len().min(PAGES)
    };
    let more = group.rows.len() - shown;
    let urls: Vec<&str> = group.rows.iter().map(|r| r.url).collect();
    let pages = count(group.rows.len(), "page");
    let where_ = match group.evidence {
        Some(_) if i.site_wide => pages,
        Some(_) if group.rows.len() > 1 => format!("Same element on {pages}"),
        _ => format!("On {pages}"),
    };
    // Without evidence the message is all there is to tell pages apart.
    let says = group.evidence.is_none();
    let head_id = ("group", g);
    panel(p)
        .child(
            row()
                .gap(px(12.))
                .px(px(16.))
                .py(px(12.))
                .child(small(where_, p.muted).flex_1())
                .child(
                    secondary(("copy-pages", g), "Copy pages", Btn::Small, p)
                        .on_click(copies(urls.join("\n"))),
                )
                .child(
                    icon_button(
                        head_id,
                        if open {
                            "Hide the pages"
                        } else {
                            "Show the pages"
                        },
                        if open {
                            "chevron-down"
                        } else {
                            "chevron-right"
                        },
                        32.,
                        p,
                    )
                    .aria_expanded(open)
                    .on_click(ui.on(move |vm, _, cx| vm.toggle_open(&fold, cx))),
                ),
        )
        .children(group.evidence.map(|e| {
            div().px(px(16.)).pb(px(12.)).child(
                evidence(p)
                    .id(("evidence", g))
                    .child(SelectableText::new("evidence", e.to_string())),
            )
        }))
        .when(open, |d| {
            d.child(
                col()
                    .px(px(16.))
                    .pb(px(8.))
                    .child(
                        line(p)
                            .gap(px(16.))
                            .h(px(32.))
                            .child(small("Page", p.muted).flex_1())
                            .child(if says {
                                small("What it found", p.muted).flex_1()
                            } else {
                                small("Elements", p.muted).w(px(72.)).text_right()
                            })
                            .child(small("Page score", p.muted).w(px(72.)).text_right())
                            .child(div().w(px(16.))),
                    )
                    .children(group.rows[..shown].iter().enumerate().map(|(n, r)| {
                        let url = r.url.to_string();
                        let path = path_of(r.url);
                        let raised = p.bg_raised;
                        // A site-wide finding can name a page the crawl did not keep.
                        let known = r.page.is_some();
                        press(
                            SharedString::from(format!("page-{g}-{n}")),
                            Role::Link,
                            path.clone(),
                            p,
                        )
                        .gap(px(16.))
                        .h(px(41.))
                        .border_b_1()
                        .border_color(p.border)
                        .hover(move |s| s.bg(raised))
                        .child(text(path, p.text).mono().flex_1().min_w_0().truncate())
                        .child(if says {
                            small(r.message.to_string(), p.muted)
                                .flex_1()
                                .min_w_0()
                                .truncate()
                        } else {
                            text(r.elements.to_string(), p.muted)
                                .mono()
                                .w(px(72.))
                                .text_right()
                        })
                        .child(
                            row()
                                .w(px(72.))
                                .flex_none()
                                .justify_end()
                                .children(r.page.map(|page| score_chip(page.score, p))),
                        )
                        .child(icon(
                            if known { "chevron-right" } else { "external" },
                            16.,
                            p.muted,
                        ))
                        .on_click(ui.on(move |vm, window, cx| {
                            if known {
                                vm.go_to_page(&url, window, cx);
                            } else {
                                cx.open_url(&url);
                            }
                        }))
                    }))
                    .when(more > 0, |d| {
                        d.child(
                            link(
                                ("more-pages", g),
                                format!("Show {}", count(more, "more page")),
                                p,
                            )
                            .h(px(36.))
                            .on_click(ui.on(move |vm, _, cx| vm.toggle_open(&all, cx))),
                        )
                    }),
            )
        })
}
