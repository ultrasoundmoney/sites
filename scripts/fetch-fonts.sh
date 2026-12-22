#!/usr/bin/env bash
# Fetch the self-hosted fonts into theme/fonts/. The files are committed, so
# this only needs to run again to change a weight or bump a version.
#
# Source: the @fontsource npm packages, which ship Latin-only subsetted woff2
# files (SIL Open Font License 1.1). Inter and JetBrains Mono are variable
# fonts: one file covers every weight.
set -euo pipefail

cd "$(dirname "$0")/.."
out=theme/fonts
mkdir -p "$out"

inter=5.3.2
jetbrains=5.3.1
mono=5.1.0
cdn=https://cdn.jsdelivr.net/npm

fetch() {
  local url=$1 dest=$2
  curl -fsSL --retry 3 -o "$dest" "$url"
  echo "$dest $(wc -c <"$dest" | tr -d ' ') bytes"
}

fetch "$cdn/@fontsource-variable/inter@$inter/files/inter-latin-wght-normal.woff2" "$out/inter-var.woff2"
fetch "$cdn/@fontsource-variable/jetbrains-mono@$jetbrains/files/jetbrains-mono-latin-wght-normal.woff2" "$out/jetbrains-mono-var.woff2"
fetch "$cdn/@fontsource/roboto-mono@$mono/files/roboto-mono-latin-400-normal.woff2" "$out/roboto-mono-400.woff2"
