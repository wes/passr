//! Small building blocks shared across the window.

use std::f32::consts::PI;
use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::generator::{CharClass, char_class};
use crate::secret::{Strength, StrengthLevel};
use crate::theme::{self, Palette};

pub fn icon(name: &str, size: f32, color: Hsla) -> Svg {
    svg()
        .path(SharedString::from(format!("icons/{name}.svg")))
        .size(px(size))
        .flex_none()
        .text_color(color)
}

pub fn mono_font(cx: &App) -> SharedString {
    use gpui_kit::component::ActiveTheme as _;
    cx.theme().mono_font_family.clone()
}

/// A rounded tile with the entry's initial, coloured from its name.
pub fn avatar(name: &str, size: f32) -> Div {
    let (from, to) = theme::avatar_colors(name);
    let letter = name
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "•".into());
    div()
        .size(px(size))
        .flex_none()
        .rounded(px(size * 0.28))
        .bg(linear_gradient(
            150.,
            linear_color_stop(from, 0.),
            linear_color_stop(to, 1.),
        ))
        .flex()
        .items_center()
        .justify_center()
        .text_color(gpui_kit::white())
        .text_size(px(size * 0.44))
        .font_weight(FontWeight::SEMIBOLD)
        .child(letter)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonStyle {
    Primary,
    Secondary,
    Danger,
    Ghost,
}

pub fn button(
    id: impl Into<ElementId>,
    label: &str,
    style: ButtonStyle,
    p: &Palette,
) -> Stateful<Div> {
    let (bg, fg, hover, border) = match style {
        ButtonStyle::Primary => (p.accent, p.accent_text, p.accent.opacity(0.88), None),
        ButtonStyle::Danger => (p.danger, gpui_kit::white(), p.danger.opacity(0.88), None),
        ButtonStyle::Secondary => (p.card, p.text, p.card_hover, Some(p.border)),
        ButtonStyle::Ghost => (gpui_kit::transparent_black(), p.accent, p.accent_soft, None),
    };
    div()
        .id(id.into())
        .h(px(32.))
        .px(px(14.))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .rounded(px(8.))
        .bg(bg)
        .text_color(fg)
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .when_some(border, |el, b| el.border_1().border_color(b))
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .active(|s| s.opacity(0.8))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(label.to_string())
}

pub fn icon_button(id: impl Into<ElementId>, name: &str, p: &Palette) -> Stateful<Div> {
    let hover = p.hover;
    div()
        .id(id.into())
        .size(px(28.))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(px(7.))
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .active(|s| s.opacity(0.7))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(icon(name, 15., p.text_muted))
}

/// A keyboard shortcut hint, e.g. ⌘K.
pub fn kbd(text: &str, p: &Palette) -> Div {
    div()
        .px(px(5.))
        .h(px(18.))
        .flex()
        .items_center()
        .rounded(px(4.))
        .border_1()
        .border_color(p.border)
        .text_size(px(11.))
        .text_color(p.text_faint)
        .child(text.to_string())
}

/// A concealed value: a fixed row of dots, so the length doesn't leak.
pub fn mask_dots(color: Hsla) -> Div {
    div()
        .h(px(20.))
        .flex()
        .items_center()
        .gap(px(4.))
        .children((0..10).map(move |_| div().size(px(6.)).rounded_full().bg(color)))
}

/// A rotating ring, for work in progress.
pub fn spinner(id: impl Into<ElementId>, size: f32, color: Hsla) -> impl IntoElement {
    icon("loader-circle", size, color).with_animation(
        id.into(),
        Animation::new(Duration::from_millis(800)).repeat(),
        |svg, t| svg.with_transformation(Transformation::rotate(radians(t * 2. * PI))),
    )
}

/// `text` with the bytes at `positions` drawn in `hl`.
pub fn highlighted(text: &str, positions: &[usize], hl: Hsla, offset: usize) -> StyledText {
    let mut ranges: Vec<(std::ops::Range<usize>, HighlightStyle)> = Vec::new();
    for &pos in positions {
        let Some(local) = pos.checked_sub(offset) else {
            continue;
        };
        if local >= text.len() || !text.is_char_boundary(local) {
            continue;
        }
        let end = local + text[local..].chars().next().map_or(1, |c| c.len_utf8());
        match ranges.last_mut() {
            Some((r, _)) if r.end == local => r.end = end,
            _ => ranges.push((
                local..end,
                HighlightStyle {
                    color: Some(hl),
                    font_weight: Some(FontWeight::BOLD),
                    ..Default::default()
                },
            )),
        }
    }
    StyledText::new(text.to_string()).with_highlights(ranges)
}

/// A password with digits and symbols tinted, as 1Password does, so 0/O and
/// l/1 can be told apart.
pub fn coloured_password(pw: &str, p: &Palette) -> StyledText {
    let mut ranges = Vec::new();
    for (i, c) in pw.char_indices() {
        let color = match char_class(c) {
            CharClass::Letter => continue,
            CharClass::Digit => p.digit,
            CharClass::Symbol => p.symbol,
        };
        ranges.push((
            i..i + c.len_utf8(),
            HighlightStyle {
                color: Some(color),
                ..Default::default()
            },
        ));
    }
    StyledText::new(pw.to_string()).with_highlights(ranges)
}

pub fn strength_color(level: StrengthLevel, p: &Palette) -> Hsla {
    match level {
        StrengthLevel::Empty => p.text_faint,
        StrengthLevel::Weak => p.danger,
        StrengthLevel::Fair => p.warning,
        StrengthLevel::Strong => p.success,
        StrengthLevel::Excellent => p.accent,
    }
}

/// Four segments that fill as the password gets stronger.
pub fn strength_meter(s: &Strength, p: &Palette, show_bits: bool) -> Div {
    let filled = match s.level {
        StrengthLevel::Empty => 0,
        StrengthLevel::Weak => 1,
        StrengthLevel::Fair => 2,
        StrengthLevel::Strong => 3,
        StrengthLevel::Excellent => 4,
    };
    let color = strength_color(s.level, p);
    let track = p.divider;
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .child(div().flex().gap(px(3.)).children((0..4).map(move |i| {
            div()
                .w(px(22.))
                .h(px(4.))
                .rounded(px(2.))
                .bg(if i < filled { color } else { track })
        })))
        .child(
            div()
                .text_size(px(11.5))
                .text_color(color)
                .font_weight(FontWeight::MEDIUM)
                .child(s.level.label()),
        )
        .when(show_bits && s.bits > 0, |el| {
            el.child(
                div()
                    .text_size(px(11.5))
                    .text_color(p.text_faint)
                    .child(format!("~{} bits", s.bits)),
            )
        })
}

/// A circular countdown: `remaining` is the fraction of the period left.
pub fn countdown_ring(remaining: f32, size: f32, color: Hsla, track: Hsla) -> impl IntoElement {
    let remaining = remaining.clamp(0., 1.);
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let stroke = px(2.5);
            let r = (size / 2.) - 2.;
            let center = bounds.center();
            let pt = |angle: f32| {
                point(
                    center.x + px(r * angle.sin()),
                    center.y - px(r * angle.cos()),
                )
            };

            // Track: two half-circles, since a single arc can't close.
            let mut builder = PathBuilder::stroke(stroke);
            builder.move_to(pt(0.));
            builder.arc_to(point(px(r), px(r)), px(0.), false, true, pt(PI));
            builder.arc_to(
                point(px(r), px(r)),
                px(0.),
                false,
                true,
                pt(2. * PI - 0.0001),
            );
            if let Ok(path) = builder.build() {
                window.paint_path(path, track);
            }

            if remaining > 0.001 {
                let end = remaining * 2. * PI;
                let mut builder = PathBuilder::stroke(stroke);
                builder.move_to(pt(0.));
                if end > PI {
                    builder.arc_to(point(px(r), px(r)), px(0.), false, true, pt(PI));
                }
                builder.arc_to(
                    point(px(r), px(r)),
                    px(0.),
                    false,
                    true,
                    pt(end.min(2. * PI - 0.0001)),
                );
                if let Ok(path) = builder.build() {
                    window.paint_path(path, color);
                }
            }
        },
    )
    .size(px(size))
    .flex_none()
}

/* ── window dragging ─────────────────────────────────────────── */

#[derive(Default)]
struct DragState {
    should_move: bool,
}

/// An empty stretch of "title bar" that moves the window when dragged and
/// zooms it on double-click, as a native title bar would.
pub fn drag_region(id: &'static str, window: &mut Window, cx: &mut App) -> Stateful<Div> {
    let state = window.use_keyed_state(ElementId::Name(id.into()), cx, |_, _| DragState::default());
    let down = state.clone();
    let up = state.clone();
    let out = state.clone();
    let mv = state;
    div()
        .id(id)
        .window_control_area(WindowControlArea::Drag)
        .on_mouse_down(MouseButton::Left, move |e, window, cx| {
            if e.click_count >= 2 {
                window.titlebar_double_click();
                return;
            }
            down.update(cx, |s, _| s.should_move = true);
        })
        .on_mouse_up(MouseButton::Left, move |_, _, cx| {
            up.update(cx, |s, _| s.should_move = false);
        })
        .on_mouse_down_out(move |_, _, cx| {
            out.update(cx, |s, _| s.should_move = false);
        })
        .on_mouse_move(move |_, window, cx| {
            if mv.read(cx).should_move {
                mv.update(cx, |s, _| s.should_move = false);
                window.start_window_move();
            }
        })
}
