#!/bin/sh
# Проба поиска в браузере: модуль и страница — в target/web. Нужен компонент wasm32-unknown-unknown (docs/browser.md).
# Открыть: python -m http.server 4777 --bind 127.0.0.1 --directory target/web
cd "$(dirname "$0")/.." || exit 1
cargo build --release -p web --lib ${JOBS:+-j $JOBS} --target wasm32-unknown-unknown || exit 1
mkdir -p target/web
cp crates/web/page/* target/wasm32-unknown-unknown/release/web.wasm target/web/
echo "готово: target/web"
