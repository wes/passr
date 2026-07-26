#!/usr/bin/env bash
# Builds a throwaway 500-entry password store for benchmarking, and prints its
# root directory. The key has an empty passphrase so nothing prompts.
#
#   ROOT=$(bash scripts/make-large-store.sh)
#   PASSR_TEST_USE_EXISTING_STORE=1 \
#     GNUPGHOME=$ROOT/gnupg PASSWORD_STORE_DIR=$ROOT/store \
#     bun test ./test/perf.test.tsx
#
# Remove it afterwards with: rm -rf "$ROOT"
set -euo pipefail

COUNT=${1:-500}
ROOT=$(mktemp -d "${TMPDIR:-/tmp}/passr-large-XXXXXX")
export GNUPGHOME="$ROOT/gnupg"
export PASSWORD_STORE_DIR="$ROOT/store"
mkdir -p "$GNUPGHOME"
chmod 700 "$GNUPGHOME"

gpg --batch --yes --passphrase '' \
  --quick-generate-key 'passr-bench' default default never >/dev/null 2>&1
pass init passr-bench >/dev/null

folders=(aws github google apple banking work personal servers domains clients)
for i in $(seq 1 "$COUNT"); do
  folder=${folders[$((i % ${#folders[@]}))]}
  printf 'pw-%s\nusername: user%s\n' "$i" "$i" |
    pass insert -m -f "$folder/entry-$i" >/dev/null 2>&1
done

echo "$ROOT"
