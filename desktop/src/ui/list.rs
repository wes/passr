//! The middle column: search and the item list.

use std::ops::Range;
use std::time::Duration;

use gpui_kit::component::input::Input;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::{Nav, NewItem, Passr};
use crate::theme::{self, Palette};
use crate::ui::sidebar::TITLEBAR_HEIGHT;
use crate::ui::widgets::{self, avatar, drag_region, highlighted, icon};

pub const LIST_WIDTH: f32 = 300.;
const ROW_HEIGHT: f32 = 54.;

impl Passr {
    pub(crate) fn render_list(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = theme::palette(cx);
        let title: SharedString = match &self.nav {
            Nav::All => "All Items".into(),
            Nav::Recent => "Recently Modified".into(),
            Nav::Folder(f) => f.rsplit('/').next().unwrap_or(f).to_string().into(),
        };
        let count = self.rows.len();

        let body: AnyElement = if let Some(err) = &self.load_error {
            empty_state("triangle-alert", "Can't open the store", err, p.danger, &p)
                .into_any_element()
        } else if !self.loaded {
            div().flex_1().into_any_element()
        } else if self.rows.is_empty() {
            let (heading, detail): (String, String) = if !self.query.trim().is_empty() {
                (
                    "No matches".into(),
                    format!("Nothing matches “{}”.", self.query.trim()),
                )
            } else if self.entries.is_empty() {
                (
                    "Your store is empty".into(),
                    "Press ⌘N to add your first item.".into(),
                )
            } else {
                ("Nothing here".into(), "This list is empty.".into())
            };
            empty_state("search", &heading, &detail, p.text_faint, &p).into_any_element()
        } else {
            uniform_list(
                "items",
                count,
                cx.processor(|this, range: Range<usize>, _window, cx| this.render_rows(range, cx)),
            )
            .track_scroll(&self.list_scroll)
            .flex_1()
            .min_h_0()
            .pb(px(8.))
            .into_any_element()
        };

        div()
            .w(px(LIST_WIDTH))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .bg(p.list)
            .border_r_1()
            .border_color(p.divider)
            .child(
                drag_region("list-drag", window, cx)
                    .h(px(TITLEBAR_HEIGHT))
                    .flex_none()
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .child(self.render_search(&p, window, cx)),
            )
            .child(
                div()
                    .h(px(34.))
                    .flex_none()
                    .pl(px(18.))
                    .pr(px(10.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_baseline()
                            .gap(px(8.))
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_size(px(13.5))
                                    .child(title),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(p.text_faint)
                                    .child(count.to_string()),
                            ),
                    )
                    .child(
                        widgets::icon_button("new-item", "plus", &p)
                            .tooltip(|window, cx| {
                                gpui_kit::component::tooltip::Tooltip::new("New item")
                                    .action(&NewItem, Some(crate::app::CONTEXT))
                                    .build(window, cx)
                            })
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.on_new_item(&NewItem, window, cx)
                            })),
                    ),
            )
            .child(body)
    }

    fn render_search(
        &self,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let focused = self
            .search
            .read(cx)
            .focus_handle(cx)
            .contains_focused(window, cx);
        let has_query = !self.query.is_empty();
        div()
            .id("search-box")
            .key_context("SearchBox")
            .w_full()
            .h(px(30.))
            .pl(px(9.))
            .pr(px(6.))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded(px(8.))
            .bg(if p.dark { p.input } else { p.detail })
            .border_1()
            .border_color(if focused { p.accent } else { p.border })
            .when(focused, |el| {
                el.shadow(vec![BoxShadow {
                    color: p.accent.opacity(0.22),
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(0.),
                    spread_radius: px(3.),
                    inset: false,
                }])
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(icon(
                "search",
                14.,
                if focused { p.accent } else { p.text_faint },
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Input::new(&self.search).appearance(false)),
            )
            .when(has_query, |el| {
                el.child(
                    div()
                        .id("clear-search")
                        .size(px(18.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .cursor_pointer()
                        .bg(p.divider)
                        .hover(|s| s.opacity(0.7))
                        .child(icon("x", 11., p.text_muted))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.clear_search(window, cx);
                            this.focus_search(window, cx);
                        })),
                )
            })
            .when(!has_query && !focused, |el| el.child(widgets::kbd("⌘K", p)))
    }

    fn render_rows(&mut self, range: Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let p = theme::palette(cx);
        let mut out = Vec::with_capacity(range.len());
        for ix in range {
            let Some(row) = self.rows.get(ix) else { break };
            let entry = &self.entries[row.entry];
            let selected = self.selected.as_deref() == Some(entry.path.as_str());
            let name_start = if entry.folder.is_empty() {
                0
            } else {
                entry.folder.len() + 1
            };
            let (name_hl, sub_hl, sub_color) = if selected {
                (
                    p.selection_text,
                    p.selection_text,
                    p.selection_text.opacity(0.75),
                )
            } else {
                (p.accent, p.accent, p.text_muted)
            };

            let subtitle: Option<AnyElement> = (!entry.folder.is_empty()).then(|| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .min_w_0()
                    .child(icon("folder", 11., sub_color))
                    .child(div().truncate().text_color(sub_color).child(highlighted(
                        &entry.folder,
                        &row.positions,
                        sub_hl,
                        0,
                    )))
                    .into_any_element()
            });

            let path = entry.path.clone();
            let hover = p.hover;
            out.push(
                div()
                    .id(ix)
                    .h(px(ROW_HEIGHT))
                    .px(px(8.))
                    .child(
                        div()
                            .size_full()
                            .px(px(10.))
                            .flex()
                            .items_center()
                            .gap(px(11.))
                            .rounded(px(9.))
                            .when(selected, |el| {
                                el.bg(p.selection).text_color(p.selection_text)
                            })
                            .when(!selected, |el| el.hover(move |s| s.bg(hover)))
                            .child(avatar(&entry.name, 32.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(13.5))
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(highlighted(
                                                &entry.name,
                                                &row.positions,
                                                name_hl,
                                                name_start,
                                            )),
                                    )
                                    .when_some(subtitle, |el, sub| {
                                        el.child(div().text_size(px(12.)).min_w_0().child(sub))
                                    }),
                            ),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.select_path(path.clone(), window, cx);
                    }))
                    .into_any_element(),
            );
        }
        out
    }
}

pub fn empty_state(
    icon_name: &str,
    heading: &str,
    detail: &str,
    tint: Hsla,
    p: &Palette,
) -> impl IntoElement {
    div()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .px(px(28.))
        .pb(px(40.))
        .child(
            div()
                .size(px(44.))
                .rounded_full()
                .bg(p.divider)
                .flex()
                .items_center()
                .justify_center()
                .mb(px(4.))
                .child(icon(icon_name, 20., tint)),
        )
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(14.))
                .child(heading.to_string()),
        )
        .child(
            div()
                .text_size(px(12.5))
                .text_color(p.text_muted)
                .text_center()
                .child(detail.to_string()),
        )
        .with_animation(
            SharedString::from(format!("empty-{heading}")),
            Animation::new(Duration::from_millis(260)).with_easing(ease_out_quint()),
            |el, t| el.opacity(t),
        )
}
