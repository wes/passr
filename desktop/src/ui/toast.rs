//! Toasts, and the clipboard countdown in the sidebar.

use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::{Passr, ToastKind};
use crate::theme::{self, Palette};
use crate::ui::widgets::icon;

pub const ENTER_DURATION: Duration = Duration::from_millis(320);
pub const EXIT_DURATION: Duration = Duration::from_millis(220);

impl Passr {
    pub(crate) fn render_toast(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let p = theme::palette(cx);
        let toast = self.toast.as_ref()?;
        let (icon_name, tint) = match toast.kind {
            ToastKind::Success => ("circle-check", p.success),
            ToastKind::Info => ("info", p.accent),
            ToastKind::Error => ("circle-alert", p.danger),
        };
        let detail = toast
            .countdown
            .map(|d| format!("Clears in {}s", d.as_secs()));

        let pill = div()
            .max_w(px(520.))
            .flex()
            .items_center()
            .gap(px(9.))
            .pl(px(12.))
            .pr(px(16.))
            .py(px(9.))
            .rounded(px(12.))
            .bg(p.toast)
            .text_color(p.toast_text)
            .shadow_lg()
            .child(icon(icon_name, 16., tint))
            .child(
                div()
                    .min_w_0()
                    .font_weight(FontWeight::MEDIUM)
                    .child(toast.message.clone()),
            )
            .when_some(detail, |el, d| {
                el.child(div().text_color(p.toast_text.opacity(0.55)).child(d))
            });

        let hold = toast.shown_for.saturating_sub(ENTER_DURATION);
        Some(
            div()
                .absolute()
                .bottom(px(22.))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(pill)
                .with_animations(
                    ("toast", toast.id as usize),
                    vec![
                        Animation::new(ENTER_DURATION).with_easing(ease_out_quint()),
                        Animation::new(hold),
                        Animation::new(EXIT_DURATION).with_easing(ease_in_out),
                    ],
                    |el, phase, t| match phase {
                        0 => el.opacity(t).bottom(px(22. - (1. - t) * 16.)),
                        1 => el,
                        _ => el.opacity(1. - t).bottom(px(22. - t * 6.)),
                    },
                )
                .into_any_element(),
        )
    }

    /// While a copied secret is waiting to be wiped, show how long is left.
    pub(crate) fn render_clipboard_pill(
        &self,
        p: &Palette,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (left, fraction) = self.clipboard_remaining()?;
        let secs = left.as_secs() + 1;
        let accent = p.accent;
        Some(
            div()
                .id("clipboard-pill")
                .mx(px(2.))
                .mb(px(2.))
                .px(px(10.))
                .pt(px(8.))
                .pb(px(9.))
                .rounded(px(9.))
                .bg(p.accent_soft)
                .flex()
                .flex_col()
                .gap(px(7.))
                .cursor_pointer()
                .hover(|s| s.opacity(0.85))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(7.))
                        .text_size(px(12.))
                        .child(icon("clipboard-check", 13., accent))
                        .child(div().flex_1().child(format!("Clipboard clears in {secs}s")))
                        .child(div().text_color(accent).text_size(px(11.5)).child("Clear")),
                )
                .child(
                    div()
                        .h(px(3.))
                        .w_full()
                        .rounded(px(2.))
                        .bg(p.divider)
                        .child(
                            div()
                                .h_full()
                                .rounded(px(2.))
                                .bg(accent)
                                .w(relative(fraction)),
                        ),
                )
                .on_click(cx.listener(|this, _, _, cx| this.clear_clipboard_now(cx)))
                .with_animation(
                    "clipboard-pill-in",
                    Animation::new(Duration::from_millis(300)).with_easing(ease_out_quint()),
                    |el, t| el.opacity(t),
                )
                .into_any_element(),
        )
    }
}
