#!/bin/bash
# Builds a signed, notarized target/passr-<version>.dmg, ready to download.
#
#   scripts/package.sh                 sign, package, notarize and staple
#   scripts/package.sh --no-notarize   sign and package, skip Apple
#
# The GitHub release workflow runs this; on a Mac it is the way to check the
# packaging still signs, without cutting a release.
#
#   PASSR_IDENTITY   the Developer ID, e.g.
#                    "Developer ID Application: JOE DESIGNS LLC (ULMVR3KWCR)"
#
# Notarization needs one of:
#   NOTARY_PROFILE   a profile saved with `xcrun notarytool store-credentials`
#                    (on a Mac), or
#   APPLE_ID, APPLE_APP_PASSWORD and APPLE_TEAM_ID
#                    an Apple ID, an app-specific password for it from
#                    account.apple.com, and the team (in CI).
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
notarize=1
[ "${1:-}" = "--no-notarize" ] && notarize=0

if [ -z "${PASSR_IDENTITY:-}" ]; then
	# Deliberately no default: a release signed with the wrong certificate
	# is worse than one that stops here.
	echo "package.sh: PASSR_IDENTITY is not set." >&2
	echo "Pick a \"Developer ID Application\" from: security find-identity -v -p codesigning" >&2
	exit 1
fi

notary_auth=()
if [ "$notarize" = 1 ]; then
	if [ -n "${NOTARY_PROFILE:-}" ]; then
		notary_auth=(--keychain-profile "$NOTARY_PROFILE")
	elif [ -n "${APPLE_ID:-}" ] && [ -n "${APPLE_APP_PASSWORD:-}" ] && [ -n "${APPLE_TEAM_ID:-}" ]; then
		notary_auth=(--apple-id "$APPLE_ID" --password "$APPLE_APP_PASSWORD" --team-id "$APPLE_TEAM_ID")
	else
		echo "package.sh: nothing to notarize with. Set NOTARY_PROFILE, or APPLE_ID," >&2
		echo "APPLE_APP_PASSWORD and APPLE_TEAM_ID; or pass --no-notarize." >&2
		exit 1
	fi
fi

version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/Cargo.toml" | head -1)
app="$root/target/passr.app"
dmg="$root/target/passr-$version.dmg"

PASSR_UNIVERSAL=1 "$root/scripts/bundle.sh"

codesign --verify --deep --strict --verbose=2 "$app"

# The app beside a link to /Applications, so the window that opens is a
# drag-to-install.
staging=$(mktemp -d)
ditto "$app" "$staging/passr.app"
ln -s /Applications "$staging/Applications"
rm -f "$dmg"
hdiutil create -volname "passr $version" -srcfolder "$staging" \
	-ov -format ULFO "$dmg" >/dev/null
rm -rf "$staging"

# The image is signed too: the notarization ticket is stapled to it, and an
# unsigned container cannot carry one. (PASSR_IDENTITY=- signs ad hoc, for a
# dry run of the packaging; there is no timestamp for that.)
timestamp=--timestamp
[ "$PASSR_IDENTITY" != "-" ] || timestamp=--timestamp=none
codesign --force "$timestamp" --sign "$PASSR_IDENTITY" "$dmg"

if [ "$notarize" = 0 ]; then
	echo "packaged $dmg (not notarized)"
	exit 0
fi

echo "Notarizing (usually a few minutes)…"
log="$root/target/notarize.log"
# Judged by the status it prints rather than its exit code, so a rejection
# still gets as far as fetching Apple's reasons below.
xcrun notarytool submit "$dmg" "${notary_auth[@]}" --wait --timeout 30m | tee "$log" || true
if ! grep -q "status: Accepted" "$log"; then
	id=$(grep -m1 -o 'id: [0-9a-f-]*' "$log" | cut -d' ' -f2 || true)
	echo "package.sh: notarization was not accepted." >&2
	[ -z "$id" ] || xcrun notarytool log "$id" "${notary_auth[@]}" >&2
	exit 1
fi

# Stapled, so the app opens on a Mac that is offline: the ticket travels in
# the image instead of being fetched from Apple.
xcrun stapler staple "$dmg"
xcrun stapler validate "$dmg"

echo "packaged $dmg"
