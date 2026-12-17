//! New item, edit, rename and delete: state, submission and rendering.

use std::time::Duration;

use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::switch::Switch;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::{
    CloseDialog, DeleteItem, EditItem, Nav, NewItem, Passr, RenameItem, SubmitDialog, ToastKind,
};
use crate::generator::{self, Options};
use crate::secret;
use crate::store::validate_entry_name;
use crate::theme::{self, Palette};
use crate::ui::widgets::{self, ButtonStyle};

pub enum Dialog {
    New(NewForm),
    Edit(EditForm),
    Rename(RenameForm),
    Delete(DeleteForm),
}

pub struct NewForm {
    name: Entity<InputState>,
    username: Entity<InputState>,
    password: Entity<InputState>,
    website: Entity<InputState>,
    notes: Entity<TextareaState>,
    length: Entity<SliderState>,
    opts: Options,
    common: Common,
}

pub struct EditForm {
    path: String,
    editor: Entity<TextareaState>,
    common: Common,
}

pub struct RenameForm {
    from: String,
    input: Entity<InputState>,
    common: Common,
}

pub struct DeleteForm {
    path: String,
    common: Common,
}

struct Common {
    focus: FocusHandle,
    error: Option<String>,
    busy: bool,
    _subscriptions: Vec<Subscription>,
}

impl Common {
    fn new(cx: &mut Context<Passr>) -> Self {
        Self {
            focus: cx.focus_handle(),
            error: None,
            busy: false,
            _subscriptions: Vec::new(),
        }
    }
}

impl Dialog {
    fn common(&self) -> &Common {
        match self {
            Dialog::New(f) => &f.common,
            Dialog::Edit(f) => &f.common,
            Dialog::Rename(f) => &f.common,
            Dialog::Delete(f) => &f.common,
        }
    }

    fn common_mut(&mut self) -> &mut Common {
        match self {
            Dialog::New(f) => &mut f.common,
            Dialog::Edit(f) => &mut f.common,
            Dialog::Rename(f) => &mut f.common,
            Dialog::Delete(f) => &mut f.common,
        }
    }

    fn kind(&self) -> &'static str {
        match self {
            Dialog::New(_) => "new",
            Dialog::Edit(_) => "edit",
            Dialog::Rename(_) => "rename",
            Dialog::Delete(_) => "delete",
        }
    }
}

/// Submit on enter from any single-line field.
fn submit_on_enter(
    input: &Entity<InputState>,
    window: &mut Window,
    cx: &mut Context<Passr>,
) -> Subscription {
    cx.subscribe_in(input, window, |this, _, event: &InputEvent, window, cx| {
        if let InputEvent::PressEnter { .. } = event {
            this.submit_dialog(window, cx);
        }
    })
}

fn input(
    window: &mut Window,
    cx: &mut Context<Passr>,
    placeholder: &str,
    value: &str,
) -> Entity<InputState> {
    let placeholder = placeholder.to_string();
    let value = value.to_string();
    cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(placeholder)
            .default_value(value)
    })
}

impl Passr {
    fn can_open_dialog(&self) -> bool {
        self.dialog.is_none() && self.lock == crate::app::LockState::Unlocked
    }

    pub(crate) fn on_new_item(&mut self, _: &NewItem, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_open_dialog() {
            return;
        }
        let folder = match &self.nav {
            Nav::Folder(f) => format!("{f}/"),
            _ => String::new(),
        };
        let opts = Options::default();
        let name = input(window, cx, "folder/name", &folder);
        let username = input(window, cx, "you@example.com", "");
        let password = input(window, cx, "Password", &generator::generate(opts));
        let website = input(window, cx, "example.com", "");
        let notes = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("Notes, or more key: value lines")
                .auto_grow(3, 8)
        });
        let length = cx.new(|_| {
            SliderState::new()
                .min(generator::MIN_LENGTH as f32)
                .max(generator::MAX_LENGTH as f32)
                .step(1.)
                .default_value(opts.length as f32)
        });

        let mut common = Common::new(cx);
        common._subscriptions = vec![
            submit_on_enter(&name, window, cx),
            submit_on_enter(&username, window, cx),
            submit_on_enter(&password, window, cx),
            submit_on_enter(&website, window, cx),
            cx.subscribe_in(
                &length,
                window,
                |this, _, event: &SliderEvent, window, cx| {
                    if let SliderEvent::Change(value) = event {
                        let len = value.end().round() as usize;
                        if let Some(Dialog::New(form)) = &mut this.dialog
                            && form.opts.length != len
                        {
                            form.opts.length = len;
                            form.regenerate(window, cx);
                        }
                    }
                },
            ),
            // Re-render as the password changes, for the strength meter.
            cx.observe(&password, |_, _, cx| cx.notify()),
        ];

        let focus_target = name.clone();
        self.dialog = Some(Dialog::New(NewForm {
            name,
            username,
            password,
            website,
            notes,
            length,
            opts,
            common,
        }));
        focus_target.update(cx, |s, cx| s.focus(window, cx));
        cx.notify();
    }

    pub(crate) fn on_edit_item(
        &mut self,
        _: &EditItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.can_open_dialog() {
            return;
        }
        let (Some(entry), Some(secret)) = (self.selected_entry().cloned(), self.current_secret())
        else {
            return;
        };
        let raw = secret.raw.clone();
        let editor = cx.new(|cx| {
            TextareaState::new(window, cx)
                .default_value(raw)
                .auto_grow(10, 18)
        });
        let common = Common::new(cx);
        let focus_target = editor.clone();
        self.dialog = Some(Dialog::Edit(EditForm {
            path: entry.path,
            editor,
            common,
        }));
        // Caret after the existing text, as any editor would open it;
        // otherwise the first thing typed lands in front of the password.
        focus_target.update(cx, |s, cx| {
            let end = s.text().len();
            s.set_selected_range(end..end, cx);
            s.focus(window, cx);
        });
        cx.notify();
    }

    pub(crate) fn on_rename_item(
        &mut self,
        _: &RenameItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.can_open_dialog() {
            return;
        }
        let Some(entry) = self.selected_entry().cloned() else {
            return;
        };
        let field = input(window, cx, "folder/name", &entry.path);
        let mut common = Common::new(cx);
        common._subscriptions = vec![
            submit_on_enter(&field, window, cx),
            cx.observe(&field, |this, _, cx| {
                if let Some(d) = &mut this.dialog {
                    d.common_mut().error = None;
                }
                cx.notify();
            }),
        ];
        let focus_target = field.clone();
        self.dialog = Some(Dialog::Rename(RenameForm {
            from: entry.path,
            input: field,
            common,
        }));
        focus_target.update(cx, |s, cx| {
            s.focus(window, cx);
            s.select_all(window, cx);
        });
        cx.notify();
    }

    pub(crate) fn on_delete_item(
        &mut self,
        _: &DeleteItem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // ⌘⌫ in a search field with text in it means "clear it", as usual.
        let in_search = self
            .search
            .read(cx)
            .focus_handle(cx)
            .contains_focused(window, cx);
        if in_search && !self.query.is_empty() {
            self.clear_search(window, cx);
            return;
        }
        if !self.can_open_dialog() {
            return;
        }
        let Some(entry) = self.selected_entry().cloned() else {
            return;
        };
        let common = Common::new(cx);
        let focus = common.focus.clone();
        self.dialog = Some(Dialog::Delete(DeleteForm {
            path: entry.path,
            common,
        }));
        window.focus(&focus, cx);
        cx.notify();
    }

    pub(crate) fn on_close_dialog(
        &mut self,
        _: &CloseDialog,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_dialog(window, cx);
    }

    pub(crate) fn close_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dialog.as_ref().is_some_and(|d| d.common().busy) {
            return;
        }
        if self.dialog.take().is_some() {
            self.focus_search(window, cx);
            cx.notify();
        }
    }

    pub(crate) fn on_submit_dialog(
        &mut self,
        _: &SubmitDialog,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.submit_dialog(window, cx);
    }

    pub(crate) fn submit_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dialog) = &mut self.dialog else {
            return;
        };
        if dialog.common().busy {
            return;
        }

        // Work out what to do, validating as we go.
        enum Op {
            Write {
                path: String,
                content: String,
                verb: &'static str,
            },
            Rename {
                from: String,
                to: String,
            },
            Delete {
                path: String,
            },
        }
        let exists = |p: &str| self.entries.iter().any(|e| e.path == p);
        let op = match dialog {
            Dialog::New(f) => {
                let name = f.name.read(cx).value().trim().to_string();
                if let Some(err) = validate_entry_name(&name) {
                    Err(err.to_string())
                } else if exists(&name) {
                    Err(format!("{name} already exists"))
                } else {
                    let password = f.password.read(cx).value().to_string();
                    let username = f.username.read(cx).value().trim().to_string();
                    let website = f.website.read(cx).value().trim().to_string();
                    let notes = f.notes.read(cx).value().to_string();
                    let mut content = password;
                    if !username.is_empty() {
                        content.push_str(&format!("\nusername: {username}"));
                    }
                    if !website.is_empty() {
                        content.push_str(&format!("\nurl: {website}"));
                    }
                    let notes = notes.trim_end();
                    if !notes.trim().is_empty() {
                        content.push('\n');
                        content.push_str(notes);
                    }
                    Ok(Op::Write {
                        path: name,
                        content,
                        verb: "Created",
                    })
                }
            }
            Dialog::Edit(f) => Ok(Op::Write {
                path: f.path.clone(),
                content: f.editor.read(cx).value().to_string(),
                verb: "Saved",
            }),
            Dialog::Rename(f) => {
                let to = f.input.read(cx).value().trim().to_string();
                if to == f.from {
                    self.close_dialog(window, cx);
                    return;
                }
                if let Some(err) = validate_entry_name(&to) {
                    Err(err.to_string())
                } else if exists(&to) {
                    Err(format!("{to} already exists"))
                } else {
                    Ok(Op::Rename {
                        from: f.from.clone(),
                        to,
                    })
                }
            }
            Dialog::Delete(f) => Ok(Op::Delete {
                path: f.path.clone(),
            }),
        };

        let Some(dialog) = &mut self.dialog else {
            return;
        };
        let op = match op {
            Ok(op) => op,
            Err(message) => {
                dialog.common_mut().error = Some(message);
                cx.notify();
                return;
            }
        };
        dialog.common_mut().busy = true;
        dialog.common_mut().error = None;
        cx.notify();

        // Where the selection should land afterwards.
        let neighbour = |this: &Passr, path: &str| -> Option<String> {
            let ix = this
                .rows
                .iter()
                .position(|r| this.entries[r.entry].path == path)?;
            this.rows
                .get(ix + 1)
                .or_else(|| ix.checked_sub(1).and_then(|i| this.rows.get(i)))
                .map(|r| this.entries[r.entry].path.clone())
        };
        let (keep, forget) = match &op {
            Op::Write { path, .. } => (Some(path.clone()), Some(path.clone())),
            Op::Rename { from, to } => (Some(to.clone()), Some(from.clone())),
            Op::Delete { path } => (neighbour(self, path), Some(path.clone())),
        };

        let store = self.store.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    match op {
                        Op::Write {
                            path,
                            content,
                            verb,
                        } => store
                            .write(&path, &content)
                            .map(|_| format!("{verb} {path}")),
                        Op::Rename { from, to } => {
                            store.rename(&from, &to).map(|_| format!("Moved to {to}"))
                        }
                        Op::Delete { path } => {
                            store.remove(&path).map(|_| format!("Deleted {path}"))
                        }
                    }
                })
                .await;
            this.update_in(cx, |this, window, cx| match result {
                Ok(message) => {
                    if let Some(path) = &forget {
                        this.secrets.remove(path);
                    }
                    this.dialog = None;
                    // A new item may be outside the current folder or search.
                    if let Some(keep) = &keep
                        && !this.entries.iter().any(|e| &e.path == keep)
                    {
                        if !this.query.is_empty() {
                            this.query.clear();
                            this.search.update(cx, |s, cx| s.set_value("", window, cx));
                        }
                        if let Nav::Folder(f) = &this.nav
                            && !keep.starts_with(&format!("{f}/"))
                        {
                            this.nav = Nav::All;
                        }
                    }
                    if this.detail.path().is_some() && this.detail.path() == forget.as_deref() {
                        // What's on screen just changed: decrypt it afresh.
                        this.detail = crate::app::Detail::None;
                    }
                    this.reload(keep, window, cx);
                    // pass committed the change; carry it up to the remote.
                    this.schedule_auto_sync(window, cx);
                    this.focus_search(window, cx);
                    this.show_toast(ToastKind::Success, message, None, cx);
                }
                Err(e) => {
                    if let Some(d) = &mut this.dialog {
                        d.common_mut().busy = false;
                        d.common_mut().error = Some(e.to_string());
                    }
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /* ── rendering ───────────────────────────────────────────── */

    /// The About panel: the app, its version, and who built it.
    pub(crate) fn render_about(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.about_open {
            return None;
        }
        let p = theme::palette(cx);

        let panel = div()
            .id("about-panel")
            .w(px(300.))
            .p(px(28.))
            .rounded(px(16.))
            .bg(p.dialog)
            .border_1()
            .border_color(p.border)
            .shadow_2xl()
            .flex()
            .flex_col()
            .items_center()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                // The app mark: the key on its tile, as in the dock.
                div()
                    .size(px(64.))
                    .rounded(px(15.))
                    .bg(p.accent)
                    .flex()
                    .items_center()
                    .justify_center()
                    .shadow_md()
                    .mb(px(14.))
                    .child(widgets::icon("key-round", 30., gpui_kit::white())),
            )
            .child(
                div()
                    .text_size(px(18.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("passr"),
            )
            .child(
                div()
                    .mt(px(2.))
                    .text_size(px(12.))
                    .text_color(p.text_muted)
                    .child(format!("Version {}", env!("CARGO_PKG_VERSION"))),
            )
            .child(
                div()
                    .mt(px(12.))
                    .text_size(px(12.5))
                    .text_color(p.text_muted)
                    .text_center()
                    .line_height(rems(1.5))
                    .child("A native app for pass, the standard unix password manager."),
            )
            .child(
                div()
                    .mt(px(14.))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .text_size(px(12.5))
                    .child(div().text_color(p.text_muted).child("Built by"))
                    .child(
                        div()
                            .id("about-link")
                            .text_color(p.accent)
                            .cursor_pointer()
                            .hover(|s| s.opacity(0.75))
                            .child("joedesigns.com")
                            .on_click(|_, _, cx| cx.open_url("https://joedesigns.com")),
                    ),
            )
            .with_animation(
                "about-panel",
                Animation::new(Duration::from_millis(260)).with_easing(ease_out_quint()),
                |el, t| el.opacity(t).mt(px((1. - t) * 14.)),
            );

        Some(
            div()
                .id("about-overlay")
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(p.overlay)
                .occlude()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| this.close_about(cx)),
                )
                .child(panel)
                .with_animation(
                    "about-overlay",
                    Animation::new(Duration::from_millis(180)).with_easing(ease_in_out),
                    |el, t| el.opacity(t),
                )
                .into_any_element(),
        )
    }

    pub(crate) fn render_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let p = theme::palette(cx);
        let dialog = self.dialog.as_ref()?;
        let kind = dialog.kind();
        let common = dialog.common();
        let busy = common.busy;
        let error = common.error.clone();

        let (icon, tint, title, subtitle, primary, primary_style, width): (
            &str,
            Hsla,
            SharedString,
            Option<SharedString>,
            &str,
            ButtonStyle,
            f32,
        ) = match dialog {
            Dialog::New(_) => (
                "plus",
                p.accent,
                "New item".into(),
                None,
                "Create",
                ButtonStyle::Primary,
                520.,
            ),
            Dialog::Edit(f) => (
                "pencil",
                p.accent,
                "Edit item".into(),
                Some(f.path.clone().into()),
                "Save",
                ButtonStyle::Primary,
                560.,
            ),
            Dialog::Rename(f) => (
                "folder-input",
                p.accent,
                "Rename or move".into(),
                Some(f.from.clone().into()),
                "Move",
                ButtonStyle::Primary,
                460.,
            ),
            Dialog::Delete(_) => (
                "trash",
                p.danger,
                "Delete item?".into(),
                None,
                "Delete",
                ButtonStyle::Danger,
                420.,
            ),
        };

        let body: AnyElement = match dialog {
            Dialog::New(f) => self.render_new_form(f, &p, window, cx).into_any_element(),
            Dialog::Edit(f) => render_edit_form(f, &p, cx).into_any_element(),
            Dialog::Rename(f) => render_rename_form(f, &p, window, cx).into_any_element(),
            Dialog::Delete(f) => render_delete_body(f, &p, self.store.is_git()).into_any_element(),
        };

        let header = div()
            .flex()
            .items_center()
            .gap(px(12.))
            .child(
                div()
                    .size(px(34.))
                    .flex_none()
                    .rounded(px(10.))
                    .bg(tint.opacity(0.14))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(widgets::icon(icon, 17., tint)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .when_some(subtitle, |el, s| {
                        el.child(
                            div()
                                .text_size(px(12.))
                                .text_color(p.text_muted)
                                .truncate()
                                .child(s),
                        )
                    }),
            );

        let footer = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(div().flex_1().min_w_0().when_some(error, |el, e| {
                el.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(12.))
                        .text_color(p.danger)
                        .child(widgets::icon("circle-alert", 13., p.danger))
                        .child(div().min_w_0().child(e))
                        .with_animation(
                            "dialog-error",
                            Animation::new(Duration::from_millis(320))
                                .with_easing(ease_out_quint()),
                            |el, t| el.opacity(t).ml(px((1. - t) * -6.)),
                        ),
                )
            }))
            .child(
                widgets::button("dialog-cancel", "Cancel", ButtonStyle::Secondary, &p).when(
                    !busy,
                    |el| {
                        el.on_click(
                            cx.listener(|this, _, window, cx| this.close_dialog(window, cx)),
                        )
                    },
                ),
            )
            .child(
                widgets::button("dialog-submit", primary, primary_style, &p)
                    .min_w(px(84.))
                    .when(busy, |el| {
                        el.opacity(0.85)
                            .child(widgets::spinner("dialog-busy", 13., p.accent_text))
                    })
                    .when(!busy, |el| {
                        el.on_click(
                            cx.listener(|this, _, window, cx| this.submit_dialog(window, cx)),
                        )
                    }),
            );

        let panel = div()
            .id("dialog-panel")
            .key_context("Dialog")
            .track_focus(&common.focus)
            .w(px(width))
            .max_w(relative(0.92))
            .max_h(relative(0.9))
            .flex()
            .flex_col()
            .gap(px(18.))
            .p(px(22.))
            .rounded(px(14.))
            .bg(p.dialog)
            .border_1()
            .border_color(p.border)
            .shadow_2xl()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(header)
            .child(body)
            .child(footer)
            .with_animation(
                SharedString::from(format!("dialog-panel-{kind}")),
                Animation::new(Duration::from_millis(260)).with_easing(ease_out_quint()),
                |el, t| el.opacity(t).mt(px((1. - t) * 14.)),
            );

        Some(
            div()
                .id("dialog-overlay")
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(p.overlay)
                .occlude()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| this.close_dialog(window, cx)),
                )
                .child(panel)
                .with_animation(
                    SharedString::from(format!("dialog-overlay-{kind}")),
                    Animation::new(Duration::from_millis(180)).with_easing(ease_in_out),
                    |el, t| el.opacity(t),
                )
                .into_any_element(),
        )
    }

    fn render_new_form(
        &self,
        f: &NewForm,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let password = f.password.read(cx).value().to_string();
        let opts = f.opts;
        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(labelled("Name", field(&f.name, p, window, cx), p))
            .child(labelled("Username", field(&f.username, p, window, cx), p))
            .child(labelled(
                "Password",
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        field_shell(&f.password, p, window, cx)
                            .child(
                                div().flex_1().min_w_0().child(
                                    Input::new(&f.password)
                                        .appearance(false)
                                        .font_family(widgets::mono_font(cx)),
                                ),
                            )
                            .child(
                                widgets::icon_button("regen", "refresh-cw", p)
                                    .tooltip(|window, cx| {
                                        gpui_kit::component::tooltip::Tooltip::new(
                                            "Generate another",
                                        )
                                        .build(window, cx)
                                    })
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        if let Some(Dialog::New(form)) = &mut this.dialog {
                                            form.regenerate(window, cx);
                                        }
                                    })),
                            ),
                    )
                    .child(widgets::strength_meter(
                        &secret::strength(&password),
                        p,
                        true,
                    ))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(14.))
                            .p(px(12.))
                            .rounded(px(10.))
                            .bg(p.field_hover)
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.))
                                    .flex_1()
                                    .child(
                                        div()
                                            .flex_none()
                                            .w(px(58.))
                                            .whitespace_nowrap()
                                            .text_size(px(12.))
                                            .text_color(p.text_muted)
                                            .child(
                                                div()
                                                    .text_color(p.text)
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_size(px(15.))
                                                    .child(opts.length.to_string()),
                                            )
                                            .child("characters"),
                                    )
                                    .child(div().flex_1().child(Slider::new(&f.length))),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(6.))
                                    .child(toggle_row(
                                        Switch::new("gen-digits")
                                            .checked(opts.digits)
                                            .color(p.accent)
                                            .on_click(cx.listener(
                                                |this, checked: &bool, window, cx| {
                                                    if let Some(Dialog::New(form)) =
                                                        &mut this.dialog
                                                    {
                                                        form.opts.digits = *checked;
                                                        form.regenerate(window, cx);
                                                    }
                                                },
                                            )),
                                        "Numbers",
                                        p,
                                    ))
                                    .child(toggle_row(
                                        Switch::new("gen-symbols")
                                            .checked(opts.symbols)
                                            .color(p.accent)
                                            .on_click(cx.listener(
                                                |this, checked: &bool, window, cx| {
                                                    if let Some(Dialog::New(form)) =
                                                        &mut this.dialog
                                                    {
                                                        form.opts.symbols = *checked;
                                                        form.regenerate(window, cx);
                                                    }
                                                },
                                            )),
                                        "Symbols",
                                        p,
                                    )),
                            ),
                    ),
                p,
            ))
            .child(labelled("Website", field(&f.website, p, window, cx), p))
            .child(labelled(
                "Notes",
                div()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(
                        if f.notes
                            .read(cx)
                            .focus_handle(cx)
                            .contains_focused(window, cx)
                        {
                            p.accent
                        } else {
                            p.border
                        },
                    )
                    .bg(p.input)
                    .px(px(4.))
                    .py(px(2.))
                    .child(Textarea::new(&f.notes).appearance(false)),
                p,
            ))
    }
}

impl NewForm {
    fn regenerate(&mut self, window: &mut Window, cx: &mut Context<Passr>) {
        let pw = generator::generate(self.opts);
        self.password
            .update(cx, |s, cx| s.set_value(pw, window, cx));
        cx.notify();
    }
}

fn render_edit_form(f: &EditForm, p: &Palette, cx: &mut Context<Passr>) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(
            div()
                .rounded(px(10.))
                .border_1()
                .border_color(p.accent)
                .bg(p.input)
                .p(px(6.))
                .child(
                    Textarea::new(&f.editor)
                        .appearance(false)
                        .font_family(widgets::mono_font(cx))
                        .text_size(px(13.)),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(
                    div()
                        .flex_1()
                        .text_size(px(12.))
                        .text_color(p.text_muted)
                        .child("The first line is the password. key: value lines become fields."),
                )
                .child(
                    widgets::button("edit-generate", "New password", ButtonStyle::Ghost, p)
                        .child(widgets::icon("dices", 14., p.accent))
                        .on_click(cx.listener(|this, _, window, cx| {
                            if let Some(Dialog::Edit(form)) = &this.dialog {
                                let editor = form.editor.clone();
                                let text = editor.read(cx).value().to_string();
                                let rest = text.split_once('\n').map(|(_, r)| r).unwrap_or("");
                                let pw = generator::generate(Options::default());
                                let next = if text.contains('\n') {
                                    format!("{pw}\n{rest}")
                                } else {
                                    pw
                                };
                                editor.update(cx, |s, cx| s.set_value(next, window, cx));
                                cx.notify();
                            }
                        })),
                ),
        )
}

fn render_rename_form(
    f: &RenameForm,
    p: &Palette,
    window: &mut Window,
    cx: &mut Context<Passr>,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(labelled("New name", field(&f.input, p, window, cx), p))
        .child(
            div()
                .text_size(px(12.))
                .text_color(p.text_faint)
                .child("Use / to move it into a folder, e.g. work/github."),
        )
}

fn render_delete_body(f: &DeleteForm, p: &Palette, git: bool) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(
            div()
                .px(px(12.))
                .py(px(10.))
                .rounded(px(8.))
                .bg(p.danger_soft)
                .text_color(p.danger)
                .font_weight(FontWeight::MEDIUM)
                .child(f.path.clone()),
        )
        .child(
            div()
                .text_size(px(13.))
                .text_color(p.text_muted)
                .child(if git {
                    "This removes it from your password store. pass will commit the change, so git history still has it."
                } else {
                    "This removes it from your password store for good."
                }),
        )
}

/* ── form pieces ─────────────────────────────────────────────── */

fn labelled(label: &str, child: impl IntoElement, p: &Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(
            div()
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.text_muted)
                .child(label.to_string()),
        )
        .child(child)
}

fn toggle_row(switch: Switch, label: &str, p: &Palette) -> Div {
    div().flex().items_center().gap(px(8.)).child(switch).child(
        div()
            .text_size(px(12.))
            .text_color(p.text_muted)
            .child(label.to_string()),
    )
}

fn field_shell(state: &Entity<InputState>, p: &Palette, window: &Window, cx: &App) -> Div {
    let focused = state.read(cx).focus_handle(cx).contains_focused(window, cx);
    div()
        .h(px(34.))
        .pl(px(2.))
        .pr(px(4.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(px(8.))
        .bg(p.input)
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
}

fn field(state: &Entity<InputState>, p: &Palette, window: &Window, cx: &App) -> Div {
    field_shell(state, p, window, cx).child(
        div()
            .flex_1()
            .min_w_0()
            .child(Input::new(state).appearance(false)),
    )
}
