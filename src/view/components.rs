//! Components from the "Components v2" page of the Figma file.

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sitevet::Status;

use super::Ui;
use super::theme::{MONO, Palette, TextStyles};
use crate::model::format::thousands;
use crate::model::report::status_word;
use crate::view_model::menu::Menu;

// ---- Layout ----

pub fn row() -> Div {
    div().flex().items_center()
}

pub fn col() -> Div {
    div().flex().flex_col()
}

/// Takes the space that is left, and may shrink.
pub fn rest() -> Div {
    div().flex_1().min_w_0()
}

/// Takes the rest of a wrapping row. What follows moves to the next line before this gets
/// too narrow to read.
pub fn rest_wrapping() -> Div {
    div().flex_1().min_w(px(200.))
}

pub fn text(t: impl Into<SharedString>, color: Hsla) -> Div {
    div().text_color(color).child(t.into())
}

pub fn small(t: impl Into<SharedString>, color: Hsla) -> Div {
    text(t, color).small()
}

pub fn icon(name: &'static str, size: f32, color: Hsla) -> Svg {
    svg()
        .path(SharedString::from(format!("icons/{name}.svg")))
        .size(px(size))
        .flex_none()
        .text_color(color)
}

pub fn marker(color: Hsla, size: f32) -> Div {
    div().flex_none().size(px(size)).bg(color)
}

// ---- Things to press ----

/// The base of everything that can be pressed: reachable with Tab, pressed with Enter or
/// Space, named for screen readers, and ringed while the keyboard is on it.
pub fn press(
    id: impl Into<ElementId>,
    role: Role,
    name: impl Into<SharedString>,
    p: &Palette,
) -> Stateful<Div> {
    let ring = p.accent_text;
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .tab_index(0)
        .role(role)
        .aria_label(name)
        .cursor_pointer()
        .focus_visible(move |s| {
            s.shadow(vec![BoxShadow {
                color: ring,
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(2.),
                inset: true,
            }])
        })
}

#[derive(Clone, Copy, PartialEq)]
pub enum Btn {
    Small,
    Medium,
    Large,
}

impl Btn {
    fn height(self) -> f32 {
        match self {
            Btn::Small => 32.,
            Btn::Medium => 36.,
            Btn::Large => 40.,
        }
    }
}

fn button(id: impl Into<ElementId>, name: SharedString, size: Btn, p: &Palette) -> Stateful<Div> {
    let b = press(id, Role::Button, name.clone(), p)
        .justify_center()
        .gap(px(8.))
        .h(px(size.height()))
        .whitespace_nowrap();
    let b = if size == Btn::Large {
        b.body_medium()
    } else {
        b.small_medium()
    };
    b.child(name)
}

/// The one main button of a screen.
pub fn primary(
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
    size: Btn,
    p: &Palette,
) -> Stateful<Div> {
    // The ring would not show on lime, so it takes the text colour.
    let ring = p.accent_on;
    button(id, name.into(), size, p)
        .px(px(if size == Btn::Large { 20. } else { 12. }))
        .bg(p.accent_bg)
        .text_color(p.accent_on)
        .hover(|s| s.opacity(0.9))
        .focus_visible(move |s| {
            s.shadow(vec![BoxShadow {
                color: ring,
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(2.),
                inset: true,
            }])
        })
}

pub fn secondary(
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
    size: Btn,
    p: &Palette,
) -> Stateful<Div> {
    let raised = p.bg_raised;
    button(id, name.into(), size, p)
        .px(px(if size == Btn::Small { 12. } else { 16. }))
        .border_1()
        .border_color(p.border_strong)
        .text_color(p.text)
        .hover(move |s| s.bg(raised))
}

pub fn danger(
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
    p: &Palette,
) -> Stateful<Div> {
    let raised = p.bg_raised;
    button(id, name.into(), Btn::Medium, p)
        .px(px(16.))
        .border_1()
        .border_color(p.fail)
        .text_color(p.fail)
        .hover(move |s| s.bg(raised))
}

/// Text in the accent colour: "See the issue", "Clear".
pub fn link(id: impl Into<ElementId>, name: impl Into<SharedString>, p: &Palette) -> Stateful<Div> {
    let name = name.into();
    press(id, Role::Link, name.clone(), p)
        .small_medium()
        .text_color(p.accent_text)
        .whitespace_nowrap()
        .hover(|s| s.underline())
        .child(name)
}

/// A square button with an icon in it.
pub fn icon_button(
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
    glyph: &'static str,
    size: f32,
    p: &Palette,
) -> Stateful<Div> {
    let raised = p.bg_raised;
    press(id, Role::Button, name, p)
        .justify_center()
        .size(px(size))
        .hover(move |s| s.bg(raised))
        .child(icon(glyph, 16., p.muted))
}

/// Deletes a row. Shows while the mouse is on the row or the keyboard is on the button.
pub fn trash(
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
    group: SharedString,
    p: &Palette,
) -> Stateful<Div> {
    icon_button(id, name, "trash", 32., p)
        .opacity(0.)
        .group_hover(group, |s| s.opacity(1.))
        .focus_visible(|s| s.opacity(1.))
}

/// 34x18 switch. The row it sits in is what gets pressed.
pub fn switch(on: bool, p: &Palette) -> Div {
    let base = row().flex_none().w(px(34.)).h(px(18.)).px(px(3.));
    if on {
        base.bg(p.accent_bg)
            .justify_end()
            .child(marker(p.accent_on, 12.))
    } else {
        base.bg(p.bg_raised)
            .border_1()
            .border_color(p.border_strong)
            .child(marker(p.muted, 12.))
    }
}

pub fn tab(id: &'static str, count: Option<usize>, active: bool, p: &Palette) -> Stateful<Div> {
    let (muted, fg) = (p.muted, p.text);
    press(id, Role::Tab, id, p)
        .aria_selected(active)
        .relative()
        .gap(px(6.))
        .h(px(44.))
        .body_medium()
        .whitespace_nowrap()
        .text_color(if active { fg } else { muted })
        .hover(move |s| s.text_color(fg))
        .child(id)
        .children(count.map(|n| small(thousands(n as u64), muted)))
        .when(active, |d| {
            d.child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .h(px(2.))
                    .bg(p.accent_text),
            )
        })
}

/// "Fail 2": one of a row of filters.
pub fn filter(
    id: impl Into<ElementId>,
    name: &'static str,
    count: Option<usize>,
    active: bool,
    p: &Palette,
) -> Stateful<Div> {
    let fg = p.text;
    press(id, Role::Button, name, p)
        .aria_selected(active)
        .gap(px(6.))
        .h(px(32.))
        .px(px(if count.is_some() { 10. } else { 12. }))
        .border_1()
        .border_color(if active { p.text } else { p.border })
        .when(active, |d| d.bg(p.bg_raised))
        .small_medium()
        .whitespace_nowrap()
        .text_color(if active { p.text } else { p.muted })
        .hover(move |s| s.text_color(fg))
        .child(name)
        .children(count.map(|n| small(n.to_string(), p.muted)))
}

/// A category to pick.
pub fn chip(id: &'static str, name: &'static str, on: bool, p: &Palette) -> Stateful<Div> {
    let fg = p.text;
    press(id, Role::CheckBox, name, p)
        .aria_toggled(on.into())
        .gap(px(6.))
        .h(px(32.))
        .px(px(12.))
        .border_1()
        .border_color(if on { p.accent_text } else { p.border })
        .when(on, |d| {
            d.bg(p.accent_tint).child(icon("check", 16., p.accent_text))
        })
        .small_medium()
        .text_color(if on { p.text } else { p.muted })
        .hover(move |s| s.text_color(fg))
        .child(name)
}

// ---- Status and scores ----

pub fn status_color(status: Status, p: &Palette) -> Hsla {
    match status {
        Status::Pass => p.pass,
        Status::Fail => p.fail,
        Status::Warn => p.warn,
        _ => p.info,
    }
}

pub fn badge(status: Status, p: &Palette) -> Div {
    let c = status_color(status, p);
    row()
        .flex_none()
        .gap(px(6.))
        .h(px(22.))
        .px(px(8.))
        .bg(p.bg_surface)
        .border_1()
        .border_color(c)
        .child(marker(c, 6.))
        .child(text(status_word(status), c).mono_label())
}

/// A score outlined in its band colour: good 90+, fair 50 to 89, poor below 50.
pub fn score_chip(score: u8, p: &Palette) -> Div {
    outlined(score.to_string(), p.band(score), p)
}

/// The chip of a run that has nothing to score, or a page that did not answer.
pub fn no_score(p: &Palette) -> Div {
    outlined("None".into(), p.muted, p)
}

fn outlined(t: String, c: Hsla, p: &Palette) -> Div {
    row()
        .flex_none()
        .justify_center()
        .w(px(44.))
        .h(px(26.))
        .bg(p.bg_surface)
        .border_1()
        .border_color(c)
        .mono()
        .text_color(c)
        .child(t)
}

pub fn bar(fraction: f32, color: Hsla, h: f32, p: &Palette) -> Div {
    div()
        .w_full()
        .h(px(h))
        .flex_none()
        .bg(p.border)
        .child(div().h_full().w(relative(fraction.clamp(0., 1.))).bg(color))
}

// ---- Cards and rows ----

pub fn panel(p: &Palette) -> Div {
    col().bg(p.bg_surface).border_1().border_color(p.border)
}

pub fn card_head(title: impl Into<SharedString>, sub: impl Into<SharedString>, p: &Palette) -> Div {
    let sub = sub.into();
    row().flex_wrap().gap(px(12.)).p(px(16.)).child(
        col()
            .flex_1()
            .min_w(px(160.))
            .gap(px(4.))
            .child(text(title, p.text).title())
            .when(!sub.is_empty(), |d| d.child(small(sub, p.muted))),
    )
}

/// The narrowest a main column gets before the one beside it narrows.
pub const MAIN_MIN: f32 = 470.;

/// The padded part of a card that holds plain lines.
pub fn lines() -> Div {
    col().px(px(16.)).pb(px(8.))
}

/// A line of a list or a card with a rule under it.
pub fn line(p: &Palette) -> Div {
    row().flex_none().border_b_1().border_color(p.border)
}

pub fn key_value(key: impl Into<SharedString>, value: impl Into<SharedString>, p: &Palette) -> Div {
    key_value_in(key, value, p.text, p)
}

pub fn key_value_in(
    key: impl Into<SharedString>,
    value: impl Into<SharedString>,
    color: Hsla,
    p: &Palette,
) -> Div {
    line(p)
        .gap(px(12.))
        .py(px(8.))
        .child(small(key, p.muted).flex_none())
        .child(
            text(value, color)
                .small_medium()
                .flex_1()
                .min_w_0()
                .text_right(),
        )
}

/// A 64px row of a list that opens something beside it.
pub fn list_row(
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
    active: bool,
    p: &Palette,
) -> Stateful<Div> {
    let raised = p.bg_raised;
    press(id, Role::ListBoxOption, name, p)
        .aria_selected(active)
        .relative()
        .gap(px(12.))
        .w_full()
        .h(px(64.))
        .px(px(16.))
        .border_b_1()
        .border_color(p.border)
        .hover(move |s| s.bg(raised))
        .when(active, |d| {
            d.bg(raised).child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .bottom_0()
                    .w(px(2.))
                    .bg(p.accent_text),
            )
        })
}

/// Two lines of text that fill a row, each cut off when it is too long.
pub fn two_lines(top: Div, below: Div) -> Div {
    col()
        .flex_1()
        .min_w_0()
        .gap(px(2.))
        .child(top.truncate())
        .child(below.truncate())
}

/// A strip with a coloured edge that explains the state of a screen.
pub fn banner(
    color: Hsla,
    title: impl Into<SharedString>,
    message: impl Into<SharedString>,
    p: &Palette,
) -> Div {
    row()
        .flex_none()
        .gap(px(12.))
        .py(px(12.))
        .px(px(16.))
        .bg(p.bg_surface)
        .border_l_4()
        .border_color(color)
        .child(
            col()
                .flex_1()
                .min_w_0()
                .gap(px(2.))
                .child(text(title, p.text).body_medium())
                .child(small(message, p.muted)),
        )
}

/// What a list, card or pane says when there is nothing in it.
pub fn empty(title: impl Into<SharedString>, message: impl Into<SharedString>, p: &Palette) -> Div {
    let message = message.into();
    col()
        .flex_1()
        .items_center()
        .justify_center()
        .gap(px(12.))
        .p(px(24.))
        .child(
            col()
                .items_center()
                .gap(px(4.))
                .max_w(px(420.))
                .text_center()
                .child(text(title, p.text).title())
                .when(!message.is_empty(), |d| {
                    d.child(text(message, p.muted).body())
                }),
        )
}

/// A section title with a muted line under it.
pub fn heading(title: impl Into<SharedString>, sub: impl Into<SharedString>, p: &Palette) -> Div {
    let sub = sub.into();
    col()
        .gap(px(4.))
        .child(text(title, p.text).h2())
        .when(!sub.is_empty(), |d| d.child(small(sub, p.muted)))
}

/// The bar across the top of every screen.
pub fn header(ui: &Ui) -> Div {
    let p = &ui.p;
    row()
        .flex_none()
        .gap(px(12.))
        .h(px(64.))
        .px(px(24.))
        .bg(p.bg_sunken)
        .border_b_1()
        .border_color(p.border)
        .when(!ui.vm.sidebar, |d| {
            d.child(
                icon_button("show-sidebar", "Show the sidebar", "layout-sidebar", 28., p).on_click(
                    ui.on(|vm, _, cx| {
                        vm.sidebar = true;
                        cx.notify();
                    }),
                ),
            )
        })
}

pub fn page_header(ui: &Ui, title: impl Into<SharedString>, sub: impl Into<SharedString>) -> Div {
    let p = &ui.p;
    header(ui)
        .child(text(title, p.text).title().flex_none())
        .child(small(sub, p.muted).flex_1().min_w_0().truncate())
}

/// The scrolling part under a header.
pub fn content(id: impl Into<ElementId>) -> Stateful<Div> {
    col()
        .id(id)
        .flex_1()
        .min_w_0()
        .min_h_0()
        .overflow_y_scroll()
        .p(px(24.))
        .gap(px(24.))
}

/// Main column with a 376px column beside it, which narrows in a small window.
pub fn columns(main: Div, side: Div) -> Div {
    div()
        .flex()
        .flex_none()
        .items_start()
        .gap(px(24.))
        .child(main.flex_1().min_w(px(MAIN_MIN)))
        .child(side.w(px(376.)).min_w(px(280.)))
}

/// "Press to copy" text goes to the clipboard.
pub fn copies(text: String) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(text.clone()))
}

// ---- Fields ----

fn focused(input: &Entity<InputState>, ui: &Ui) -> bool {
    input.read(ui.cx).focus_handle(ui.cx).is_focused(ui.window)
}

/// Search with the key that jumps to it.
pub fn search(input: &Entity<InputState>, key: Option<&'static str>, ui: &Ui) -> Div {
    let p = &ui.p;
    row()
        .flex_1()
        .min_w_0()
        .gap(px(8.))
        .h(px(32.))
        .px(px(8.))
        .bg(p.bg_input)
        .border_1()
        .border_color(if focused(input, ui) {
            p.accent_text
        } else {
            p.border
        })
        .child(icon("search", 14., p.muted))
        .child(
            rest()
                .body()
                .child(Input::new(input).appearance(false).px_0()),
        )
        .children(key.map(|k| {
            text(k, p.muted)
                .flex_none()
                .px(px(4.))
                .border_1()
                .border_color(p.border)
                .mono_small()
        }))
}

/// A 40px box to type in.
pub fn text_box(input: &Entity<InputState>, wrong: bool, ui: &Ui) -> Div {
    let p = &ui.p;
    let on = focused(input, ui);
    let edge = match (wrong, on) {
        (true, _) => p.fail,
        (_, true) => p.accent_text,
        _ => p.muted,
    };
    row()
        .w_full()
        .h(px(40.))
        // The border grows inward when it is 2px, so the text stays put.
        .px(px(if on { 11. } else { 12. }))
        .bg(p.bg_input)
        .border_color(edge)
        .map(|d| if on { d.border_2() } else { d.border_1() })
        .font_family(MONO)
        .text_color(p.text)
        .child(Input::new(input).appearance(false).px_0())
}

/// Label, box, and a hint that turns into the error when there is one.
pub fn field(
    name: &'static str,
    hint: &'static str,
    error: Option<&str>,
    input: &Entity<InputState>,
    ui: &Ui,
) -> Div {
    let p = &ui.p;
    col()
        .flex_1()
        .min_w_0()
        .gap(px(6.))
        .child(text(name, p.text).small_medium().truncate())
        .child(text_box(input, error.is_some(), ui))
        .children(match error {
            Some(e) => Some(small(e.to_string(), p.fail)),
            None => (!hint.is_empty()).then(|| small(hint, p.muted)),
        })
}

// ---- Menus ----

/// A closed select, with its menu under it when that is the open one.
pub fn select(menu: Menu, name: impl Into<SharedString>, ui: &Ui) -> Div {
    let p = &ui.p;
    let name = name.into();
    let open = ui.vm.menu == Some(menu);
    let trigger = press(
        SharedString::from(format!("{menu:?}")),
        Role::ComboBox,
        name.clone(),
        p,
    )
    .aria_expanded(open)
    .w_full()
    .gap(px(8.))
    .h(px(32.))
    .pl(px(12.))
    .pr(px(8.))
    .bg(p.bg_input)
    .border_1()
    .border_color(if open { p.accent_text } else { p.border })
    .small_medium()
    .text_color(p.text)
    .child(rest().truncate().child(name))
    .child(icon("chevron-down", 16., p.muted))
    .on_click(ui.on(move |vm, _, cx| vm.open_menu(menu, cx)));
    div()
        .flex_none()
        .child(trigger)
        .when(open, |d| d.child(menu_list(menu, ui)))
}

fn menu_list(menu: Menu, ui: &Ui) -> impl IntoElement + use<> {
    let p = &ui.p;
    let lines = ui
        .vm
        .menu_items(menu)
        .into_iter()
        .enumerate()
        .map(|(i, item)| {
            let at = ui.vm.menu_at == i;
            let raised = p.bg_raised;
            row()
                .id(("menu", i))
                .role(Role::MenuItem)
                .aria_label(item.label.clone())
                .aria_selected(item.on)
                .flex_none()
                .gap(px(8.))
                .h(px(36.))
                .px(px(12.))
                .cursor_pointer()
                .when(item.on, |d| d.bg(p.accent_tint))
                .when(at && !item.on, |d| d.bg(raised))
                .when(at, |d| d.border_1().border_color(p.accent_text).px(px(11.)))
                .hover(move |s| s.bg(raised))
                .child(
                    text(item.label, p.text)
                        .small_medium()
                        .flex_1()
                        .whitespace_nowrap(),
                )
                .when(!item.note.is_empty(), |d| {
                    d.child(small(item.note, p.muted).whitespace_nowrap())
                })
                .when(item.on, |d| d.child(icon("check", 16., p.accent_text)))
                .on_click(ui.on(move |vm, _, cx| {
                    if let Some(item) = vm.menu_items(menu).into_iter().nth(i) {
                        vm.pick_from_menu(item.pick, cx);
                    }
                }))
        });
    popup(px(4.), None, ui)
        .id("menu")
        .role(Role::Menu)
        .min_w(px(180.))
        .max_h(px(520.))
        .overflow_y_scroll()
        .track_scroll(&ui.view.menu_scroll)
        .p(px(4.))
        .children(lines)
        .map(|d| deferred(anchored().snap_to_window_with_margin(px(8.)).child(d)).with_priority(1))
}

/// The box of a menu that floats over the page.
pub fn popup(top: Pixels, width: Option<Pixels>, ui: &Ui) -> Div {
    let p = &ui.p;
    col()
        .mt(top)
        .when_some(width, |d, w| d.w(w))
        .bg(p.bg_surface)
        .border_1()
        .border_color(p.border_strong)
        .text_color(p.text)
        .occlude()
}
