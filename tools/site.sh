#!/bin/sh
# The site without a server (docs/site.md): builds the module and puts the whole site in target/site.
# Wrangler runs this before every deploy (wrangler.jsonc). Needs Node; installs Rust if there is none, as in Cloudflare's builds.
# View it: npx wrangler dev
set -e
cd "$(dirname "$0")/.."
if ! command -v cargo >/dev/null; then
  [ -x "$HOME/.cargo/bin/cargo" ] || curl -sSf --retry 3 https://static.rust-lang.org/rustup/rustup-init.sh | sh -s -- -y --profile minimal
  PATH="$HOME/.cargo/bin:$PATH"
fi
if command -v rustup >/dev/null; then rustup target add wasm32-unknown-unknown; fi
cargo build --release -p web --lib --target wasm32-unknown-unknown
node tools/site.mjs
