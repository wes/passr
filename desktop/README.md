# passr for desktop

A native app for [`pass`](https://www.passwordstore.org/), built with Rust and [GPUI](https://gpui.rs) (through [GPUI Kit](https://gpui-kit.com)). Same idea as the terminal UI one directory up: a front end and nothing more. Every read and write goes through `pass`, so your store stays exactly as `pass`, `git` and every other pass client expect it.

macOS today. GPUI also runs on Linux and Windows; see [Other platforms](#other-platforms).

**[Download passr for Mac](https://github.com/wes/passr/releases/latest/download/passr.dmg)**: signed and notarized, for Apple silicon and Intel, macOS 12 or later. Open the disk image and drag passr to Applications.

## Features

- **Three panes, 1Password-style.** Folders and smart lists on the left, items in the middle, the decrypted item on the right.
- **Type anywhere to search.** Fuzzy matching across the whole path, with the matched letters highlighted. `↑` `↓` move through results without leaving the field, and `↩` copies the password.
- **A real detail view.** Username, password, one-time password and website in one card; other `key: value` fields below; free-form notes last. Secrets (`pin`, `token`, `api_key`, `recovery`, …) stay masked until you reveal them.
- **Live one-time passwords.** `otpauth://` lines (as pass-otp writes them) and `otp:`/`totp:` fields show the current code with a countdown ring. SHA-1, SHA-256 and SHA-512; any period and digit count.
- **Revealed passwords are colour-coded.** Digits and symbols are tinted so `0`/`O` and `l`/`1` can be told apart. Hold `⌥` to peek at everything concealed.
- **Copy anything.** Click a field, or use the shortcuts below. The clipboard is wiped after `PASSWORD_STORE_CLIP_TIME` seconds (45 by default) if it still holds what passr put there, and the sidebar counts down until it does.
- **Create, edit, rename, move and delete.** New items get a password generator (length, numbers, symbols). Editing opens the raw entry, so nothing is reformatted behind your back. The detail view's `folder/name` title renames in place: click it, type the new path, press enter.
- **Unlock with your passphrase.** The lock screen asks for your GPG key's passphrase and hands it straight to gpg; gpg-agent checks it and caches it as usual. If the agent already has it, passr opens without asking. If the agent's cache runs out while you're working, passr locks and asks again rather than failing.
- **A lock that locks.** `⌘L` forgets every decrypted secret *and* tells gpg-agent to forget your passphrase, so unlocking really asks for it again. passr also locks itself after 10 idle minutes.
- **Picks up outside changes.** The list reloads whenever the window comes forward, so a `git pull` or a `pass insert` in a terminal shows up.
- **Git sync, when your store is a repo.** The sidebar shows where you stand against the remote — a check when in step, ↑ and ↓ counts when commits are waiting — and **Sync** (`⇧⌘S`) pulls with rebase and pushes, exactly as `pass git pull --rebase` and `pass git push` would. The counts refresh with a quiet `git fetch` when the window comes forward.
- **Changes sync themselves.** A moment after you add, edit, rename or delete an item, the commit pass just made goes up automatically (a burst of edits goes as one sync). It stays quiet unless the sync also pulled something down or failed. Set `PASSR_AUTO_SYNC=0` to keep syncing manual.
- **Knows when it's out of date.** The sidebar footer shows the running version, and once a day passr asks GitHub (via the `releases/latest` redirect — no API, nothing sent) whether there's a newer release; if so, an **Update now** button downloads the disk image. Set `PASSR_UPDATE_CHECK=0` to never check.
- Light and dark appearances that follow the system, and animations that respect Reduce Motion.

## Requirements

- macOS 12 or later
- [`pass`](https://www.passwordstore.org/) with an initialised store (`pass init <gpg-id>`)
- `gpg` 2.1 or later. No pinentry setup is needed: passr asks for the passphrase itself and passes it to gpg in loopback mode (`--pinentry-mode loopback`), which gpg-agent allows unless `no-allow-loopback-pinentry` is in your `gpg-agent.conf`.

- To build: a recent stable Rust and Xcode's command line tools.

passr looks for `pass` and `gpg` in the usual Homebrew, MacPorts and Nix locations as well as `PATH`, because an app opened from Finder doesn't inherit your shell's `PATH`.

## Build and run

```sh
cd desktop
cargo run --release
```

To make a proper app you can keep in `/Applications`:

```sh
scripts/bundle.sh --open   # builds target/passr.app, ad-hoc signed, and opens it
```

`PASSR_IDENTITY` signs with a real identity instead, and `PASSR_UNIVERSAL=1` builds for both Apple Silicon and Intel. Releases are built, notarized and published by GitHub Actions; see [RELEASING.md](RELEASING.md).

## Keys

| Key | Action |
| --- | --- |
| type anything, `⌘F`, `⌘K` | search |
| `↑` `↓`, `⌘↑` `⌘↓` | move through the list |
| `↩` | copy the password (in a dialog: confirm) |
| `⇧⌘C` | copy password |
| `⌥⌘C` | copy username |
| `⌃⌘C` | copy one-time password |
| `⌘Y` | reveal or conceal secrets |
| hold `⌥` | peek at every concealed value |
| `⇧⌘O` | open the website |
| `⌘N` | new item |
| `⌘E` | edit item |
| `⌘R` | rename or move item |
| `⌘⌫` | delete item (or clear the search, if it has text) |
| `⌘L` | lock |
| `esc` | clear search, close a dialog, conceal |
| `⌘↩`, `⌘S` | save a dialog |

## Settings

There are no preferences; the environment covers it.

| Variable | Effect |
| --- | --- |
| `PASSWORD_STORE_DIR` | the store to open, as with `pass` |
| `PASSWORD_STORE_CLIP_TIME` | seconds before a copied value is wiped (default 45) |
| `PASSWORD_STORE_GPG_OPTS` and the rest | passed through to `pass` unchanged |
| `PASSR_AUTO_LOCK_MINUTES` | idle minutes before locking (default 10; `0` turns it off) |
| `PASSR_THEME` | `light` or `dark` to ignore the system appearance |

## How it relates to pass

passr still never writes into the store itself and never touches your keys: decrypting, inserting, moving and deleting are all `pass show`, `pass insert -m`, `pass mv` and `pass rm`. The passphrase you type on the lock screen goes to `pass show` on a pipe (`--passphrase-fd 0`), is wiped from passr's memory straight after, and is never written anywhere. Two things happen in-process, on text `pass` has already decrypted: one-time codes are computed from the `otpauth://` secret (HMAC, per RFC 6238), and the generator draws new passwords from the operating system's random source using the same character set as `pass generate`.

Decrypted entries live only in memory, only while unlocked, and are dropped on lock and quit.

## Other platforms

GPUI supports Linux (Wayland and X11) and Windows, and nothing in passr's own code is Mac-only except the shortcuts, which use `⌘`. Bringing it to Linux mostly means adding `ctrl` bindings next to the `cmd` ones in `src/app.rs`. Windows has no native `pass`, so it would need WSL or a pass-compatible port.

## Layout

```
src/main.rs        app setup: icons, menus, the window
src/app.rs         the root view: state, actions, keybindings, lock, clipboard
src/dialogs.rs     new / edit / rename / delete
src/ui/            one file per region: sidebar, list, detail, lock, toast, widgets
src/store.rs       the only code that runs `pass`
src/secret.rs      splitting a decrypted entry into password, fields and notes
src/otp.rs         TOTP codes
src/generator.rs   the password generator
src/fuzzy.rs       search ranking (a port of the TUI's)
src/theme.rs       colours for light and dark
```

```sh
cargo test     # parser, TOTP vectors, generator, search, store walking
```
