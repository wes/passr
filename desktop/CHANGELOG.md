# Changelog

passr for Mac. Each `## <version>` section becomes that release's notes on
GitHub.

## 0.4.0

- The sidebar footer now shows the running version, and — after a quiet daily check of GitHub's latest release — an **Update now** button when a newer passr is out, which downloads the new disk image. Set `PASSR_UPDATE_CHECK=0` to never ask GitHub.

## 0.3.0

- Rename in place: the detail view's title is now the item's `folder/name` on one line — click it, type a new path, and enter renames or moves the entry through `pass mv`. Escape or clicking away cancels. The input matches the title's size and position exactly, so it reads as editing the text where it sits.
- Selecting an item no longer flashes: the loading skeleton is gone, the title lands in its final position immediately, and the card appears once, fully formed — no double render, no layout shift.
- An About panel (passr menu → About passr) with the version and a link to joedesigns.com.
- The avatar tiles are gone from the detail view too.

## 0.2.0

- Git sync in the sidebar: when the store is a git repo, the footer shows where you stand against the remote (a check when in step, ↑/↓ counts when commits are waiting to push or pull), refreshed with a background fetch when the window comes forward. **Sync** — the sidebar row, the passr menu, or `⇧⌘S` — pulls with rebase and pushes, then reports what moved.
- Changes sync themselves: a moment after an item is added, edited, renamed or deleted, the commit pass made goes up automatically, quietly unless something was pulled down or went wrong. `PASSR_AUTO_SYNC=0` turns this off.
- A denser item list: one `folder/name` line per item — the folder muted, the name bold, no more avatar tiles — sorted by that full path, so the list reads top to bottom the way it's written.
- A quieter sidebar: the smart lists and folders lost their icons, and folder names are slightly muted under the lists above them.

## 0.1.0

The first release: a native Mac app for [`pass`](https://www.passwordstore.org/).

- Your store in three panes: folders and Recently Modified, a fuzzy-searched list, and the decrypted item.
- Type anywhere to search; `↩` copies the password, `⇧⌘C` `⌥⌘C` `⌃⌘C` copy the password, username and one-time code.
- Live one-time passwords from `otpauth://` lines and `totp:` fields, with a countdown ring.
- Revealed passwords colour their digits and symbols; hold `⌥` to peek at everything concealed.
- The clipboard is wiped after `PASSWORD_STORE_CLIP_TIME` seconds (45 by default), with a countdown in the sidebar.
- New items with a password generator; raw editing; rename, move and delete — every change through `pass`.
- Unlock with your GPG passphrase on the lock screen; no pinentry setup needed. `⌘L` locks and makes gpg-agent forget it; passr also locks after 10 idle minutes.
- Light and dark, following the system.
