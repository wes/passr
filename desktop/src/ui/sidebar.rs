//! The left column: smart lists, the folder tree, and lock.

use std::f32::consts::{FRAC_PI_2, TAU};
use std::time::Duration;

use gpui_kit::base::{Spring, spring};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::{Lock, Nav, Passr};
use crate::theme::{self, Palette};
use crate::ui::widgets::{self, drag_region, icon};

pub const SIDEBAR_WIDTH: f32 = 228.;
pub const TITLEBAR_HEIGHT: f32 = 52.;

impl Passr {
    pub(crate) fn render_sidebar(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = theme::palette(cx);
        let total = self.entries.len();

        let mut nav = div()
            .id("sidebar-nav")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(10.))
            .pb(px(12.))
            .flex()
            .flex_col()
            .gap(px(1.))
            .child(self.nav_item("nav-all", "All Items", Some(total), Nav::All, &p, cx))
            .child(self.nav_item("nav-recent", "Recently Modified", None, Nav::Recent, &p, cx));

        if !self.folders.is_empty() {
            nav = nav.child(
                div()
                    .mt(px(18.))
                    .mb(px(4.))
                    .px(px(8.))
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text_faint)
                    .child("FOLDERS"),
            );
            let rows: Vec<_> = self
                .folders
                .iter()
                .map(|f| {
                    (
                        f.path.clone(),
                        f.name.clone(),
                        f.depth,
                        f.count,
                        f.has_children,
                    )
                })
                .collect();
            for (path, name, depth, count, has_children) in rows {
                nav = nav.child(self.folder_item(
                    path,
                    name,
                    depth,
                    count,
                    has_children,
                    &p,
                    window,
                    cx,
                ));
            }
        }

        div()
            .w(px(SIDEBAR_WIDTH))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .bg(p.sidebar)
            .border_r_1()
            .border_color(p.divider)
            .child(
                drag_region("sidebar-drag", window, cx)
                    .h(px(TITLEBAR_HEIGHT))
                    .w_full()
                    .flex_none(),
            )
            .child(nav)
            .child(self.render_sidebar_footer(&p, window, cx))
    }

    fn nav_item(
        &self,
        id: &'static str,
        label: &'static str,
        count: Option<usize>,
        target: Nav,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active = self.nav == target;
        let hover = p.hover;
        div()
            .id(id)
            .h(px(30.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(9.))
            .rounded(px(7.))
            .cursor_pointer()
            .when(active, |el| el.bg(p.nav_active))
            .when(!active, |el| el.hover(move |s| s.bg(hover)))
            .child(
                div()
                    .flex_1()
                    .truncate()
                    .font_weight(if active {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::NORMAL
                    })
                    .child(label),
            )
            .when_some(count, |el, n| {
                el.child(
                    div()
                        .text_size(px(11.5))
                        .text_color(p.text_faint)
                        .child(n.to_string()),
                )
            })
            .on_click(
                cx.listener(move |this, _, window, cx| this.set_nav(target.clone(), window, cx)),
            )
    }

    #[allow(clippy::too_many_arguments)]
    fn folder_item(
        &self,
        path: String,
        name: String,
        depth: usize,
        count: usize,
        has_children: bool,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active = matches!(&self.nav, Nav::Folder(f) if *f == path);
        let expanded = self.expanded.contains(&path);
        let hover = p.hover;
        let rotation = spring(
            ("folder-chevron", SharedString::from(path.clone())),
            if expanded { 1. } else { 0. },
            Spring::new(Duration::from_millis(220)),
            window,
            cx,
        );

        let toggle_path = path.clone();
        let chevron = div()
            .id(SharedString::from(format!("chev-{path}")))
            .size(px(16.))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .rounded(px(4.))
            .when(has_children, |el| {
                el.cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .child(
                        icon("chevron-right", 12., p.text_faint).with_transformation(
                            Transformation::rotate(radians(rotation * FRAC_PI_2)),
                        ),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.toggle_folder(&toggle_path, cx);
                    }))
            });

        let target = Nav::Folder(path.clone());
        div()
            .id(SharedString::from(format!("folder-{path}")))
            .h(px(28.))
            .pl(px(4. + depth as f32 * 14.))
            .pr(px(8.))
            .flex()
            .items_center()
            .gap(px(4.))
            .rounded(px(7.))
            .cursor_pointer()
            .when(active, |el| el.bg(p.nav_active))
            .when(!active, |el| el.hover(move |s| s.bg(hover)))
            .child(chevron)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    // A touch quieter than the smart lists above, so the tree
                    // reads as secondary.
                    .text_color(if active { p.text } else { p.text.opacity(0.78) })
                    .font_weight(if active {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::NORMAL
                    })
                    .child(name),
            )
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(p.text_faint)
                    .child(count.to_string()),
            )
            .on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
                // Double-click a parent folder to open or close it.
                if e.click_count() >= 2 && has_children {
                    if let Nav::Folder(f) = &target {
                        this.toggle_folder(f, cx);
                    }
                    return;
                }
                this.set_nav(target.clone(), window, cx);
            }))
    }

    fn render_sidebar_footer(
        &self,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let hover = p.hover;
        div()
            .flex_none()
            .px(px(10.))
            .pt(px(8.))
            .pb(px(10.))
            .border_t_1()
            .border_color(p.divider)
            .flex()
            .flex_col()
            .gap(px(6.))
            .children(self.render_clipboard_pill(p, window, cx))
            .children(self.store.is_git().then(|| self.render_sync_row(p, cx)))
            .child(
                div()
                    .id("lock-button")
                    .h(px(30.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(9.))
                    .rounded(px(7.))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .child(icon("lock", 15., p.text_muted))
                    .child(div().flex_1().child("Lock"))
                    .child(widgets::kbd("⌘L", p))
                    .on_click(cx.listener(|this, _, window, cx| this.lock(&Lock, window, cx))),
            )
            .child(
                div()
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(11.))
                    .text_color(p.text_faint)
                    .child(icon(
                        if self.store.is_git() {
                            "git-branch"
                        } else {
                            "hard-drive"
                        },
                        11.,
                        p.text_faint,
                    ))
                    .child(div().truncate().child(self.store.pretty_root())),
            )
            .child(self.render_version_row(p, cx))
    }

    /// The running version, and — when the daily check found a newer release
    /// on GitHub — a button that downloads it.
    fn render_version_row(&self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(11.))
            .text_color(p.text_faint)
            .child(format!("passr {}", crate::update::CURRENT))
            .child(div().flex_1())
            .when_some(self.update_available.clone(), |el, latest| {
                el.child(
                    div()
                        .id("update-now")
                        .px(px(7.))
                        .py(px(2.))
                        .rounded(px(6.))
                        .bg(p.accent_soft)
                        .text_color(p.accent)
                        .font_weight(FontWeight::MEDIUM)
                        .cursor_pointer()
                        .hover(|s| s.opacity(0.8))
                        .child("Update now")
                        .tooltip(move |window, cx| {
                            gpui_kit::component::tooltip::Tooltip::new(format!(
                                "Download passr {latest}"
                            ))
                            .build(window, cx)
                        })
                        .on_click(
                            cx.listener(|_, _, _, cx| cx.open_url(crate::update::DOWNLOAD_URL)),
                        ),
                )
            })
    }

    /// "Sync" with, on the right, where the store stands against its remote:
    /// a check when in step, counts to push (↑) and pull (↓) otherwise.
    fn render_sync_row(&self, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let hover = p.hover;

        let state: Option<AnyElement> = if self.syncing {
            Some(
                div()
                    .text_size(px(11.5))
                    .text_color(p.text_faint)
                    .child("Syncing…")
                    .into_any_element(),
            )
        } else {
            match self.git_status {
                None => None,
                Some(s) if !s.has_upstream => Some(
                    div()
                        .text_size(px(11.5))
                        .text_color(p.text_faint)
                        .child("No upstream")
                        .into_any_element(),
                ),
                // `dirty` is deliberately not shown: pass commits every
                // write, and a stray untracked file isn't worth a badge.
                Some(s) if s.ahead == 0 && s.behind == 0 => {
                    Some(icon("check", 13., p.success).into_any_element())
                }
                Some(s) => {
                    let mut counts = div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(11.5))
                        .text_color(p.text_muted);
                    if s.ahead > 0 {
                        counts = counts.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(1.))
                                .child(icon("arrow-up", 11., p.accent))
                                .child(s.ahead.to_string()),
                        );
                    }
                    if s.behind > 0 {
                        counts = counts.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(1.))
                                .child(icon("arrow-down", 11., p.warning))
                                .child(s.behind.to_string()),
                        );
                    }
                    Some(counts.into_any_element())
                }
            }
        };

        let sync_icon = if self.syncing {
            icon("refresh-cw", 15., p.accent)
                .with_animation(
                    "sync-spin",
                    Animation::new(Duration::from_millis(900)).repeat(),
                    |el, t| el.with_transformation(Transformation::rotate(radians(t * TAU))),
                )
                .into_any_element()
        } else {
            icon("refresh-cw", 15., p.text_muted).into_any_element()
        };

        div()
            .id("sync-button")
            .h(px(30.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(9.))
            .rounded(px(7.))
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .child(sync_icon)
            .child(div().flex_1().child("Sync"))
            .children(state)
            .on_click(cx.listener(|this, _, window, cx| this.sync(window, cx)))
    }
}
