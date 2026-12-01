//! The lock screen: nothing from the store is on screen or in memory.

use std::f32::consts::PI;
use std::time::Duration;

use gpui_kit::component::input::Input;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::{LockState, Passr};
use crate::theme::{self, Palette};
use crate::ui::widgets::{self, drag_region, icon};

impl Passr {
    pub(crate) fn render_lock_screen(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = theme::palette(cx);
        let checking = self.lock == LockState::Checking;
        let unlocking = self.lock == LockState::Unlocking;
        let error = match &self.lock {
            LockState::Locked { error } => error.clone(),
            _ => None,
        };

        let badge = div()
            .size(px(84.))
            .rounded_full()
            .bg(p.accent_soft)
            .border_1()
            .border_color(p.accent.opacity(0.25))
            .flex()
            .items_center()
            .justify_center()
            .child(icon(
                if unlocking { "lock-open" } else { "lock" },
                34.,
                p.accent,
            ));
        let badge: AnyElement = if unlocking {
            badge
                .with_animation(
                    "lock-breathe",
                    Animation::new(Duration::from_millis(1600))
                        .repeat()
                        .with_easing(pulsating_between(0.55, 1.)),
                    |el, t| el.opacity(t),
                )
                .into_any_element()
        } else {
            badge.into_any_element()
        };

        let action: AnyElement = if checking {
            div()
                .h(px(40.))
                .flex()
                .items_center()
                .child(widgets::spinner("checking", 18., p.text_muted))
                .into_any_element()
        } else {
            self.passphrase_field(unlocking, error.is_some(), &p, window, cx)
        };

        let hint: SharedString = match &self.lock_note {
            Some(note) => note.clone(),
            None => "Your GPG key's passphrase. gpg-agent remembers it for a while.".into(),
        };

        div()
            .id("lock-screen")
            .size_full()
            .flex()
            .flex_col()
            .bg(linear_gradient(
                180.,
                linear_color_stop(p.detail, 0.),
                linear_color_stop(p.list, 1.),
            ))
            .child(
                drag_region("lock-drag", window, cx)
                    .h(px(52.))
                    .w_full()
                    .flex_none(),
            )
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(14.))
                    .pb(px(70.))
                    .child(badge)
                    .child(
                        div()
                            .mt(px(8.))
                            .text_size(px(22.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(if checking { "passr" } else { "passr is locked" }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .text_size(px(12.5))
                            .text_color(p.text_muted)
                            .child(icon("hard-drive", 12., p.text_faint))
                            .child(self.store.pretty_root())
                            .when(self.loaded, |el| {
                                el.child("·").child(format!(
                                    "{} item{}",
                                    self.entries.len(),
                                    if self.entries.len() == 1 { "" } else { "s" }
                                ))
                            }),
                    )
                    .child(div().mt(px(14.)).child(action))
                    .child(div().h(px(18.)).when_some(error, |el, e| {
                        el.child(
                            div()
                                .max_w(px(380.))
                                .text_center()
                                .text_size(px(12.5))
                                .text_color(p.danger)
                                .child(e)
                                .with_animation(
                                    SharedString::from(format!(
                                        "unlock-error-{}",
                                        self.unlock_attempts
                                    )),
                                    Animation::new(Duration::from_millis(300))
                                        .with_easing(ease_out_quint()),
                                    |el, t| el.opacity(t),
                                ),
                        )
                    }))
                    .when(!checking, |el| {
                        el.child(
                            div()
                                .max_w(px(360.))
                                .text_center()
                                .text_size(px(11.5))
                                .text_color(p.text_faint)
                                .child(hint),
                        )
                    })
                    .with_animation(
                        "lock-in",
                        Animation::new(Duration::from_millis(420)).with_easing(ease_out_quint()),
                        |el, t| el.opacity(t).mt(px((1. - t) * 12.)),
                    ),
            )
    }

    /// The passphrase field, with its submit button inside. It shakes when
    /// a passphrase is turned down, the way a login window does.
    fn passphrase_field(
        &self,
        unlocking: bool,
        failed: bool,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let focused = self
            .passphrase
            .read(cx)
            .focus_handle(cx)
            .contains_focused(window, cx);
        let border = if failed {
            p.danger
        } else if focused {
            p.accent
        } else {
            p.border
        };

        let submit: AnyElement = if unlocking {
            div()
                .size(px(28.))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .child(widgets::spinner("unlocking", 15., p.accent))
                .into_any_element()
        } else {
            let accent = p.accent;
            div()
                .id("unlock-submit")
                .size(px(28.))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(accent)
                .cursor_pointer()
                .hover(move |s| s.bg(accent.opacity(0.85)))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(icon("arrow-right", 15., p.accent_text))
                .on_click(cx.listener(|this, _, window, cx| this.unlock(window, cx)))
                .into_any_element()
        };

        let ring = if failed { p.danger } else { p.accent };
        let attempts = self.unlock_attempts;
        div()
            .relative()
            .w(px(300.))
            .h(px(40.))
            .pl(px(12.))
            .pr(px(6.))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded(px(12.))
            .bg(p.input)
            .border_1()
            .border_color(border)
            .when(focused || failed, |el| {
                el.shadow(vec![BoxShadow {
                    color: ring.opacity(0.22),
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(0.),
                    spread_radius: px(3.),
                    inset: false,
                }])
            })
            .when(unlocking, |el| el.opacity(0.7))
            .child(icon("key-round", 15., p.text_faint))
            .child(
                div().flex_1().min_w_0().child(
                    Input::new(&self.passphrase)
                        .appearance(false)
                        .disabled(unlocking),
                ),
            )
            .child(submit)
            .with_animation(
                SharedString::from(format!("passphrase-shake-{attempts}")),
                Animation::new(Duration::from_millis(if attempts == 0 { 1 } else { 460 })),
                |el, t| {
                    // A damped wobble: three swings that die away.
                    let dx = (t * PI * 6.).sin() * 9. * (1. - t);
                    el.left(px(dx))
                },
            )
            .into_any_element()
    }
}
