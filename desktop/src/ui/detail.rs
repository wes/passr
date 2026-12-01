//! The right column: one item, decrypted.

use std::rc::Rc;
use std::time::{Duration, SystemTime};

use gpui_kit::base::{Spring, spring};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::{
    CONTEXT, CopyOtp, CopyPassword, DeleteItem, Detail, EditItem, NewItem, Passr, RenameItem,
    ToggleReveal,
};
use crate::otp::group_code;
use crate::secret::{self, Field, Secret};
use crate::store::Entry;
use crate::theme::{self, Palette};
use crate::ui::list::empty_state;
use crate::ui::sidebar::TITLEBAR_HEIGHT;
use crate::ui::widgets::{self, ButtonStyle, avatar, coloured_password, drag_region, icon};

impl Passr {
    pub(crate) fn render_detail(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = theme::palette(cx);
        let entry = self.selected_entry().cloned();

        let header = drag_region("detail-drag", window, cx)
            .h(px(TITLEBAR_HEIGHT))
            .flex_none()
            .px(px(16.))
            .flex()
            .items_center()
            .justify_end()
            .gap(px(4.))
            .when(entry.is_some(), |el| {
                let ready = self.current_secret().is_some();
                el.when(ready, |el| {
                    el.child(
                        action_button("act-edit", "pencil", "Edit", &EditItem, &p).on_click(
                            cx.listener(|this, _, window, cx| {
                                this.on_edit_item(&EditItem, window, cx)
                            }),
                        ),
                    )
                })
                .child(
                    action_button(
                        "act-move",
                        "folder-input",
                        "Rename or move",
                        &RenameItem,
                        &p,
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.on_rename_item(&RenameItem, window, cx)
                    })),
                )
                .child(
                    action_button("act-delete", "trash", "Delete", &DeleteItem, &p).on_click(
                        cx.listener(|this, _, window, cx| {
                            this.on_delete_item(&DeleteItem, window, cx)
                        }),
                    ),
                )
            });

        let content: AnyElement = match (&entry, &self.detail) {
            (None, _) if self.loaded && self.entries.is_empty() && self.load_error.is_none() => {
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .child(empty_state(
                        "key-round",
                        "Nothing stored yet",
                        "Create an item and passr will save it with pass.",
                        p.accent,
                        &p,
                    ))
                    .child(
                        div().flex().justify_center().pb(px(80.)).child(
                            widgets::button("empty-new", "New Item", ButtonStyle::Primary, &p)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.on_new_item(&NewItem, window, cx)
                                })),
                        ),
                    )
                    .into_any_element()
            }
            (None, _) => empty_state(
                "key-round",
                "No item selected",
                "Pick something from the list.",
                p.text_faint,
                &p,
            )
            .into_any_element(),
            // Anything that isn't about this entry draws as loading.
            (Some(entry), Detail::Ready { path, secret }) if *path == entry.path => {
                let secret = secret.clone();
                self.render_item(entry, secret, &p, window, cx)
                    .into_any_element()
            }
            (Some(entry), Detail::Loading { path, since }) if *path == entry.path => {
                let waiting = since.elapsed() > Duration::from_millis(900);
                render_loading(entry, waiting, &p).into_any_element()
            }
            (Some(entry), Detail::Failed { path, message }) if *path == entry.path => {
                render_failed(entry, message, &p, cx).into_any_element()
            }
            (Some(entry), _) => render_loading(entry, false, &p).into_any_element(),
        };

        div()
            .flex_1()
            .min_w(px(380.))
            .h_full()
            .flex()
            .flex_col()
            .bg(p.detail)
            .child(header)
            .child(content)
    }

    fn render_item(
        &mut self,
        entry: &Entry,
        secret: Rc<Secret>,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let show = self.concealed_visible();

        // The login card: username, password, one-time password, website.
        let mut login: Vec<AnyElement> = Vec::new();
        if let Some(user) = &secret.username {
            login.push(self.field_row("username", &user.key, &user.value, false, p, cx));
        }
        login.push(self.password_row(&secret, show, p, cx));
        if secret.otp.is_some() {
            login.push(self.otp_row(&secret, &entry.path, p, window, cx));
        }
        if let Some(site) = &secret.website {
            login.push(self.website_row(site, p, cx));
        }

        let others: Vec<AnyElement> = secret
            .fields
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let id: SharedString = format!("field-{i}").into();
                let masked = f.concealed() && !show;
                self.field_row(id, &f.key, &f.value, masked, p, cx)
            })
            .collect();

        let host = secret
            .website
            .as_ref()
            .map(|w| secret::display_host(&w.value));

        let title = div()
            .flex()
            .items_center()
            .gap(px(16.))
            .mb(px(22.))
            .child(avatar(&entry.name, 56.).shadow_md())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(22.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .truncate()
                            .child(entry.name.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .text_size(px(12.5))
                            .text_color(p.text_muted)
                            .child(icon("folder", 12., p.text_faint))
                            .child(div().truncate().child(if entry.folder.is_empty() {
                                "Store root".to_string()
                            } else {
                                entry.folder.replace('/', " / ")
                            }))
                            .when_some(host, |el, host| {
                                el.child(div().text_color(p.text_faint).child("·"))
                                    .child(div().truncate().child(host))
                            }),
                    ),
            );

        let notes = (!secret.notes.is_empty()).then(|| {
            let text = secret.notes.clone();
            let copied = self.copied.as_deref() == Some("notes");
            card(p).child(
                div()
                    .id("notes")
                    .group("notes")
                    .px(px(16.))
                    .py(px(12.))
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .child(label("notes", p))
                            .child(div().flex_1())
                            .child(copy_button("copy-notes", copied, "notes", p).on_click(
                                cx.listener({
                                    let text = text.clone();
                                    move |this, _, _, cx| {
                                        this.copy_secret(text.clone(), "Notes", "notes".into(), cx)
                                    }
                                }),
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(13.5))
                            .line_height(rems(1.45))
                            .whitespace_normal()
                            .child(text),
                    ),
            )
        });

        let modified = format_modified(entry.modified);
        let footer = div()
            .mt(px(18.))
            .flex()
            .justify_center()
            .gap(px(6.))
            .text_size(px(11.5))
            .text_color(p.text_faint)
            .child(format!("Modified {modified}"))
            .child("·")
            .child(entry.path.clone());

        div()
            .id("detail-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(
                div()
                    .w_full()
                    .max_w(px(640.))
                    .mx_auto()
                    .px(px(32.))
                    .pt(px(6.))
                    .pb(px(40.))
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .child(title)
                    .child(card(p).children(with_dividers(login, p)))
                    .when(!others.is_empty(), |el| {
                        el.child(section_heading("Details", p))
                            .child(card(p).children(with_dividers(others, p)))
                    })
                    .children(notes)
                    .child(footer)
                    .with_animation(
                        SharedString::from(format!("detail-in-{}", entry.path)),
                        Animation::new(Duration::from_millis(260)).with_easing(ease_out_quint()),
                        |el, t| el.opacity(t).mt(px((1. - t) * 8.)),
                    ),
            )
    }

    #[allow(clippy::too_many_arguments)]
    fn field_row(
        &self,
        id: impl Into<SharedString>,
        key: &str,
        value: &str,
        masked: bool,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id: SharedString = id.into();
        let copied = self.copied.as_ref() == Some(&id);
        let value_owned = value.to_string();
        let key_owned = key.to_string();
        let copy_id = id.clone();
        let hover = p.field_hover;
        let what = capitalise(key);
        div()
            .id(id.clone())
            .group(id.clone())
            .px(px(16.))
            .py(px(10.))
            .flex()
            .items_center()
            .gap(px(10.))
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(label(&key_owned.to_lowercase(), p))
                    .child(if masked {
                        widgets::mask_dots(p.text_muted).into_any_element()
                    } else {
                        div()
                            .text_size(px(14.))
                            .truncate()
                            .child(value.to_string())
                            .into_any_element()
                    }),
            )
            .child(copy_button(
                SharedString::from(format!("copy-{id}")),
                copied,
                id.clone(),
                p,
            ))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.copy_secret(value_owned.clone(), &what, copy_id.clone(), cx)
            }))
            .into_any_element()
    }

    fn password_row(
        &self,
        secret: &Secret,
        show: bool,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let copied = self.copied.as_deref() == Some("password");
        let pw = secret.password.clone();
        let strength = secret::strength(&pw);
        let hover = p.field_hover;
        let mono = widgets::mono_font(cx);

        let value: AnyElement = if pw.is_empty() {
            div()
                .text_size(px(14.))
                .text_color(p.text_faint)
                .child("No password")
                .into_any_element()
        } else if show {
            div()
                .font_family(mono)
                .text_size(px(14.5))
                .truncate()
                .child(coloured_password(&pw, p))
                .with_animation(
                    "pw-reveal",
                    Animation::new(Duration::from_millis(180)).with_easing(ease_out_quint()),
                    |el, t| el.opacity(t),
                )
                .into_any_element()
        } else {
            widgets::mask_dots(p.text_muted).into_any_element()
        };

        div()
            .id("password")
            .group("password")
            .px(px(16.))
            .py(px(11.))
            .flex()
            .items_center()
            .gap(px(10.))
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(label("password", p))
                    .child(value)
                    .when(!pw.is_empty(), |el| {
                        el.child(
                            div()
                                .mt(px(3.))
                                .child(widgets::strength_meter(&strength, p, false)),
                        )
                    }),
            )
            .when(!pw.is_empty(), |el| {
                el.child(
                    widgets::icon_button("reveal", if show { "eye-off" } else { "eye" }, p)
                        .tooltip(move |window, cx| {
                            Tooltip::new(if show {
                                "Conceal"
                            } else {
                                "Reveal (hold ⌥ to peek)"
                            })
                            .action(&ToggleReveal, Some(CONTEXT))
                            .build(window, cx)
                        })
                        .on_click(cx.listener(|this, _, window, cx| {
                            cx.stop_propagation();
                            this.toggle_reveal(&ToggleReveal, window, cx)
                        })),
                )
                .child(
                    copy_button("copy-password", copied, "password", p).tooltip(|window, cx| {
                        Tooltip::new("Copy password")
                            .action(&CopyPassword, Some(CONTEXT))
                            .build(window, cx)
                    }),
                )
            })
            .on_click(
                cx.listener(|this, _, window, cx| this.copy_password(&CopyPassword, window, cx)),
            )
            .into_any_element()
    }

    fn otp_row(
        &self,
        secret: &Secret,
        path: &str,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let otp = secret.otp.as_ref().expect("checked by caller");
        let (code, progress, remaining_secs) = otp.now();
        let remaining = 1. - progress;
        let copied = self.copied.as_deref() == Some("otp");
        let urgent = remaining_secs <= 5;
        let color = if urgent { p.warning } else { p.accent };
        // Glide between the once-a-second updates, and sweep back up on rollover.
        let ring = spring(
            ("otp-ring", SharedString::from(path.to_string())),
            remaining,
            Spring::new(Duration::from_millis(450)),
            window,
            cx,
        );
        let hover = p.field_hover;
        let mono = widgets::mono_font(cx);
        let code_for_copy = code.clone();

        div()
            .id("otp")
            .group("otp")
            .px(px(16.))
            .py(px(11.))
            .flex()
            .items_center()
            .gap(px(10.))
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(label("one-time password", p))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(
                                div()
                                    .font_family(mono)
                                    .text_size(px(19.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(if urgent { p.warning } else { p.text })
                                    .child(group_code(&code))
                                    .with_animation(
                                        SharedString::from(format!("otp-{code}")),
                                        Animation::new(Duration::from_millis(300))
                                            .with_easing(ease_out_quint()),
                                        |el, t| el.opacity(t).mt(px((1. - t) * -4.)),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(5.))
                                    .child(widgets::countdown_ring(ring, 16., color, p.divider))
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .text_color(if urgent {
                                                p.warning
                                            } else {
                                                p.text_faint
                                            })
                                            .child(format!("{remaining_secs}s")),
                                    ),
                            ),
                    ),
            )
            .child(
                copy_button("copy-otp", copied, "otp", p).tooltip(|window, cx| {
                    Tooltip::new("Copy one-time password")
                        .action(&CopyOtp, Some(CONTEXT))
                        .build(window, cx)
                }),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.copy_secret(code_for_copy.clone(), "One-time password", "otp".into(), cx)
            }))
            .into_any_element()
    }

    fn website_row(&self, site: &Field, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let copied = self.copied.as_deref() == Some("website");
        let url = secret::openable_url(&site.value);
        let value = site.value.clone();
        let hover = p.field_hover;
        div()
            .id("website")
            .group("website")
            .px(px(16.))
            .py(px(10.))
            .flex()
            .items_center()
            .gap(px(10.))
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(label(&site.key.to_lowercase(), p))
                    .child(
                        div()
                            .text_size(px(14.))
                            .text_color(p.accent)
                            .truncate()
                            .child(site.value.clone()),
                    ),
            )
            .when_some(url.clone(), |el, url| {
                el.child(
                    widgets::icon_button("open-website", "external-link", p)
                        .tooltip(|window, cx| {
                            Tooltip::new("Open in browser")
                                .action(&crate::app::OpenWebsite, Some(CONTEXT))
                                .build(window, cx)
                        })
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            cx.open_url(&url);
                        }),
                )
            })
            .child(copy_button("copy-website", copied, "website", p))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.copy_secret(value.clone(), "Website", "website".into(), cx)
            }))
            .into_any_element()
    }
}

/// A copy icon that turns into a checkmark for a moment after copying.
fn copy_button(
    id: impl Into<ElementId>,
    copied: bool,
    group: impl Into<SharedString>,
    p: &Palette,
) -> Stateful<Div> {
    let hover = p.hover;
    let group: SharedString = group.into();
    let base = div()
        .id(id.into())
        .size(px(28.))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(px(7.))
        .cursor_pointer()
        .hover(move |s| s.bg(hover));
    if copied {
        base.child(icon("check", 15., p.success).with_animation(
            "copied-check",
            Animation::new(Duration::from_millis(340)).with_easing(ease_out_quint()),
            |svg, t| {
                // Pop: a little past full size, then settle.
                let scale = 0.6 + 0.4 * t + 0.18 * (t * std::f32::consts::PI).sin();
                svg.with_transformation(Transformation::scale(size(scale, scale)))
            },
        ))
    } else {
        base.opacity(0.55)
            .group_hover(group, |s| s.opacity(1.))
            .child(icon("copy", 14., p.text_muted))
    }
}

fn action_button(
    id: &'static str,
    icon_name: &'static str,
    tip: &'static str,
    action: &'static dyn Action,
    p: &Palette,
) -> Stateful<Div> {
    widgets::icon_button(id, icon_name, p).tooltip(move |window, cx| {
        Tooltip::new(tip)
            .action(action, Some(CONTEXT))
            .build(window, cx)
    })
}

fn card(p: &Palette) -> Div {
    div()
        .w_full()
        .flex()
        .flex_col()
        .rounded(px(12.))
        .overflow_hidden()
        .bg(p.card)
        .border_1()
        .border_color(p.border)
        .when(!p.dark, |el| el.shadow_xs())
}

fn with_dividers(items: Vec<AnyElement>, p: &Palette) -> Vec<AnyElement> {
    let mut out = Vec::with_capacity(items.len() * 2);
    let n = items.len();
    for (i, item) in items.into_iter().enumerate() {
        out.push(item);
        if i + 1 < n {
            out.push(div().h(px(1.)).mx(px(16.)).bg(p.divider).into_any_element());
        }
    }
    out
}

fn label(text: &str, p: &Palette) -> Div {
    div()
        .text_size(px(11.5))
        .text_color(p.text_faint)
        .child(text.to_string())
}

fn section_heading(text: &str, p: &Palette) -> Div {
    div()
        .mt(px(8.))
        .px(px(4.))
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.text_faint)
        .child(text.to_uppercase())
}

fn render_loading(entry: &Entry, waiting: bool, p: &Palette) -> impl IntoElement {
    let bar = |w: f32, h: f32| div().w(px(w)).h(px(h)).rounded(px(h / 2.)).bg(p.divider);
    div()
        .flex_1()
        .w_full()
        .max_w(px(640.))
        .mx_auto()
        .px(px(32.))
        .pt(px(6.))
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(16.))
                .mb(px(22.))
                .child(avatar(&entry.name, 56.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .child(
                            div()
                                .text_size(px(22.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(entry.name.clone()),
                        )
                        .child(div().text_size(px(12.5)).text_color(p.text_muted).child(
                            if entry.folder.is_empty() {
                                "Store root".to_string()
                            } else {
                                entry.folder.replace('/', " / ")
                            },
                        )),
                ),
        )
        .child(
            card(p)
                .p(px(16.))
                .gap(px(18.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(bar(60., 8.))
                        .child(bar(200., 12.)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(bar(70., 8.))
                        .child(bar(150., 12.)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(bar(50., 8.))
                        .child(bar(180., 12.)),
                )
                .with_animation(
                    "skeleton-pulse",
                    Animation::new(Duration::from_millis(1400))
                        .repeat()
                        .with_easing(pulsating_between(0.45, 1.)),
                    |el, t| el.opacity(t),
                ),
        )
        .when(waiting, |el| {
            el.child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(8.))
                    .mt(px(6.))
                    .text_size(px(12.5))
                    .text_color(p.text_muted)
                    .child(widgets::spinner("waiting-spinner", 13., p.text_muted))
                    .child("Waiting for gpg…")
                    .with_animation(
                        "waiting-in",
                        Animation::new(Duration::from_millis(300)).with_easing(ease_out_quint()),
                        |el, t| el.opacity(t),
                    ),
            )
        })
}

fn render_failed(
    entry: &Entry,
    message: &str,
    p: &Palette,
    cx: &mut Context<Passr>,
) -> impl IntoElement {
    let pinentry_help = message.contains("pinentry");
    div()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(10.))
        .px(px(40.))
        .pb(px(60.))
        .child(
            div()
                .size(px(48.))
                .rounded_full()
                .bg(p.danger_soft)
                .flex()
                .items_center()
                .justify_center()
                .child(icon("lock-keyhole", 22., p.danger)),
        )
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(15.))
                .child(format!("Couldn't decrypt {}", entry.name)),
        )
        .child(
            div()
                .max_w(px(420.))
                .text_center()
                .text_size(px(12.5))
                .text_color(p.text_muted)
                .child(message.to_string()),
        )
        .when(pinentry_help, |el| {
            el.child(
                div()
                    .mt(px(4.))
                    .px(px(12.))
                    .py(px(8.))
                    .rounded(px(8.))
                    .bg(p.field_hover)
                    .font_family(widgets::mono_font(cx))
                    .text_size(px(11.5))
                    .text_color(p.text_muted)
                    .child("brew install pinentry-mac\necho \"pinentry-program $(brew --prefix)/bin/pinentry-mac\" >> ~/.gnupg/gpg-agent.conf\ngpgconf --kill gpg-agent"),
            )
        })
        .child(
            div().mt(px(6.)).child(
                widgets::button("retry", "Try again", ButtonStyle::Secondary, p)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.load_selected(window, cx);
                        cx.notify();
                    })),
            ),
        )
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

fn format_modified(t: SystemTime) -> String {
    let secs = SystemTime::now()
        .duration_since(t)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    match secs {
        0..60 => "just now".into(),
        60..3600 => plural(secs / 60, "minute"),
        3600..86400 => plural(secs / 3600, "hour"),
        86400..2_592_000 => plural(secs / 86400, "day"),
        2_592_000..31_536_000 => plural(secs / 2_592_000, "month"),
        _ => plural(secs / 31_536_000, "year"),
    }
}

fn plural(n: u64, unit: &str) -> String {
    if n == 1 {
        format!("1 {unit} ago")
    } else {
        format!("{n} {unit}s ago")
    }
}
