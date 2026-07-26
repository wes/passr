#!/usr/bin/env bash
# Build a throwaway large store, run the benchmark against it, then clean up.
set -euo pipefail

COUNT=${1:-500}
here=$(cd "$(dirname "$0")" && pwd)

ROOT=$(bash "$here/make-large-store.sh" "$COUNT")
cleanup() {
  gpgconf --homedir "$ROOT/gnupg" --kill gpg-agent >/dev/null 2>&1 || true
  rm -rf "$ROOT"
}
trap cleanup EXIT

PASSR_TEST_USE_EXISTING_STORE=1 \
  GNUPGHOME="$ROOT/gnupg" \
  PASSWORD_STORE_DIR="$ROOT/store" \
  bun test ./test/perf.test.tsx --timeout 60000
