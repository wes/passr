//! The root view: state, actions and the work behind them. Rendering lives in
//! `ui/`, one file per region.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use zeroize::Zeroizing;

use crate::dialogs::Dialog;
use crate::secret::Secret;
use crate::store::{self, Decrypted, Entry, Store};
use crate::{fuzzy, theme};

pub const CONTEXT: &str = "Passr";
const SEARCH_CONTEXT: &str = "SearchBox > Input";

/// How long a selection must settle before we spend a gpg process on it.
const DECRYPT_DEBOUNCE: Duration = Duration::from_millis(80);
/// Lock after this long without a key press or click.
const DEFAULT_AUTO_LOCK: Duration = Duration::from_secs(10 * 60);
const RECENT_LIMIT: usize = 30;
/// Don't `git fetch` more often than this when the window keeps activating.
const FETCH_INTERVAL: Duration = Duration::from_secs(60);
/// Ask GitHub about new releases at most this often.
const UPDATE_CHECK_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);
/// How long after a write to wait before auto-syncing, so a burst of edits
/// goes up as one sync.
const AUTO_SYNC_DEBOUNCE: Duration = Duration::from_millis(1500);

actions!(
    passr,
    [
        FocusSearch,
        SelectNext,
        SelectPrev,
        SelectFirst,
        SelectLast,
        Dismiss,
        Confirm,
        CopyPassword,
        CopyUsername,
        CopyOtp,
        ToggleReveal,
        OpenWebsite,
        NewItem,
        EditItem,
        RenameItem,
        DeleteItem,
        SyncNow,
        About,
        Lock,
        Quit,
        CloseWindow,
        SubmitDialog,
        CloseDialog,
    ]
);

pub fn key_bindings() -> Vec<KeyBinding> {
    let ctx = Some(CONTEXT);
    let search = Some(SEARCH_CONTEXT);
    vec![
        KeyBinding::new("cmd-f", FocusSearch, ctx),
        KeyBinding::new("cmd-k", FocusSearch, ctx),
        // In the search field too: a single-line input swallows up/down.
        KeyBinding::new("up", SelectPrev, ctx),
        KeyBinding::new("down", SelectNext, ctx),
        KeyBinding::new("up", SelectPrev, search),
        KeyBinding::new("down", SelectNext, search),
        KeyBinding::new("ctrl-p", SelectPrev, search),
        KeyBinding::new("ctrl-n", SelectNext, search),
        KeyBinding::new("cmd-up", SelectFirst, ctx),
        KeyBinding::new("cmd-down", SelectLast, ctx),
        KeyBinding::new("cmd-up", SelectFirst, search),
        KeyBinding::new("cmd-down", SelectLast, search),
        KeyBinding::new("escape", Dismiss, ctx),
        KeyBinding::new("enter", Confirm, ctx),
        KeyBinding::new("shift-cmd-c", CopyPassword, ctx),
        KeyBinding::new("alt-cmd-c", CopyUsername, ctx),
        KeyBinding::new("ctrl-cmd-c", CopyOtp, ctx),
        KeyBinding::new("cmd-y", ToggleReveal, ctx),
        KeyBinding::new("shift-cmd-o", OpenWebsite, ctx),
        KeyBinding::new("cmd-n", NewItem, ctx),
        KeyBinding::new("cmd-e", EditItem, ctx),
        KeyBinding::new("cmd-r", RenameItem, ctx),
        KeyBinding::new("cmd-backspace", DeleteItem, ctx),
        // The search field has focus nearly always; see on_delete_item.
        KeyBinding::new("cmd-backspace", DeleteItem, search),
        KeyBinding::new("shift-cmd-s", SyncNow, ctx),
        KeyBinding::new("cmd-l", Lock, ctx),
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-w", CloseWindow, None),
        KeyBinding::new("escape", CloseDialog, Some("Dialog")),
        KeyBinding::new("cmd-enter", SubmitDialog, Some("Dialog")),
        KeyBinding::new("cmd-s", SubmitDialog, Some("Dialog")),
    ]
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Nav {
    All,
    Recent,
    Folder(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LockState {
    /// At launch: asking gpg-agent, silently, whether it already has the key.
    Checking,
    Locked {
        error: Option<String>,
    },
    /// Checking the passphrase with gpg.
    Unlocking,
    Unlocked,
}

/// What the detail pane shows. Every state names the entry it belongs to, so
/// a secret can never be drawn under another entry's name.
pub enum Detail {
    None,
    Loading { path: String, since: Instant },
    Ready { path: String, secret: Rc<Secret> },
    Failed { path: String, message: String },
}

impl Detail {
    pub fn path(&self) -> Option<&str> {
        match self {
            Detail::None => None,
            Detail::Loading { path, .. }
            | Detail::Ready { path, .. }
            | Detail::Failed { path, .. } => Some(path),
        }
    }
}

/// One visible row of the item list.
pub struct Row {
    /// Index into `entries`.
    pub entry: usize,
    /// Byte offsets into the entry's path that the search matched.
    pub positions: Vec<usize>,
}

/// A folder in the sidebar tree.
pub struct FolderRow {
    pub path: String,
    pub name: String,
    pub depth: usize,
    pub count: usize,
    pub has_children: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Success,
    Info,
    Error,
}

pub struct Toast {
    pub id: u64,
    pub kind: ToastKind,
    pub message: SharedString,
    /// When set, a bar drains over this long: the clipboard wipe.
    pub countdown: Option<Duration>,
    pub shown_for: Duration,
}

pub struct Passr {
    pub(crate) store: Arc<Store>,
    pub(crate) focus: FocusHandle,
    pub(crate) search: Entity<InputState>,
    pub(crate) query: String,

    pub(crate) entries: Vec<Entry>,
    pub(crate) loaded: bool,
    pub(crate) load_error: Option<String>,
    pub(crate) folders: Vec<FolderRow>,
    pub(crate) folder_counts: BTreeMap<String, usize>,
    pub(crate) expanded: HashSet<String>,
    pub(crate) nav: Nav,
    pub(crate) rows: Vec<Row>,
    pub(crate) selected: Option<String>,
    pub(crate) list_scroll: UniformListScrollHandle,

    pub(crate) lock: LockState,
    /// The lock screen's passphrase field.
    pub(crate) passphrase: Entity<InputState>,
    /// Bumped on each failed unlock, to replay the field's shake.
    pub(crate) unlock_attempts: u32,
    /// Why we're locked, when it wasn't the user's doing.
    pub(crate) lock_note: Option<SharedString>,
    pub(crate) secrets: HashMap<String, Rc<Secret>>,
    pub(crate) detail: Detail,
    detail_task: Option<Task<()>>,
    pub(crate) revealed: bool,
    pub(crate) alt_held: bool,
    /// The field whose copy button is showing a checkmark.
    pub(crate) copied: Option<SharedString>,
    copied_task: Option<Task<()>>,
    otp_task: Option<Task<()>>,

    pub(crate) toast: Option<Toast>,
    toast_seq: u64,
    toast_task: Option<Task<()>>,
    clipboard: Option<PendingClip>,

    /// None until checked, or when the store isn't a git repo.
    pub(crate) git_status: Option<store::GitStatus>,
    pub(crate) syncing: bool,
    last_fetch: Option<Instant>,
    git_task: Option<Task<()>>,
    sync_task: Option<Task<()>>,
    /// Sync after every write, unless PASSR_AUTO_SYNC turns it off.
    auto_sync: bool,
    auto_sync_task: Option<Task<()>>,
    /// A write landed while a sync was running; sync again when it's done.
    pending_auto_sync: bool,
    /// An auto-sync failure was already announced; don't repeat it on every
    /// write until one succeeds again.
    auto_sync_error_shown: bool,

    pub(crate) dialog: Option<Dialog>,
    pub(crate) about_open: bool,

    /// A release newer than this build, when the daily check found one.
    pub(crate) update_available: Option<SharedString>,
    /// False when PASSR_UPDATE_CHECK says not to ask GitHub.
    update_check: bool,
    last_update_check: Option<Instant>,
    update_task: Option<Task<()>>,

    /// The detail title is being edited in place to rename the entry.
    pub(crate) editing_title: bool,
    pub(crate) title_input: Entity<InputState>,

    last_activity: Instant,
    auto_lock: Option<Duration>,
    start_task: Option<Task<()>>,
    reload_task: Option<Task<()>>,
    unlock_task: Option<Task<()>>,
    auto_lock_task: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

/// A secret we put on the clipboard and will wipe.
struct PendingClip {
    text: String,
    copied_at: Instant,
    ttl: Duration,
    _wipe: Task<()>,
    _tick: Task<()>,
}

impl Passr {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search"));
        let title_input = cx.new(|cx| InputState::new(window, cx).placeholder("folder/name"));
        let passphrase = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .placeholder("Passphrase")
        });
        let mut subscriptions = vec![
            cx.subscribe_in(
                &passphrase,
                window,
                |this, _, event, window, cx| match event {
                    InputEvent::PressEnter { .. } => this.unlock(window, cx),
                    InputEvent::Change => {
                        // Typing again clears the last complaint.
                        if let LockState::Locked { error: Some(_) } = this.lock {
                            this.lock = LockState::Locked { error: None };
                            cx.notify();
                        }
                    }
                    _ => {}
                },
            ),
            cx.subscribe_in(
                &search,
                window,
                |this, state, event, window, cx| match event {
                    InputEvent::Change => {
                        this.query = state.read(cx).value().to_string();
                        this.refilter(true, cx);
                        this.scroll_to_selected();
                        this.load_selected_if_changed(window, cx);
                    }
                    InputEvent::PressEnter { .. } => this.copy_password(&CopyPassword, window, cx),
                    _ => {}
                },
            ),
            cx.subscribe_in(
                &title_input,
                window,
                |this, _, event, window, cx| match event {
                    InputEvent::PressEnter { .. } => this.commit_title_rename(window, cx),
                    // Clicking elsewhere abandons the edit rather than
                    // renaming by surprise.
                    InputEvent::Blur if this.editing_title => {
                        this.editing_title = false;
                        cx.notify();
                    }
                    _ => {}
                },
            ),
            cx.observe_window_appearance(window, |_, window, cx| {
                theme::sync(window, cx);
                cx.notify();
            }),
            // Pick up changes made outside passr (git pull, `pass` in a
            // terminal) whenever the window comes back to the front.
            cx.observe_window_activation(window, |this, window, cx| {
                if window.is_window_active() && this.loaded {
                    this.reload(None, window, cx);
                    this.refresh_git_status(true, cx);
                    this.check_for_update(cx);
                }
            }),
        ];
        subscriptions.shrink_to_fit();

        let auto_lock = std::env::var("PASSR_AUTO_LOCK_MINUTES")
            .ok()
            .and_then(|v| v.trim().parse::<u64>().ok())
            .map(|m| (m > 0).then(|| Duration::from_secs(m * 60)))
            .unwrap_or(Some(DEFAULT_AUTO_LOCK));

        let mut this = Self {
            store: Arc::new(Store::from_env()),
            focus: cx.focus_handle(),
            search,
            query: String::new(),
            entries: Vec::new(),
            loaded: false,
            load_error: None,
            folders: Vec::new(),
            folder_counts: BTreeMap::new(),
            expanded: HashSet::new(),
            nav: Nav::All,
            rows: Vec::new(),
            selected: None,
            list_scroll: UniformListScrollHandle::new(),
            lock: LockState::Checking,
            passphrase,
            unlock_attempts: 0,
            lock_note: None,
            secrets: HashMap::new(),
            detail: Detail::None,
            detail_task: None,
            revealed: false,
            alt_held: false,
            copied: None,
            copied_task: None,
            otp_task: None,
            toast: None,
            toast_seq: 0,
            toast_task: None,
            clipboard: None,
            git_status: None,
            syncing: false,
            last_fetch: None,
            git_task: None,
            sync_task: None,
            auto_sync: std::env::var("PASSR_AUTO_SYNC")
                .map_or(true, |v| !matches!(v.trim(), "0" | "off" | "false" | "no")),
            auto_sync_task: None,
            pending_auto_sync: false,
            auto_sync_error_shown: false,
            dialog: None,
            about_open: false,
            update_available: None,
            update_check: std::env::var("PASSR_UPDATE_CHECK")
                .map_or(true, |v| !matches!(v.trim(), "0" | "off" | "false" | "no")),
            last_update_check: None,
            update_task: None,
            editing_title: false,
            title_input,
            last_activity: Instant::now(),
            auto_lock,
            start_task: None,
            reload_task: None,
            unlock_task: None,
            auto_lock_task: None,
            _subscriptions: subscriptions,
        };
        this.start(window, cx);
        this
    }

    /* ── loading ─────────────────────────────────────────────── */

    /// List the store, then see whether gpg-agent can already decrypt it.
    fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.refresh_git_status(true, cx);
        self.check_for_update(cx);
        let store = self.store.clone();
        self.start_task = Some(cx.spawn_in(window, async move |this, cx| {
            let listed = cx
                .background_spawn({
                    let store = store.clone();
                    async move { list_store(&store) }
                })
                .await;
            let probe_path = listed
                .as_ref()
                .ok()
                .and_then(|e| e.first())
                .map(|e| e.path.clone());
            this.update_in(cx, |this, window, cx| {
                this.apply_listing(listed, None, window, cx);
            })
            .ok();

            let Some(probe_path) = probe_path else {
                // Nothing to decrypt (empty or missing store): nothing to lock.
                this.update_in(cx, |this, window, cx| this.finish_unlock(None, window, cx))
                    .ok();
                return;
            };
            let probe = cx
                .background_spawn(async move { store.show(&probe_path).map(|d| (probe_path, d)) })
                .await;
            this.update_in(cx, |this, window, cx| match probe {
                Ok((path, Decrypted::Text(raw))) => {
                    this.finish_unlock(Some((path, raw)), window, cx)
                }
                Ok((_, Decrypted::NeedsPassphrase)) => {
                    this.lock = LockState::Locked { error: None };
                    this.focus_passphrase(window, cx);
                    cx.notify();
                }
                Err(_) => {
                    // gpg failed for some other reason. Don't hide the store
                    // behind a lock; the detail pane will show the error.
                    this.finish_unlock(None, window, cx);
                }
            })
            .ok();
        }));
        self.start_auto_lock_timer(window, cx);
    }

    pub(crate) fn reload(
        &mut self,
        keep: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Writes commit through pass, so the ahead count likely moved too.
        self.refresh_git_status(false, cx);
        let store = self.store.clone();
        self.reload_task = Some(cx.spawn_in(window, async move |this, cx| {
            let listed = cx.background_spawn(async move { list_store(&store) }).await;
            this.update_in(cx, |this, window, cx| {
                this.apply_listing(listed, keep, window, cx)
            })
            .ok();
        }));
    }

    fn apply_listing(
        &mut self,
        listed: anyhow::Result<Vec<Entry>>,
        keep: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.loaded = true;
        match listed {
            Ok(entries) => {
                // Forget secrets for entries that changed on disk.
                let before: HashMap<&str, SystemTime> = self
                    .entries
                    .iter()
                    .map(|e| (e.path.as_str(), e.modified))
                    .collect();
                let stale: Vec<String> = entries
                    .iter()
                    .filter(|e| {
                        before
                            .get(e.path.as_str())
                            .is_some_and(|m| *m != e.modified)
                    })
                    .map(|e| e.path.clone())
                    .collect();
                for path in &stale {
                    self.secrets.remove(path);
                }
                self.entries = entries;
                self.load_error = None;
                self.rebuild_folders();
                if let Some(keep) = keep {
                    self.selected = Some(keep);
                }
                if let Nav::Folder(f) = &self.nav
                    && !self.folder_counts.contains_key(f)
                {
                    self.nav = Nav::All;
                }
                self.refilter(false, cx);
                self.scroll_to_selected();
                // Decrypt again when the selection moved, or its file changed.
                let shown = self.detail.path().map(str::to_string);
                let stale_shown = shown.as_ref().is_some_and(|p| stale.contains(p));
                if shown != self.selected || stale_shown {
                    self.load_selected(window, cx);
                }
            }
            Err(e) => {
                self.entries.clear();
                self.rows.clear();
                self.folders.clear();
                self.load_error = Some(e.to_string());
            }
        }
        cx.notify();
    }

    fn rebuild_folders(&mut self) {
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for e in &self.entries {
            if e.folder.is_empty() {
                continue;
            }
            let mut prefix = String::new();
            for seg in e.folder.split('/') {
                if !prefix.is_empty() {
                    prefix.push('/');
                }
                prefix.push_str(seg);
                *counts.entry(prefix.clone()).or_default() += 1;
            }
        }
        self.folder_counts = counts;
        self.rebuild_folder_rows();
    }

    pub(crate) fn rebuild_folder_rows(&mut self) {
        let mut rows = Vec::new();
        let mut keys: Vec<&String> = self.folder_counts.keys().collect();
        keys.sort_by_key(|k| k.to_lowercase());
        for path in keys {
            let depth = path.matches('/').count();
            // Only show a subfolder when every ancestor is expanded.
            let visible = path
                .match_indices('/')
                .all(|(i, _)| self.expanded.contains(&path[..i]));
            if !visible {
                continue;
            }
            let prefix = format!("{path}/");
            let has_children = self.folder_counts.keys().any(|k| k.starts_with(&prefix));
            rows.push(FolderRow {
                name: path.rsplit('/').next().unwrap_or(path).to_string(),
                path: path.clone(),
                depth,
                count: self.folder_counts[path],
                has_children,
            });
        }
        self.folders = rows;
    }

    /// Recompute the visible rows from the nav and the query.
    pub(crate) fn refilter(&mut self, select_top: bool, cx: &mut Context<Self>) {
        let in_nav: Vec<usize> = match &self.nav {
            Nav::All => (0..self.entries.len()).collect(),
            Nav::Recent => {
                let mut idx: Vec<usize> = (0..self.entries.len()).collect();
                idx.sort_by(|a, b| self.entries[*b].modified.cmp(&self.entries[*a].modified));
                idx.truncate(RECENT_LIMIT);
                idx
            }
            Nav::Folder(f) => {
                let prefix = format!("{f}/");
                (0..self.entries.len())
                    .filter(|i| {
                        let folder = &self.entries[*i].folder;
                        folder == f || folder.starts_with(&prefix)
                    })
                    .collect()
            }
        };

        let query = self.query.trim();
        self.rows = if query.is_empty() {
            in_nav
                .into_iter()
                .map(|entry| Row {
                    entry,
                    positions: Vec::new(),
                })
                .collect()
        } else {
            let mut scored: Vec<(i32, usize, Row)> = in_nav
                .into_iter()
                .enumerate()
                .filter_map(|(order, entry)| {
                    fuzzy::fuzzy_match(&self.entries[entry].path, query).map(|m| {
                        (
                            m.score,
                            order,
                            Row {
                                entry,
                                positions: m.positions,
                            },
                        )
                    })
                })
                .collect();
            scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
            scored.into_iter().map(|(_, _, row)| row).collect()
        };

        let still_visible = self
            .selected
            .as_ref()
            .is_some_and(|s| self.rows.iter().any(|r| &self.entries[r.entry].path == s));
        if select_top || !still_visible {
            self.selected = self
                .rows
                .first()
                .map(|r| self.entries[r.entry].path.clone());
        }
        cx.notify();
    }

    pub(crate) fn selected_entry(&self) -> Option<&Entry> {
        let path = self.selected.as_ref()?;
        self.entries.iter().find(|e| &e.path == path)
    }

    fn selected_index(&self) -> Option<usize> {
        let path = self.selected.as_ref()?;
        self.rows
            .iter()
            .position(|r| &self.entries[r.entry].path == path)
    }

    pub(crate) fn scroll_to_selected(&self) {
        if let Some(ix) = self.selected_index() {
            self.list_scroll.scroll_to_item(ix, ScrollStrategy::Nearest);
        }
    }

    /* ── selection & decryption ──────────────────────────────── */

    pub(crate) fn select_path(
        &mut self,
        path: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.selected.as_deref() == Some(path.as_str()) {
            return;
        }
        self.selected = Some(path);
        self.scroll_to_selected();
        self.load_selected(window, cx);
        cx.notify();
    }

    fn move_selection(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) {
        if self.rows.is_empty() || self.dialog.is_some() {
            return;
        }
        let current = self.selected_index();
        let next = match current {
            None => 0,
            Some(i) => (i as isize + delta).clamp(0, self.rows.len() as isize - 1) as usize,
        };
        let path = self.entries[self.rows[next].entry].path.clone();
        self.select_path(path, window, cx);
    }

    pub(crate) fn load_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A different entry is coming up; an in-progress rename is moot.
        self.editing_title = false;
        self.revealed = false;
        self.copied = None;
        self.detail_task = None;
        self.otp_task = None;

        let Some(path) = self.selected.clone() else {
            self.detail = Detail::None;
            return;
        };
        if self.lock != LockState::Unlocked {
            self.detail = Detail::None;
            return;
        }
        if let Some(secret) = self.secrets.get(&path).cloned() {
            self.set_ready(path, secret, cx);
            return;
        }

        // Keep showing a Failed state for the same entry rather than flashing.
        self.detail = Detail::Loading {
            path: path.clone(),
            since: Instant::now(),
        };
        let store = self.store.clone();
        self.detail_task = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(DECRYPT_DEBOUNCE).await;
            // After a moment, say we're still waiting on gpg.
            let nudge = cx.spawn({
                let this = this.clone();
                async move |cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(900))
                        .await;
                    this.update(cx, |_, cx| cx.notify()).ok();
                }
            });
            let result = cx
                .background_spawn({
                    let path = path.clone();
                    async move { store.show(&path) }
                })
                .await;
            drop(nudge);
            this.update_in(cx, |this, window, cx| {
                if this.selected.as_deref() != Some(path.as_str()) {
                    return;
                }
                match result {
                    Ok(Decrypted::NeedsPassphrase) => {
                        // gpg-agent's cache expired (or this entry is for
                        // another key): ask, rather than fail.
                        this.enter_locked(
                            Some("gpg-agent needs your passphrase again.".into()),
                            false,
                            window,
                            cx,
                        );
                        return;
                    }
                    Ok(Decrypted::Text(raw)) => {
                        let secret = Rc::new(Secret::parse(&raw));
                        if this.lock == LockState::Unlocked {
                            this.secrets.insert(path.clone(), secret.clone());
                        }
                        this.set_ready(path, secret, cx);
                    }
                    Err(e) => {
                        this.detail = Detail::Failed {
                            path,
                            message: e.to_string(),
                        }
                    }
                }
                cx.notify();
            })
            .ok();
        }));
    }

    fn set_ready(&mut self, path: String, secret: Rc<Secret>, cx: &mut Context<Self>) {
        let has_otp = secret.otp.is_some();
        self.detail = Detail::Ready { path, secret };
        self.otp_task = None;
        if has_otp {
            // Repaint on each second boundary so the code and ring stay live.
            self.otp_task = Some(cx.spawn(async move |this, cx| {
                loop {
                    let now = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .unwrap_or_default();
                    let wait = 1000 - now.subsec_millis() as u64 + 5;
                    cx.background_executor()
                        .timer(Duration::from_millis(wait))
                        .await;
                    if this.update(cx, |_, cx| cx.notify()).is_err() {
                        break;
                    }
                }
            }));
        }
        cx.notify();
    }

    /// The decrypted secret for the selected entry, and only that entry.
    pub(crate) fn current_secret(&self) -> Option<Rc<Secret>> {
        match &self.detail {
            Detail::Ready { path, secret } if self.selected.as_deref() == Some(path.as_str()) => {
                Some(secret.clone())
            }
            _ => None,
        }
    }

    pub(crate) fn concealed_visible(&self) -> bool {
        self.revealed || self.alt_held
    }

    /* ── lock ────────────────────────────────────────────────── */

    pub(crate) fn lock(&mut self, _: &Lock, window: &mut Window, cx: &mut Context<Self>) {
        if self.lock != LockState::Unlocked {
            return;
        }
        self.enter_locked(None, true, window, cx);
    }

    /// Drop every decrypted secret and show the lock screen. `forget_agent`
    /// also makes gpg-agent forget the passphrase, so unlocking needs it.
    pub(crate) fn enter_locked(
        &mut self,
        note: Option<SharedString>,
        forget_agent: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.secrets.clear();
        self.detail = Detail::None;
        self.detail_task = None;
        self.otp_task = None;
        self.revealed = false;
        self.dialog = None;
        self.editing_title = false;
        self.toast = None;
        self.clear_clipboard_now(cx);
        self.lock = LockState::Locked { error: None };
        self.lock_note = note;
        if forget_agent {
            cx.background_spawn(async { store::forget_agent_passphrases() })
                .detach();
        }
        self.focus_passphrase(window, cx);
        cx.notify();
    }

    pub(crate) fn focus_passphrase(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let handle = self.passphrase.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
    }

    /// Unlock with what's in the passphrase field. An empty field just checks
    /// whether gpg-agent has the passphrase already (say, from a terminal).
    pub(crate) fn unlock(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.lock, LockState::Unlocking | LockState::Unlocked) {
            return;
        }
        let passphrase = Zeroizing::new(self.passphrase.read(cx).value().to_string());
        self.passphrase
            .update(cx, |s, cx| s.set_value("", window, cx));

        let Some(path) = self
            .selected
            .clone()
            .or_else(|| self.entries.first().map(|e| e.path.clone()))
        else {
            self.finish_unlock(None, window, cx);
            return;
        };
        self.lock = LockState::Unlocking;
        cx.notify();
        let store = self.store.clone();
        self.unlock_task = Some(cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_spawn({
                    let path = path.clone();
                    async move {
                        if passphrase.is_empty() {
                            store.show(&path)
                        } else {
                            store
                                .show_with_passphrase(&path, &passphrase)
                                .map(Decrypted::Text)
                        }
                    }
                })
                .await;
            this.update_in(cx, |this, window, cx| {
                let error = match result {
                    Ok(Decrypted::Text(raw)) => {
                        this.finish_unlock(Some((path, raw)), window, cx);
                        return;
                    }
                    Ok(Decrypted::NeedsPassphrase) => "Enter your passphrase to unlock".to_string(),
                    // Includes a wrong passphrase (store::BadPassphrase).
                    Err(e) => e.to_string(),
                };
                this.unlock_attempts += 1;
                this.lock = LockState::Locked { error: Some(error) };
                this.focus_passphrase(window, cx);
                cx.notify();
            })
            .ok();
        }));
    }

    fn finish_unlock(
        &mut self,
        decrypted: Option<(String, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.lock = LockState::Unlocked;
        self.lock_note = None;
        self.last_activity = Instant::now();
        if let Some((path, raw)) = decrypted {
            self.secrets.insert(path, Rc::new(Secret::parse(&raw)));
        }
        self.load_selected(window, cx);
        self.focus_search(window, cx);
        cx.notify();
    }

    fn start_auto_lock_timer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(limit) = self.auto_lock else { return };
        self.auto_lock_task = Some(cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_secs(15))
                    .await;
                let alive = this.update_in(cx, |this, window, cx| {
                    if this.lock == LockState::Unlocked && this.last_activity.elapsed() >= limit {
                        this.lock(&Lock, window, cx);
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        }));
    }

    pub(crate) fn note_activity(&mut self) {
        self.last_activity = Instant::now();
    }

    /* ── git sync ────────────────────────────────────────────── */

    /// Recompute where the store stands against its remote. `fetch` asks the
    /// remote first (at most once a [`FETCH_INTERVAL`]); without it the
    /// status is local-only and instant.
    pub(crate) fn refresh_git_status(&mut self, fetch: bool, cx: &mut Context<Self>) {
        if !self.store.is_git() {
            self.git_status = None;
            return;
        }
        let fetch = fetch
            && self
                .last_fetch
                .is_none_or(|at| at.elapsed() >= FETCH_INTERVAL);
        if fetch {
            self.last_fetch = Some(Instant::now());
        }
        let store = self.store.clone();
        self.git_task = Some(cx.spawn(async move |this, cx| {
            let status = cx
                .background_spawn(async move {
                    if fetch {
                        // Offline is fine: show what the last fetch knew.
                        let _ = store.git_fetch();
                    }
                    store.git_status().ok()
                })
                .await;
            this.update(cx, |this, cx| {
                this.git_status = status;
                cx.notify();
            })
            .ok();
        }));
    }

    fn on_sync(&mut self, _: &SyncNow, window: &mut Window, cx: &mut Context<Self>) {
        self.sync(window, cx);
    }

    /// Pull what the remote has and push what's local, then say what happened.
    pub(crate) fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sync_impl(true, window, cx);
    }

    /// After a write settles, sync without saying anything unless it matters.
    /// pass has already committed, so this is what carries the change up.
    pub(crate) fn schedule_auto_sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.auto_sync || !self.store.is_git() {
            return;
        }
        // Each write restarts the timer, batching a burst into one sync.
        self.auto_sync_task = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(AUTO_SYNC_DEBOUNCE).await;
            this.update_in(cx, |this, window, cx| this.sync_impl(false, window, cx))
                .ok();
        }));
    }

    /// `announce`: a sync the user asked for reports everything; an automatic
    /// one only speaks when something was pulled or something went wrong.
    fn sync_impl(&mut self, announce: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.lock != LockState::Unlocked {
            return;
        }
        if self.syncing {
            if !announce {
                self.pending_auto_sync = true;
            }
            return;
        }
        if !self.store.is_git() {
            if announce {
                self.show_toast(
                    ToastKind::Info,
                    "This store isn't a git repository",
                    None,
                    cx,
                );
            }
            return;
        }
        // Without an upstream a sync can only fail; don't nag about it on
        // every write. The sidebar already says "No upstream".
        if !announce && matches!(self.git_status, Some(s) if !s.has_upstream) {
            return;
        }
        self.syncing = true;
        cx.notify();
        let store = self.store.clone();
        self.sync_task = Some(cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let outcome = store.git_sync()?;
                    let status = store.git_status().ok();
                    anyhow::Ok((outcome, status))
                })
                .await;
            this.update_in(cx, |this, window, cx| {
                this.syncing = false;
                this.last_fetch = Some(Instant::now());
                match result {
                    Ok((outcome, status)) => {
                        this.git_status = status;
                        this.auto_sync_error_shown = false;
                        let message = match (outcome.pulled, outcome.pushed) {
                            (0, 0) => "Already up to date".to_string(),
                            (0, pushed) => format!("Pushed {}", commits(pushed)),
                            (pulled, 0) => format!("Pulled {}", commits(pulled)),
                            (pulled, pushed) => {
                                format!("Pulled {}, pushed {}", commits(pulled), commits(pushed))
                            }
                        };
                        if announce || outcome.pulled > 0 {
                            this.show_toast(ToastKind::Success, message, None, cx);
                        }
                        // What was pulled may be on screen: reread the store.
                        let keep = this.selected.clone();
                        this.reload(keep, window, cx);
                    }
                    Err(e) => {
                        if announce || !this.auto_sync_error_shown {
                            this.show_toast(ToastKind::Error, e.to_string(), None, cx);
                        }
                        if !announce {
                            this.auto_sync_error_shown = true;
                        }
                        this.refresh_git_status(false, cx);
                    }
                }
                if this.pending_auto_sync {
                    this.pending_auto_sync = false;
                    this.schedule_auto_sync(window, cx);
                }
                cx.notify();
            })
            .ok();
        }));
    }

    /* ── inline rename ───────────────────────────────────────── */

    /// Turn the detail title into an input holding the full path.
    pub(crate) fn start_title_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dialog.is_some() || self.lock != LockState::Unlocked {
            return;
        }
        let Some(entry) = self.selected_entry().cloned() else {
            return;
        };
        self.title_input.update(cx, |s, cx| {
            s.set_value(entry.path.clone(), window, cx);
            s.focus(window, cx);
            s.select_all(window, cx);
        });
        self.editing_title = true;
        cx.notify();
    }

    pub(crate) fn cancel_title_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.editing_title {
            self.editing_title = false;
            self.focus_search(window, cx);
            cx.notify();
        }
    }

    /// Enter in the title: rename the entry to what was typed, through
    /// `pass mv`, exactly as the Rename dialog would.
    pub(crate) fn commit_title_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.editing_title {
            return;
        }
        let Some(from) = self.selected.clone() else {
            self.editing_title = false;
            cx.notify();
            return;
        };
        let to = self.title_input.read(cx).value().trim().to_string();
        if to == from || to.is_empty() {
            self.cancel_title_edit(window, cx);
            return;
        }
        // Complaints keep the edit open so the name can be fixed.
        if let Some(err) = store::validate_entry_name(&to) {
            self.show_toast(ToastKind::Error, err, None, cx);
            return;
        }
        if self.entries.iter().any(|e| e.path == to) {
            self.show_toast(ToastKind::Error, format!("{to} already exists"), None, cx);
            return;
        }
        self.editing_title = false;
        cx.notify();

        let store = self.store.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_spawn({
                    let (from, to) = (from.clone(), to.clone());
                    async move { store.rename(&from, &to) }
                })
                .await;
            this.update_in(cx, |this, window, cx| match result {
                Ok(()) => {
                    this.secrets.remove(&from);
                    if this.detail.path() == Some(from.as_str()) {
                        this.detail = Detail::None;
                    }
                    // The new name may fall outside the current search or
                    // folder; widen so the selection can follow it.
                    if !this.query.is_empty() {
                        this.query.clear();
                        this.search.update(cx, |s, cx| s.set_value("", window, cx));
                    }
                    if let Nav::Folder(f) = &this.nav
                        && !to.starts_with(&format!("{f}/"))
                    {
                        this.nav = Nav::All;
                    }
                    this.reload(Some(to.clone()), window, cx);
                    this.schedule_auto_sync(window, cx);
                    this.focus_search(window, cx);
                    this.show_toast(ToastKind::Success, format!("Renamed to {to}"), None, cx);
                }
                Err(e) => this.show_toast(ToastKind::Error, e.to_string(), None, cx),
            })
            .ok();
        })
        .detach();
    }

    /* ── update check ────────────────────────────────────────── */

    /// See whether GitHub has a newer release, at most once a day. Quiet on
    /// every failure: no update nudge is the worst that happens.
    pub(crate) fn check_for_update(&mut self, cx: &mut Context<Self>) {
        if !self.update_check
            || self
                .last_update_check
                .is_some_and(|at| at.elapsed() < UPDATE_CHECK_INTERVAL)
        {
            return;
        }
        self.last_update_check = Some(Instant::now());
        self.update_task = Some(cx.spawn(async move |this, cx| {
            let latest = cx
                .background_spawn(async { crate::update::latest_version() })
                .await;
            this.update(cx, |this, cx| {
                if let Some(latest) = latest
                    && crate::update::is_newer(&latest, crate::update::CURRENT)
                {
                    this.update_available = Some(latest.into());
                    cx.notify();
                }
            })
            .ok();
        }));
    }

    /* ── about ───────────────────────────────────────────────── */

    pub(crate) fn on_about(&mut self, _: &About, _: &mut Window, cx: &mut Context<Self>) {
        self.about_open = true;
        cx.notify();
    }

    pub(crate) fn close_about(&mut self, cx: &mut Context<Self>) {
        if self.about_open {
            self.about_open = false;
            cx.notify();
        }
    }

    /* ── clipboard ───────────────────────────────────────────── */

    fn clip_ttl() -> Duration {
        let secs = std::env::var("PASSWORD_STORE_CLIP_TIME")
            .ok()
            .and_then(|v| v.trim().parse::<u64>().ok())
            .filter(|s| *s > 0)
            .unwrap_or(45);
        Duration::from_secs(secs)
    }

    /// Copy `text`, then clear the clipboard after PASSWORD_STORE_CLIP_TIME,
    /// but only if it still holds what we put there.
    pub(crate) fn copy_secret(
        &mut self,
        text: String,
        what: &str,
        field_id: SharedString,
        cx: &mut Context<Self>,
    ) {
        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
        let ttl = Self::clip_ttl();
        let wipe = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(ttl).await;
            this.update(cx, |this, cx| {
                this.clear_clipboard_now(cx);
            })
            .ok();
        });
        // Repaint the sidebar countdown a few times a second.
        let tick = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        });
        self.clipboard = Some(PendingClip {
            text,
            copied_at: Instant::now(),
            ttl,
            _wipe: wipe,
            _tick: tick,
        });
        self.flash_copied(field_id, cx);
        self.show_toast(ToastKind::Success, format!("{what} copied"), Some(ttl), cx);
    }

    /// Time left before the clipboard is wiped, and that as a fraction.
    pub(crate) fn clipboard_remaining(&self) -> Option<(Duration, f32)> {
        let clip = self.clipboard.as_ref()?;
        let left = clip.ttl.saturating_sub(clip.copied_at.elapsed());
        Some((left, left.as_secs_f32() / clip.ttl.as_secs_f32()))
    }

    /// Wipe the clipboard now, if it still holds the secret we put there.
    pub(crate) fn clear_clipboard_now(&mut self, cx: &mut Context<Self>) {
        if let Some(clip) = self.clipboard.take() {
            let ours = cx
                .read_from_clipboard()
                .and_then(|item| item.text())
                .is_some_and(|current| current == clip.text);
            if ours {
                cx.write_to_clipboard(ClipboardItem::new_string(String::new()));
            }
            cx.notify();
        }
    }

    /// Wipe a pending secret on quit rather than leaving it behind.
    pub fn on_quit(&mut self, cx: &mut Context<Self>) {
        self.clear_clipboard_now(cx);
        self.secrets.clear();
    }

    fn flash_copied(&mut self, field_id: SharedString, cx: &mut Context<Self>) {
        self.copied = Some(field_id.clone());
        self.copied_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(1600))
                .await;
            this.update(cx, |this, cx| {
                if this.copied.as_ref() == Some(&field_id) {
                    this.copied = None;
                    cx.notify();
                }
            })
            .ok();
        }));
        cx.notify();
    }

    pub(crate) fn show_toast(
        &mut self,
        kind: ToastKind,
        message: impl Into<SharedString>,
        countdown: Option<Duration>,
        cx: &mut Context<Self>,
    ) {
        self.toast_seq += 1;
        let id = self.toast_seq;
        let shown_for = match kind {
            ToastKind::Success => Duration::from_millis(2800),
            ToastKind::Info => Duration::from_millis(3200),
            ToastKind::Error => Duration::from_millis(5000),
        };
        self.toast = Some(Toast {
            id,
            kind,
            message: message.into(),
            countdown,
            shown_for,
        });
        self.toast_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(shown_for + crate::ui::toast::EXIT_DURATION)
                .await;
            this.update(cx, |this, cx| {
                if this.toast.as_ref().is_some_and(|t| t.id == id) {
                    this.toast = None;
                    cx.notify();
                }
            })
            .ok();
        }));
        cx.notify();
    }

    /* ── actions ─────────────────────────────────────────────── */

    pub(crate) fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let handle = self.search.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
    }

    /// Empty the search field and show the whole list again, keeping the
    /// selection. (Setting the field's value doesn't emit a change event.)
    pub(crate) fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |s, cx| s.set_value("", window, cx));
        self.query.clear();
        self.refilter(false, cx);
        self.scroll_to_selected();
        self.load_selected_if_changed(window, cx);
    }

    /// Decrypt the selection unless the detail pane already shows it.
    pub(crate) fn load_selected_if_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.detail.path() != self.selected.as_deref() {
            self.load_selected(window, cx);
        }
    }

    /// Typing anywhere searches: a printable key pressed while nothing
    /// in particular has focus goes to the search field.
    fn type_to_search(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let m = &e.keystroke.modifiers;
        if !self.focus.is_focused(window)
            || self.dialog.is_some()
            || self.lock != LockState::Unlocked
            || m.platform
            || m.control
            || m.function
        {
            return;
        }
        let Some(text) = e.keystroke.key_char.as_deref() else {
            return;
        };
        if text.is_empty() || text.chars().any(|c| c.is_control()) {
            return;
        }
        let next = format!("{}{}", self.query, text);
        self.search
            .update(cx, |s, cx| s.set_value(next.clone(), window, cx));
        self.query = next;
        self.refilter(true, cx);
        self.scroll_to_selected();
        self.load_selected_if_changed(window, cx);
        self.focus_search(window, cx);
        cx.stop_propagation();
    }

    fn on_focus_search(&mut self, _: &FocusSearch, window: &mut Window, cx: &mut Context<Self>) {
        if self.dialog.is_some() || self.lock != LockState::Unlocked {
            return;
        }
        self.focus_search(window, cx);
        self.search.update(cx, |s, cx| s.select_all(window, cx));
    }

    fn on_select_next(&mut self, _: &SelectNext, window: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(1, window, cx);
    }

    fn on_select_prev(&mut self, _: &SelectPrev, window: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(-1, window, cx);
    }

    fn on_select_first(&mut self, _: &SelectFirst, window: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(isize::MIN / 2, window, cx);
    }

    fn on_select_last(&mut self, _: &SelectLast, window: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(isize::MAX / 2, window, cx);
    }

    fn on_dismiss(&mut self, _: &Dismiss, window: &mut Window, cx: &mut Context<Self>) {
        if self.about_open {
            self.close_about(cx);
        } else if self.editing_title {
            self.cancel_title_edit(window, cx);
        } else if self.dialog.is_some() {
            self.close_dialog(window, cx);
        } else if !self.query.is_empty() {
            self.clear_search(window, cx);
            self.focus_search(window, cx);
        } else if self.revealed {
            self.revealed = false;
            cx.notify();
        }
    }

    /// Enter: unlock on the lock screen, confirm a dialog, or copy the password.
    fn on_confirm(&mut self, _: &Confirm, window: &mut Window, cx: &mut Context<Self>) {
        if self.editing_title {
            // The title input's own PressEnter already commits the rename.
            return;
        }
        match self.lock {
            LockState::Locked { .. } => self.unlock(window, cx),
            LockState::Unlocked if self.dialog.is_some() => self.submit_dialog(window, cx),
            LockState::Unlocked => self.copy_password(&CopyPassword, window, cx),
            _ => {}
        }
    }

    pub(crate) fn copy_password(
        &mut self,
        _: &CopyPassword,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.dialog.is_some() {
            return;
        }
        match self.current_secret() {
            Some(s) if !s.password.is_empty() => {
                self.copy_secret(s.password.clone(), "Password", "password".into(), cx)
            }
            Some(_) => self.show_toast(ToastKind::Info, "This item has no password", None, cx),
            None => self.not_ready_toast(cx),
        }
    }

    fn copy_username(&mut self, _: &CopyUsername, _: &mut Window, cx: &mut Context<Self>) {
        if self.dialog.is_some() {
            return;
        }
        match self.current_secret() {
            Some(s) => match &s.username {
                Some(u) => self.copy_secret(u.value.clone(), "Username", "username".into(), cx),
                None => self.show_toast(ToastKind::Info, "This item has no username", None, cx),
            },
            None => self.not_ready_toast(cx),
        }
    }

    fn copy_otp(&mut self, _: &CopyOtp, _: &mut Window, cx: &mut Context<Self>) {
        if self.dialog.is_some() {
            return;
        }
        match self.current_secret() {
            Some(s) => match &s.otp {
                Some(otp) => {
                    let (code, _, _) = otp.now();
                    self.copy_secret(code, "One-time password", "otp".into(), cx)
                }
                None => self.show_toast(
                    ToastKind::Info,
                    "This item has no one-time password",
                    None,
                    cx,
                ),
            },
            None => self.not_ready_toast(cx),
        }
    }

    fn not_ready_toast(&mut self, cx: &mut Context<Self>) {
        if self.selected.is_some() {
            self.show_toast(ToastKind::Info, "Still decrypting…", None, cx);
        }
    }

    pub(crate) fn toggle_reveal(
        &mut self,
        _: &ToggleReveal,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.current_secret().is_some() {
            self.revealed = !self.revealed;
            cx.notify();
        }
    }

    pub(crate) fn open_website(&mut self, _: &OpenWebsite, _: &mut Window, cx: &mut Context<Self>) {
        let url = self.current_secret().and_then(|s| {
            s.website
                .as_ref()
                .and_then(|w| crate::secret::openable_url(&w.value))
        });
        match url {
            Some(url) => cx.open_url(&url),
            None => self.show_toast(ToastKind::Info, "This item has no website", None, cx),
        }
    }

    pub(crate) fn set_nav(&mut self, nav: Nav, window: &mut Window, cx: &mut Context<Self>) {
        if self.nav == nav {
            return;
        }
        self.nav = nav;
        self.refilter(true, cx);
        self.list_scroll.scroll_to_item(0, ScrollStrategy::Top);
        self.load_selected_if_changed(window, cx);
    }

    pub(crate) fn toggle_folder(&mut self, path: &str, cx: &mut Context<Self>) {
        if !self.expanded.remove(path) {
            self.expanded.insert(path.to_string());
        }
        self.rebuild_folder_rows();
        cx.notify();
    }

    fn quit(&mut self, _: &Quit, _: &mut Window, cx: &mut Context<Self>) {
        self.on_quit(cx);
        cx.quit();
    }

    fn close_window(&mut self, _: &CloseWindow, _: &mut Window, cx: &mut Context<Self>) {
        // One window, so closing it is quitting.
        self.on_quit(cx);
        cx.quit();
    }
}

fn commits(n: usize) -> String {
    if n == 1 {
        "1 commit".to_string()
    } else {
        format!("{n} commits")
    }
}

fn list_store(store: &Store) -> anyhow::Result<Vec<Entry>> {
    if !store::pass_available() {
        anyhow::bail!(
            "`pass` isn't installed. Install it with `brew install pass`, then reopen passr."
        );
    }
    if !store.is_initialised() {
        anyhow::bail!(
            "No password store at {}. Run `pass init <gpg-id>` to create one.",
            store.pretty_root()
        );
    }
    store.list()
}

impl Focusable for Passr {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Passr {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = theme::palette(cx);
        let unlocked = self.lock == LockState::Unlocked;

        div()
            .id("passr")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::on_focus_search))
            .on_action(cx.listener(Self::on_select_next))
            .on_action(cx.listener(Self::on_select_prev))
            .on_action(cx.listener(Self::on_select_first))
            .on_action(cx.listener(Self::on_select_last))
            .on_action(cx.listener(Self::on_dismiss))
            .on_action(cx.listener(Self::on_confirm))
            .on_action(cx.listener(Self::copy_password))
            .on_action(cx.listener(Self::copy_username))
            .on_action(cx.listener(Self::copy_otp))
            .on_action(cx.listener(Self::toggle_reveal))
            .on_action(cx.listener(Self::open_website))
            .on_action(cx.listener(Self::on_sync))
            .on_action(cx.listener(Self::on_about))
            .on_action(cx.listener(Self::lock))
            .on_action(cx.listener(Self::on_new_item))
            .on_action(cx.listener(Self::on_edit_item))
            .on_action(cx.listener(Self::on_rename_item))
            .on_action(cx.listener(Self::on_delete_item))
            .on_action(cx.listener(Self::on_submit_dialog))
            .on_action(cx.listener(Self::on_close_dialog))
            .on_action(cx.listener(Self::quit))
            .on_action(cx.listener(Self::close_window))
            .on_modifiers_changed(cx.listener(|this, e: &ModifiersChangedEvent, _, cx| {
                // Holding ⌥ peeks at every concealed value, as in 1Password.
                let alt = e.modifiers.alt && !e.modifiers.platform && !e.modifiers.control;
                if alt != this.alt_held {
                    this.alt_held = alt;
                    cx.notify();
                }
            }))
            .on_key_down(cx.listener(Self::type_to_search))
            .capture_any_mouse_down(cx.listener(|this, _, _, _| this.note_activity()))
            .capture_key_down(cx.listener(|this, _, _, _| this.note_activity()))
            .size_full()
            .relative()
            .flex()
            .flex_row()
            .overflow_hidden()
            .bg(p.detail)
            .text_color(p.text)
            .text_size(px(13.))
            .when(unlocked, |el| {
                el.child(self.render_sidebar(window, cx))
                    .child(self.render_list(window, cx))
                    .child(self.render_detail(window, cx))
                    .children(self.render_dialog(window, cx))
            })
            .when(!unlocked, |el| {
                el.child(self.render_lock_screen(window, cx))
            })
            .children(self.render_about(window, cx))
            .children(self.render_toast(window, cx))
    }
}
