#!/usr/bin/env bash
# Fetch the self-hosted fonts into theme/fonts/. The files are committed, so
# this only needs to run again to change a weight or bump a version.
#
# Source: the @fontsource npm packages, which ship each weight as a Latin-only
# subsetted woff2 (SIL Open Font License 1.1).
set -euo pipefail

cd "$(dirname "$0")/.."
out=theme/fonts
mkdir -p "$out"

inter=5.1.0
mono=5.1.0
cdn=https://cdn.jsdelivr.net/npm

fetch() {
  local url=$1 dest=$2
  curl -fsSL --retry 3 -o "$dest" "$url"
  echo "$dest $(wc -c <"$dest" | tr -d ' ') bytes"
}

for w in 200 300 400 700; do
  fetch "$cdn/@fontsource/inter@$inter/files/inter-latin-$w-normal.woff2" "$out/inter-$w.woff2"
done
for w in 300 400; do
  fetch "$cdn/@fontsource/roboto-mono@$mono/files/roboto-mono-latin-$w-normal.woff2" "$out/roboto-mono-$w.woff2"
done
