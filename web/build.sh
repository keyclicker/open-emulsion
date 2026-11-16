#!/bin/sh
# Build the page into web/dist: the wasm module, its JS bindings and
# the static files. Given a directory, copy the build there too.
#
#   web/build.sh [deploy-dir]
#
# Needs a Rust toolchain with the wasm32-unknown-unknown target, and
# wasm-bindgen's CLI at exactly the version Cargo.lock pins: the one
# on PATH if it matches, else the one in nixpkgs.
#
#   CARGO=    the cargo to build with; a distro's may be `cargo-1.97`
#   WASM_LD=  the linker, for toolchains without rust-lld: `wasm-ld-22`
set -eu
cd "$(dirname "$0")/.."

TARGET=wasm32-unknown-unknown

# ---------------------------------------------------------------------
# The wasm module
# ---------------------------------------------------------------------

if [ -n "${WASM_LD:-}" ]; then
    export CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_LINKER="$WASM_LD"
fi

"${CARGO:-cargo}" build --release --target "$TARGET" -p emulsion-web

# ---------------------------------------------------------------------
# Its JS bindings
# ---------------------------------------------------------------------

# Version of the wasm-bindgen crate: the CLI must be the same
pinned=$(awk '
    $0 == "name = \"wasm-bindgen\"" { getline; gsub(/[^0-9.]/, ""); print }
' Cargo.lock)

# Run the wasm-bindgen CLI of the pinned version.
wasm_bindgen() {
    if [ "$(wasm-bindgen --version 2>/dev/null)" = "wasm-bindgen $pinned" ]
    then
        wasm-bindgen "$@"
    elif command -v nix >/dev/null; then
        attr="wasm-bindgen-cli_$(echo "$pinned" | tr . _)"
        nix shell "nixpkgs#$attr" -c wasm-bindgen "$@"
    else
        echo "wasm-bindgen $pinned is not on PATH. Install it:" >&2
        echo "  cargo install wasm-bindgen-cli --version $pinned" >&2
        exit 1
    fi
}

rm -rf web/dist
wasm_bindgen --target web --no-typescript --out-dir web/dist/pkg \
    "${CARGO_TARGET_DIR:-target}/$TARGET/release/emulsion_web.wasm"

# ---------------------------------------------------------------------
# The page
# ---------------------------------------------------------------------

cp web/index.html web/style.css web/*.js web/*.svg web/*.png \
    web/manifest.json web/dist/

wasm=web/dist/pkg/emulsion_web_bg.wasm
echo "built web/dist ($(($(wc -c < "$wasm") / 1024)) KiB of wasm)"

if [ $# -gt 0 ]; then
    mkdir -p "$1"
    cp -R web/dist/. "$1"
    echo "deployed to $1"
fi
