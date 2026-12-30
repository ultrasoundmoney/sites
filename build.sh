#!/usr/bin/env bash
# Build every site into dist/. CI runs `git submodule update --init --remote`
# first so the docs go out from the latest main of each docs repo.
set -euo pipefail
cd "$(dirname "$0")"

cargo build --release --quiet --manifest-path gen/Cargo.toml
gen=gen/target/release/gen

rm -rf dist

"$gen" cover --out dist/index --origin https://index.ultrasound.money
"$gen" docs --content content/builder --out dist/builder --site builder --origin https://builder-docs.ultrasound.money
"$gen" docs --content content/relay --out dist/relay --site relay --origin https://relay-docs.ultrasound.money
"$gen" docs --content content/ofa --out dist/ofa --site OFA --origin https://ofa-docs.ultrasound.money

for site in index builder relay ofa; do
  cp deploy/_headers "dist/$site/_headers"
done
