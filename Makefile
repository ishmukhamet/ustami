.PHONY: help fmt test eval doctor check run-polish clean-state

help:
	@printf '%s\n' \
	  'make fmt        - check Rust formatting' \
	  'make test       - run unit and integration tests' \
	  'make eval       - run deterministic polish harness' \
	  'make doctor     - inspect local runtime prerequisites' \
	  'make check      - fmt + clippy if available + tests + eval + doctor' \
	  'make run-polish - sample local command' \
	  'make clean-state- remove local scratch state'

fmt:
	cargo fmt --check

test:
	cargo test

eval:
	cargo run --quiet -- eval --cases harness/cases/polish_ru_it.jsonl

doctor:
	cargo run --quiet -- doctor

check:
	cargo fmt --check
	@if cargo clippy --version >/dev/null 2>&1; then cargo clippy --all-targets -- -D warnings; else echo 'cargo clippy not available; skipping'; fi
	cargo test
	cargo run --quiet -- eval --cases harness/cases/polish_ru_it.jsonl
	cargo run --quiet -- eval --cases harness/cases/guardrails.jsonl
	cargo run --quiet -- doctor

run-polish:
	cargo run --quiet -- polish --profile coding --text 'ну короче попроси кодекс посмотреть почему падает терраформ план в гитхаб экшенс'

clean-state:
	rm -rf .ustami-state
