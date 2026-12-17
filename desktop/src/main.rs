mod app;
mod dialogs;
mod fuzzy;
mod generator;
mod otp;
mod secret;
mod store;
mod theme;
mod ui;
mod update;

use std::borrow::Cow;

use gpui_kit::assets::icon_assets;
use gpui_kit::component::input;
use gpui_kit::*;

use app::{
    About, CopyOtp, CopyPassword, CopyUsername, DeleteItem, EditItem, FocusSearch, Lock, NewItem,
    OpenWebsite, Passr, Quit, RenameItem, SyncNow, ToggleReveal,
};

// Icons beyond the component library's default set.
icon_assets!(
    ExtraIcons,
    [
        CircleAlert,
        ClipboardCheck,
        Clock,
        Dices,
        FolderInput,
        GitBranch,
        KeyRound,
        Layers,
        Lock,
        LockKeyhole,
        LockOpen,
        Pencil,
        RefreshCw,
        Trash,
        X
    ]
);

struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some(bytes) = ExtraIcons.load(path)? {
            return Ok(Some(bytes));
        }
        gpui_kit::assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = gpui_kit::assets::Assets.list(path)?;
        paths.extend(ExtraIcons.list(path)?);
        paths.sort();
        paths.dedup();
        Ok(paths)
    }
}

fn menus() -> Vec<Menu> {
    vec![
        Menu::new("passr").items([
            MenuItem::action("About passr", About),
            MenuItem::separator(),
            MenuItem::action("Sync Now", SyncNow),
            MenuItem::action("Lock", Lock),
            MenuItem::separator(),
            MenuItem::action("Quit passr", Quit),
        ]),
        Menu::new("Edit").items([
            MenuItem::os_action("Undo", input::Undo, OsAction::Undo),
            MenuItem::os_action("Redo", input::Redo, OsAction::Redo),
            MenuItem::separator(),
            MenuItem::os_action("Cut", input::Cut, OsAction::Cut),
            MenuItem::os_action("Copy", input::Copy, OsAction::Copy),
            MenuItem::os_action("Paste", input::Paste, OsAction::Paste),
            MenuItem::os_action("Select All", input::SelectAll, OsAction::SelectAll),
            MenuItem::separator(),
            MenuItem::action("Find", FocusSearch),
        ]),
        Menu::new("Item").items([
            MenuItem::action("New Item", NewItem),
            MenuItem::action("Edit", EditItem),
            MenuItem::action("Rename or Move…", RenameItem),
            MenuItem::action("Delete…", DeleteItem),
            MenuItem::separator(),
            MenuItem::action("Copy Password", CopyPassword),
            MenuItem::action("Copy Username", CopyUsername),
            MenuItem::action("Copy One-Time Password", CopyOtp),
            MenuItem::action("Open Website", OpenWebsite),
            MenuItem::separator(),
            MenuItem::action("Reveal Password", ToggleReveal),
        ]),
    ]
}

fn main() {
    gpui_kit::application().with_assets(Assets).run(|cx| {
        gpui_kit::init(cx);
        cx.bind_keys(app::key_bindings());
        cx.set_menus(menus());
        cx.on_action(|_: &Quit, cx| cx.quit());
        cx.activate(true);

        let options = WindowOptions {
            window_bounds: Some(WindowBounds::centered(size(px(1160.), px(760.)), cx)),
            window_min_size: Some(size(px(920.), px(540.))),
            titlebar: Some(TitlebarOptions {
                title: Some("passr".into()),
                appears_transparent: true,
                traffic_light_position: Some(point(px(18.), px(19.))),
            }),
            // We draw the title bar and move the window ourselves.
            app_owns_titlebar_drag: true,
            app_id: Some("passr".into()),
            ..Default::default()
        };

        cx.spawn(async move |cx| {
            cx.open_window(options, |window, cx| {
                theme::sync(window, cx);
                let view = cx.new(|cx| Passr::new(window, cx));
                window.on_window_should_close(cx, {
                    let view = view.clone();
                    move |_, cx| {
                        view.update(cx, |view, cx| view.on_quit(cx));
                        cx.quit();
                        true
                    }
                });
                cx.new(|cx| component::Root::new(view, window, cx))
            })
            .expect("failed to open the passr window");
        })
        .detach();
    });
}
