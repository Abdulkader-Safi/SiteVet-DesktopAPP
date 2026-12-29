//! One finding in full, as a page or the whole site has it.

use gpui_kit::base::SelectableText;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sitevet::Finding;

use super::Ui;
use super::components::*;
use super::theme::{Palette, TextStyles};
use crate::model::format::count;
use crate::model::report::finding_text;

/// The finding with everything it says. All of it can be selected.
pub fn card(id: impl Into<ElementId>, f: &Finding, url: &str, p: &Palette) -> Stateful<Div> {
    panel(p)
        .id(id)
        .flex_none()
        .gap(px(12.))
        .p(px(16.))
        .child(
            row()
                .flex_wrap()
                .gap(px(12.))
                .child(badge(f.status, p))
                .child(
                    rest_wrapping()
                        .title()
                        .text_color(p.text)
                        .child(SelectableText::new("title", f.title.clone())),
                )
                .child(
                    div()
                        .flex_none()
                        .mono_small()
                        .text_color(p.muted)
                        .child(SelectableText::new("rule", f.rule_id.clone())),
                )
                .child(
                    secondary("copy", "Copy", Btn::Small, p).on_click(copies(finding_text(f, url))),
                ),
        )
        .child(
            div()
                .body()
                .text_color(p.text)
                .child(SelectableText::new("message", f.message.clone())),
        )
        .when_some(f.evidence.clone(), |d, e| {
            d.child(evidence(p).child(SelectableText::new("evidence", e)))
        })
        .when_some(f.fix.clone(), |d, fix| {
            d.child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(12.))
                    .child(text("How to fix", p.accent_text).small_medium().flex_none())
                    .child(
                        rest()
                            .small()
                            .text_color(p.text)
                            .child(SelectableText::new("fix", fix)),
                    ),
            )
        })
}

/// The box with what the check found in the page.
pub fn evidence(p: &Palette) -> Div {
    div()
        .p(px(12.))
        .bg(p.bg_app)
        .border_1()
        .border_color(p.border)
        .mono()
        .text_color(p.text)
}

/// "Also on 20 other pages. See the issue"
pub fn also_on(ix: usize, rule: &str, others: usize, ui: &Ui) -> Div {
    let p = &ui.p;
    let rule = rule.to_string();
    let what = match others {
        0 => "Only on this page.".to_string(),
        n => format!("Also on {}.", count(n, "other page")),
    };
    row()
        .gap(px(6.))
        .pt(px(12.))
        .border_t_1()
        .border_color(p.border)
        .child(small(what, p.muted))
        .child(
            link(("see-issue", ix), "See the issue", p)
                .on_click(ui.on(move |vm, window, cx| vm.go_to_issue(&rule, window, cx))),
        )
}

#[cfg(test)]
mod tests {
    // Named one by one: the glob would bring in gpui's own `test` over the built-in one.
    use gpui_kit::prelude::*;
    use gpui_kit::{
        Context, FocusHandle, Modifiers, MouseButton, TestAppContext, VisualTestContext, Window,
        WindowOptions, div, point, px,
    };
    use sitevet::Finding;

    use super::card;

    struct Card(FocusHandle, Finding);

    impl Render for Card {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let p = cx.global::<crate::view::theme::Appearance>().pal;
            div()
                .track_focus(&self.0)
                .size_full()
                .child(card("card", &self.1, "https://a.com/x", &p).w(px(800.)))
        }
    }

    /// Drag across a card and press the copy keys, then click its Copy button.
    #[gpui_kit::test]
    fn finding_text_can_be_selected_and_copied(cx: &mut TestAppContext) {
        let finding: Finding = serde_json::from_str(
            r#"{"rule_id":"links/weak","category":"links","title":"Weak anchor text","status":"warn",
                "severity":"warning","message":"1 generic link","details":null,"evidence":"click here",
                "fix":"Describe the destination.","key":"k"}"#,
        )
        .unwrap();
        let window = cx.update(|cx| {
            gpui_kit::init(cx);
            crate::view::theme::init(true, cx);
            gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
                let focus = cx.focus_handle();
                window.focus(&focus, cx);
                cx.new(|_| Card(focus, finding))
            })
            .unwrap()
            .0
        });
        let mut cx = VisualTestContext::from_window(window, cx);
        cx.run_until_parked();
        let copied = |cx: &mut VisualTestContext| {
            cx.read_from_clipboard()
                .and_then(|c| c.text())
                .unwrap_or_default()
        };

        // From just left of the title, down across the card to its bottom-right corner.
        let mut at = point(px(88.), px(32.));
        cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
        for step in 1..=30 {
            at = point(px(88. + 23. * step as f32), px(32. + 5. * step as f32));
            cx.simulate_mouse_move(at, Some(MouseButton::Left), Modifiers::default());
        }
        cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
        cx.run_until_parked();
        cx.simulate_keystrokes("secondary-c");
        let text = copied(&mut cx);
        for part in [
            "Weak anchor text",
            "links/weak",
            "1 generic link",
            "click here",
            "Describe the destination.",
        ] {
            assert!(text.contains(part), "{part:?} missing from {text:?}");
        }

        cx.simulate_click(point(px(760.), px(32.)), Modifiers::default());
        assert!(copied(&mut cx).ends_with("Page: https://a.com/x"));
    }
}
