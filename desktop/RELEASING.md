# Releasing passr for Mac

Releases are built by GitHub Actions (`.github/workflows/desktop.yml`) when a
`desktop-v<version>` tag is pushed. The workflow builds arm64 and x86_64,
`lipo`s them into one binary, signs the app and the disk image with the
Developer ID, has Apple notarize it, staples the ticket, checks it with
`spctl` the way a downloader's Mac will, and publishes the release.

## Cutting a release

1. Set the version in `desktop/Cargo.toml` and run `cargo check` so
   `Cargo.lock` follows.
2. Write a `## <version>` section in `desktop/CHANGELOG.md`; it becomes the
   release notes.
3. Commit, then tag and push:

   ```sh
   git commit -am "passr for Mac 0.2.0"
   git tag desktop-v0.2.0
   git push origin master desktop-v0.2.0
   ```

The tag has to match `Cargo.toml`, or the workflow stops before building.
The run takes about twenty minutes, most of it compiling twice and waiting on
Apple.

The disk image is attached twice: as `passr-<version>.dmg`, and as
`passr.dmg`, a name that never changes, so this link is always the newest
build:

```
https://github.com/wes/passr/releases/latest/download/passr.dmg
```

That link follows GitHub's "latest" release, which every desktop release
claims. If this repository ever publishes a release of something else, mark
it as not-latest, or the link breaks.

**Run workflow** on the Desktop workflow's page builds, signs and notarizes
without publishing, and attaches the disk image to the run. Use it to check
the signing secrets before tagging.

## Secrets, once

Releases are signed by JOE DESIGNS LLC (team `ULMVR3KWCR`), pinned in the
workflow so no other certificate can sign one. Its Developer ID certificate
runs until 20 December 2027: renew it before then and update the first two
secrets. The Apple ID has to be a member of that team to notarize.

Four repository secrets (Settings → Secrets and variables → Actions):

| Secret | What |
| --- | --- |
| `MACOS_CERTIFICATE` | the "Developer ID Application: JOE DESIGNS LLC (ULMVR3KWCR)" certificate and its private key, as a base64 `.p12` |
| `MACOS_CERTIFICATE_PASSWORD` | the password the `.p12` was exported with |
| `APPLE_ID` | the Apple ID that notarizes |
| `APPLE_APP_PASSWORD` | an app-specific password for it, from [account.apple.com](https://account.apple.com) → Sign-In and Security → App-Specific Passwords |

To export the certificate: in Keychain Access, under **My Certificates**,
right-click "Developer ID Application: JOE DESIGNS LLC (ULMVR3KWCR)", choose
**Export**, and save it as a `.p12` with a password. Keychain Access names it
`Certificates.p12`; with it on the Desktop:

```sh
p12=~/Desktop/Certificates.p12
test -s "$p12" && base64 -i "$p12" | gh secret set MACOS_CERTIFICATE --repo wes/passr
gh secret set MACOS_CERTIFICATE_PASSWORD --repo wes/passr
gh secret set APPLE_ID --repo wes/passr
gh secret set APPLE_APP_PASSWORD --repo wes/passr
rm "$p12"
```

The `test -s` matters: if the file isn't where the command looks, `base64`
fails, the pipe is empty, and `gh` saves an empty secret without complaint.
The release job then stops at "MACOS_CERTIFICATE … not set".

(`gh secret set` without a value asks for it, so it never lands in your
shell history.)

## On a Mac, without GitHub

```sh
PASSR_IDENTITY="Developer ID Application: JOE DESIGNS LLC (ULMVR3KWCR)" \
NOTARY_PROFILE=passr \
    scripts/package.sh
```

builds the same signed, notarized `target/passr-<version>.dmg` locally, given
a notarization profile saved once with
`xcrun notarytool store-credentials passr --apple-id <you> --team-id ULMVR3KWCR`.
`--no-notarize` stops before Apple, and `PASSR_IDENTITY=-` signs ad hoc, for a
dry run of the packaging with no certificate at all.

`scripts/bundle.sh` on its own is the everyday build: this Mac's architecture,
ad-hoc signed.

## The icon

`bundle/icon-1024.png` is drawn by `scripts/make-icon.swift`: passr's white key
on its blue tile, the same mark as on joedesigns.com/passr. Edit the script and
run `swift scripts/make-icon.swift bundle/icon-1024.png` to change it.
