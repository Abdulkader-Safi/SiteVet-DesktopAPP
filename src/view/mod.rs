//! What is on screen. Every function here reads the view model through `Ui` and returns
//! elements. Clicks call back into the view model.

pub mod assets;
mod batch;
mod changes;
mod components;
mod finding;
mod first_run;
mod history;
mod issues;
mod measurements;
mod new_audit;
mod options;
mod overview;
mod pages;
mod running;
mod settings;
mod shell;
mod site_wide;
pub mod theme;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::view_model::menu::Menu;
use crate::view_model::{Focus, Screen, Tab, ViewModel};
use theme::Palette;

/// What a view function needs: the state to read, a way to change it, and the colours.
pub struct Ui<'a> {
    pub vm: &'a ViewModel,
    pub p: Palette,
    pub dark: bool,
    pub window: &'a Window,
    pub cx: &'a App,
    handle: Entity<ViewModel>,
    view: &'a AppView,
}

impl Ui<'_> {
    /// An event listener that changes the view model.
    pub fn on<E, F>(&self, f: F) -> impl Fn(&E, &mut Window, &mut App) + 'static + use<E, F>
    where
        E: 'static,
        F: Fn(&mut ViewModel, &mut Window, &mut Context<ViewModel>) + 'static,
    {
        let vm = self.handle.clone();
        move |_, window, cx| vm.update(cx, |vm, cx| f(vm, window, cx))
    }

    /// The same for a button inside a row that is a button too: the press stops here.
    pub fn inside<F>(&self, f: F) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static + use<F>
    where
        F: Fn(&mut ViewModel, &mut Window, &mut Context<ViewModel>) + 'static,
    {
        let act = self.on::<ClickEvent, F>(f);
        move |ev, window, cx| {
            cx.stop_propagation();
            act(ev, window, cx);
        }
    }
}

pub struct AppView {
    vm: Entity<ViewModel>,
    focus: FocusHandle,
    /// The safe button of the delete dialog.
    keep: FocusHandle,
    menu_scroll: ScrollHandle,
}

impl AppView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let vm = cx.new(|cx| ViewModel::new(window, cx));
        cx.observe_in(&vm, window, |this, vm, window, cx| {
            if let Some(focus) = vm.update(cx, |vm, _| vm.focus_next.take()) {
                let handle = match focus {
                    Focus::App => this.focus.clone(),
                    Focus::Keep => this.keep.clone(),
                    Focus::StartUrl => vm.read(cx).form.start_url.read(cx).focus_handle(cx),
                };
                window.focus(&handle, cx);
            }
            if vm.read(cx).menu.is_some() {
                this.menu_scroll.scroll_to_item(vm.read(cx).menu_at);
            }
            cx.notify();
        })
        .detach();
        cx.observe_window_appearance(window, |_, window, cx| {
            theme::follow_system(window.appearance(), cx);
        })
        .detach();
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            vm,
            focus,
            keep: cx.focus_handle(),
            menu_scroll: ScrollHandle::new(),
        }
    }

    fn on_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let m = &ev.keystroke.modifiers;
        if m.platform || m.control || m.alt || m.function {
            return;
        }
        let key = ev.keystroke.key.as_str();
        let used = self.vm.update(cx, |vm, cx| {
            if vm.menu_key(key, cx) {
                return true;
            }
            if key == "escape" && vm.pending_delete.is_some() {
                vm.close_delete(cx);
                return true;
            }
            false
        });
        if used {
            cx.stop_propagation();
            return;
        }
        let vm = self.vm.read(cx);
        let typing = [
            &vm.site_search,
            &vm.issue_search,
            &vm.page_search,
            &vm.passed_search,
        ]
        .into_iter()
        .chain([&vm.form.start_url, &vm.form.paste])
        .chain(&vm.form.editor.inputs)
        .chain(&vm.defaults_editor.inputs)
        .any(|i| i.read(cx).focus_handle(cx).is_focused(window));
        if typing {
            if key == "escape" {
                window.focus(&self.focus, cx);
            }
            return;
        }
        if vm.pending_delete.is_some() {
            return;
        }
        let on = |tab| vm.screen == Screen::Report && vm.tab == tab && vm.site().is_some();
        let search = match key {
            "p" if vm.sidebar && !vm.sites.is_empty() => vm.site_search.clone(),
            "/" if on(Tab::Issues) => vm.issue_search.clone(),
            "/" if on(Tab::Pages) => vm.page_search.clone(),
            "c" if on(Tab::Issues) || on(Tab::Pages) => {
                self.vm
                    .update(cx, |vm, cx| vm.open_menu(Menu::Category, cx));
                cx.stop_propagation();
                return;
            }
            _ => return,
        };
        search.update(cx, |s, cx| s.focus(window, cx));
        cx.stop_propagation();
    }
}

impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = cx.global::<theme::Appearance>();
        let ui = Ui {
            vm: self.vm.read(cx),
            p: look.pal,
            dark: look.dark,
            window,
            cx,
            handle: self.vm.clone(),
            view: self,
        };
        let vm = ui.vm;
        let p = ui.p;
        let body = match vm.screen {
            Screen::FirstRun => first_run::screen(&ui),
            Screen::NewAudit => new_audit::screen(&ui),
            Screen::Settings => settings::screen(&ui),
            Screen::Running(i) => running::screen(&ui, i),
            Screen::Batch => batch::screen(&ui),
            Screen::Report => shell::report(&ui),
        };
        div()
            .id("app")
            .track_focus(&self.focus)
            .relative()
            .flex()
            .size_full()
            .bg(p.bg_app)
            .text_color(p.text)
            .font_family(theme::SANS)
            .when(vm.sidebar, |d| d.child(shell::sidebar(&ui)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_hidden()
                    .child(body),
            )
            // Under an open menu, so a click anywhere else only closes it.
            .when(vm.menu.is_some(), |d| {
                d.child(
                    div()
                        .absolute()
                        .inset_0()
                        .occlude()
                        .on_mouse_down(MouseButton::Left, ui.on(|vm, _, cx| vm.close_menu(cx))),
                )
            })
            .children(shell::export_toast(&ui))
            .children(shell::delete_dialog(&ui))
            .on_key_down(cx.listener(Self::on_key))
    }
}
