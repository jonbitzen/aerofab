#!/usr/bin/env bash
# Builds the plugin and packages it for SolidCraft:
#   dist/aerofab/      the package folder (plugin.json + aerofab.wasm), for `plugin check`/`test`
#   dist/aerofab.zip   the archive Preferences > Plugins > Install plugin... takes
# Needs the wasm32-unknown-unknown Rust target, wasm-tools and zip (all in the devcontainer).
set -euo pipefail
cd "$(dirname "$0")/.."

cargo build --release --target wasm32-unknown-unknown
rm -rf dist && mkdir -p dist/aerofab
wasm-tools component new target/wasm32-unknown-unknown/release/aerofab.wasm \
    -o dist/aerofab/aerofab.wasm
cp plugin/plugin.json dist/aerofab/
if [ -d plugin/tests ]; then cp -r plugin/tests dist/aerofab/; fi
(cd dist && zip -qr aerofab.zip aerofab -x 'aerofab/tests/*')
ls -l dist/aerofab dist/aerofab.zip
