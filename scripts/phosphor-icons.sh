#!/usr/bin/env bash
set -euo pipefail

version=2.1.1
assets=$(cd "$(dirname "$0")/../crates/app/assets" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

curl -fsSL "https://registry.npmjs.org/@phosphor-icons/core/-/core-$version.tgz" -o "$work/core.tgz"
tar -xzf "$work/core.tgz" -C "$work"

cp "$work/package/LICENSE" "$assets/phosphor-LICENSE.txt"
cd "$work/package/assets/duotone"
for file in *-duotone.svg; do
  printf '%s\t' "${file%-duotone.svg}"
  sed -E 's/^<svg [^>]*>//; s/<\/svg>$//' "$file"
  printf '\n'
done | sed '/^$/d' > "$assets/phosphor-duotone.tsv"
