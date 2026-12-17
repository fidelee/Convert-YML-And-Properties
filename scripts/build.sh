#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

# Pin the SDK to the IDE release that defines the target WIT interface.
release=0.1.60
sha256=6a6e2834345a1a8c25065730ee26474554e87f5ab76dd4d57f168fb8f20bfd3b
if [[ ! -f .sdk/openidea-plugin/Cargo.toml ]]; then
  mkdir -p .sdk
  work=$(mktemp -d .sdk/download.XXXXXXXX)
  trap 'rm -rf "$work"' EXIT
  curl -fLsS --retry 3 "https://codeload.github.com/l0ng-ai/openidea/tar.gz/refs/tags/v$release" -o "$work/source.tar.gz"
  printf '%s  %s\n' "$sha256" "$work/source.tar.gz" | shasum -a 256 -c -
  tar -xzf "$work/source.tar.gz" -C "$work" "openidea-$release/sdk/rust/openidea-plugin" "openidea-$release/LICENSE"
  cp "$work/openidea-$release/LICENSE" .sdk/LICENSE
  mv "$work/openidea-$release/sdk/rust/openidea-plugin" .sdk/
fi

cargo test --locked
cargo build --release --locked --target wasm32-wasip2
cp target/wasm32-wasip2/release/convert_yml_and_properties.wasm plugin/
mkdir -p dist
name=$(python3 -c 'import tomllib; m=tomllib.load(open("plugin/plugin.toml","rb")); print(m["id"]+"-"+m["version"])')
package="dist/$name.oiplugin"
openidea-plugin pack plugin --out "$package"
openidea-plugin check "$package"
python3 tests/package.py "$package"
