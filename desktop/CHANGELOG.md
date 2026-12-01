# Changelog

passr for Mac. Each `## <version>` section becomes that release's notes on
GitHub.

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
