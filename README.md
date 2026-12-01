# passr

A terminal UI for [`pass`](https://www.passwordstore.org/), the standard unix password manager. Built with TypeScript, [OpenTUI](https://github.com/anomalyco/opentui) and React, running on [Bun](https://bun.sh).

passr is a front end and nothing more. It stores nothing, caches nothing on disk, and implements no cryptography. Every read and every write shells out to `pass`, so your store stays exactly as `pass`, `git`, and every other pass client expect it.

Want it in the browser too? See **[passr for Chrome](https://github.com/wes/passr-chrome)**, the companion extension that fills logins from the same store.

Prefer a window to a terminal? **[passr for Mac](desktop/)** is a native app over the same store, built with Rust and GPUI. [Download it](https://github.com/wes/passr/releases/latest/download/passr.dmg).

## Features

- **Fast fuzzy search** across the whole store, grouped by folder.
- **Structured detail view.** The password, `key: value` fields and free-form notes are shown separately, with secrets (`otp`, `token`, `pin`, `api_key`, …) masked until you reveal them.
- **Copy any field.** The password is copied with `pass show -c`, so pass's own clipboard wipe applies (45 seconds by default). Other fields are copied directly and wiped after 45 seconds, unless you've copied something else in the meantime.
- **Create, edit, rename and delete** entries, with an inline password generator (length 8–128, with or without symbols).
- **Works with your pinentry.** If gpg-agent already has your passphrase, nothing prompts. If it doesn't, passr hands the terminal to pinentry and takes it back afterwards.
- **Lock** with `ctrl+l` to forget every decrypted secret held in memory.
- **Git-aware.** If your store is a git repo, pass commits every change the way it always does.

## Requirements

- macOS or Linux
- [`pass`](https://www.passwordstore.org/) with an initialised store (`pass init <gpg-id>`)
- `gpg` and a working pinentry
- For copying on Linux: `wl-clipboard` (Wayland) or `xclip` (X11)
- [Bun](https://bun.sh) 1.3+. The npm package brings its own copy if you don't have one.

```sh
brew install pass               # macOS
sudo apt install pass xclip     # Debian/Ubuntu
```

## Install

### From npm

```sh
npm install -g passr-tui
passr
```

The `passr` command is a small Node launcher. It runs the app with the Bun on your `PATH` if there is one, or with the copy npm installed alongside passr if not. To use a specific Bun, set `PASSR_BUN=/path/to/bun`.

### From source

```sh
git clone https://github.com/wes/passr.git
cd passr
bun install
bun run build     # writes dist/passr.js
npm install -g .  # puts `passr` on your PATH (symlinked to this checkout)
passr
```

To run it straight from the source without installing:

```sh
bun run start     # or: bun run dev, which hot-reloads
```

After pulling changes, run `bun run build` again. To remove it, run `npm uninstall -g passr-tui`.

## Usage

```sh
passr             # opens the store at ~/.password-store
passr --help
```

passr reads `PASSWORD_STORE_DIR` the way `pass` does, so to point it at another store:

```sh
PASSWORD_STORE_DIR=~/work-store passr
```

Other `pass` environment variables, such as `PASSWORD_STORE_GPG_OPTS` and `PASSWORD_STORE_CLIP_TIME`, are passed through unchanged.

### Keys

Press `?` inside the app to see these.

| Key | Action |
| --- | --- |
| `↑` `↓` / `j` `k` | move selection |
| `g` / `G` | jump to top / bottom |
| `pgup` `pgdn` | page up / down |
| `/` | search (`↑` `↓` or `ctrl+p` `ctrl+n` to move while typing) |
| `esc` | clear search / close dialog |
| `enter` | reveal password |
| `space` | toggle reveal |
| `tab` / `shift+tab` | move between fields |
| `c` | copy the selected field |
| `n` | new entry |
| `e` | edit entry |
| `r` | rename / move entry |
| `d` | delete entry |
| `ctrl+l` | lock (forget decrypted secrets) |
| `?` | help |
| `q` / `ctrl+c` | quit |

### Entry format

passr follows the usual pass conventions:

```
correct-horse-battery-staple
username: wes@example.com
url: https://example.com
otpauth://totp/Example:wes?secret=JBSWY3DPEHPK3PXP&issuer=Example

Anything that isn't a key: value line is shown as notes.
```

- **Line 1** is the password.
- **`key: value` lines** become fields you can tab to and copy.
- **Everything else** is shown as notes.

## GPG passphrase

When your key is locked, passr first asks gpg without a prompt. If gpg needs your passphrase, passr suspends its screen, lets pinentry ask for it, and redraws once you're done. The decrypted text always comes back over a pipe and is never printed to the terminal.

If no prompt appears, gpg probably doesn't know which terminal to use. passr sets `GPG_TTY` itself when it can, but a GUI pinentry is the most reliable option on macOS:

```sh
brew install pinentry-mac
echo "pinentry-program $(brew --prefix)/bin/pinentry-mac" >> ~/.gnupg/gpg-agent.conf
gpgconf --kill gpg-agent
```

## Development

```sh
bun install
bun run dev         # run with hot reload
bun test            # run the test suite
bun run typecheck
bun run bench       # benchmark against a generated 500-entry store
```

The tests never touch your real store or gpg-agent. `test/setup.ts` creates a throwaway GPG home and password store (with a passphrase-less key) before the suite runs, and removes them afterwards. You need `pass` and `gpg` installed to run the tests.

### Layout

```
bin/passr.mjs       Node launcher that finds a Bun and runs dist/passr.js
src/index.tsx       entry point: preflight checks, renderer setup
src/app.tsx         top-level state and keyboard handling
src/pass.ts         the only code that talks to `pass`
src/clipboard.ts    copy and auto-wipe for non-password fields
src/fuzzy.ts        search ranking
src/components/     list, detail pane, dialogs
test/               bun:test suites and a render harness
```

## Contributing

Issues and pull requests are welcome. Please keep passr a thin front end: anything that touches the store should go through `pass` in `src/pass.ts`. Run `bun test` and `bun run typecheck` before opening a PR.

## Related

- [passr for Chrome](https://github.com/wes/passr-chrome): fill and copy from your pass store in Chromium browsers.
- [pass](https://www.passwordstore.org/): the password manager itself.

## License

[MIT](LICENSE)
