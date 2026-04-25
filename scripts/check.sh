#!/usr/bin/env sh
set -eu

cargo fmt --check
if cargo clippy --version >/dev/null 2>&1; then
  cargo clippy --all-targets -- -D warnings
else
  echo 'cargo clippy not available; skipping'
fi
cargo test
cargo run --quiet -- eval --cases harness/cases/polish_ru_it.jsonl
cargo run --quiet -- eval --cases harness/cases/guardrails.jsonl
cargo run --quiet -- doctor
