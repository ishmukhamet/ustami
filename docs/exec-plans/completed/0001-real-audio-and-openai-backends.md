# ExecPlan: real audio and OpenAI ASR bring-up

## Purpose

Deliver the first real dictation flow:

```bash
ustami once --seconds 10 --profile coding --copy
```

The command records audio on macOS/Linux, sends it to OpenAI ASR, polishes the raw transcript with the existing rules backend, logs raw/final text, and copies the final text when requested.

`once` is a bring-up and debugging command, not the final daily-driver UX. It exists to validate the real end-to-end path before `toggle` mode lands.

## Context

Read first:

- `AGENTS.md`
- `ARCHITECTURE.md`
- `.agent/PLANS.md`
- `docs/product-specs/mvp-cli.md`
- `docs/design-docs/pipeline-contract.md`
- `docs/design-docs/config-contract.md`
- `docs/design-docs/openai-integration.md`
- `docs/design-docs/storage-contract.md`
- `docs/SECURITY.md`
- `docs/RELIABILITY.md`

Existing seams:

- `src/asr/`
- `src/audio/`
- `src/pipeline.rs`
- `src/clipboard/`
- `src/logstore.rs`

## Non-goals

- No toggle mode in this plan.
- No TUI.
- No local Whisper backend.
- No auto-send.
- No Enter simulation.
- No streaming transcription.
- No OpenAI polish backend in this plan.

## Milestones

### Milestone 1: CLI shape and runtime config

Add:

```bash
ustami once --seconds <N> --profile <profile> [--copy|--no-copy] [--paste]
```

Acceptance:

- command validates seconds;
- config values may come from env or `config.json` with the precedence defined in `docs/design-docs/config-contract.md`;
- `once` has an explicit per-invocation `--no-copy` escape hatch when copy is enabled by config or environment defaults;
- tests cover CLI/env/config precedence;
- tests cover missing default config, malformed config, and invalid explicit `USTAMI_CONFIG_PATH`;
- malformed config and invalid explicit config override fail before recorder or network calls;
- command returns clear errors for missing recorder backend;
- `make check` passes.

Implementation notes for validation:

- add unit tests for config precedence and config parsing failures;
- add CLI or integration tests proving malformed config and invalid explicit `USTAMI_CONFIG_PATH` fail before recorder and ASR code runs.

### Milestone 2: external recorder backend

Implement external command recording:

- macOS: prefer `sox` or `ffmpeg`; optionally `afrecord` if available;
- Linux: prefer `pw-record`, `arecord`, `parec`, `sox`, or `ffmpeg` depending on availability.

Acceptance:

- `doctor` reports available recorder command;
- recorder writes a file under state dir;
- recorded audio is cleaned up after successful processing in this plan;
- failure does not call ASR or paste.

### Milestone 3: OpenAI ASR backend

Implement an OpenAI transcription backend behind the ASR seam.

Acceptance:

- `OPENAI_API_KEY` is read from environment or config file, with env taking precedence;
- API key is never logged;
- network tests are opt-in;
- network tests can use a short fixture and `gpt-4o-mini-transcribe` or another cheapest acceptable ASR model;
- deterministic tests still use fake ASR;
- errors are recorded without paste.

### Milestone 4: end-to-end manual path

Run:

```bash
ustami once --seconds 10 --profile coding --copy
```

Acceptance:

- raw transcript and final text appear in JSONL;
- final text is copied when clipboard backend is available;
- command never presses Enter;
- stdout includes session ID and final text.

## Validation

Always run:

```bash
make check
```

Opt-in network/audio validation:

```bash
USTAMI_ENABLE_NETWORK_TESTS=1 \
  USTAMI_OPENAI_TEST_AUDIO=/path/to/short-fixture.wav \
  cargo test openai -- --ignored
ustami once --seconds 5 --profile coding --copy
```

## Progress

- 2026-04-20: Initial plan created with scaffold. No implementation started.
- 2026-04-20: Rescoped to `once` plus external recorder, config file support, and OpenAI ASR. OpenAI polish moved to a later plan.
- 2026-04-20: Baseline validation run. `cargo fmt --check` could not run because `cargo fmt` is unavailable in the environment; ran `cargo test`, both harness evals, and `doctor` instead.
- 2026-04-20: Started implementation of milestone 1 and milestone 2 plumbing: added runtime config loading, `once` CLI parsing, recorder command selection, dry-run recorder support, OpenAI ASR client scaffolding, and offline/integration coverage for config precedence and `once` failure paths.
- 2026-04-20: Installed `rustfmt` and `clippy` via `dnf`, then ran `make check` successfully.
- 2026-04-20: Manual smoke passed for the real recorder path using `USTAMI_FAKE_ASR_TEXT` and a 1-second recording; session log was written and temporary audio was cleaned up.
- 2026-04-20: Fixed flag-order safety around `--paste`/`--no-copy`, recorder cleanup on failure, safer `parec` execution, and added the documented ASR prompt to OpenAI requests.
- 2026-04-20: Final read-only review found no code issues after fixes. Remaining gaps are limited to real network validation and platform-specific recorder behavior that cannot be fully exercised in this environment.
- 2026-04-20: OpenAI network validation passed using a short locally generated audio fixture. The ignored network test now accepts the API key from `config.json` as well as `OPENAI_API_KEY`.

## Decision log

- Use external recorder first. Rationale: lower implementation risk and easier macOS/Linux support in MVP.
- Keep `once` as a timed bring-up path before `toggle`. Rationale: easier debugging of recorder, ASR, and logging without state-file complexity.
- Keep deterministic harness offline. Rationale: stable agent feedback loop.
- Keep rules polish in this plan and move OpenAI polish later. Rationale: smaller vertical slice and faster path to real end-to-end validation.
- Allow `config.json` to store local secrets and defaults. Rationale: acceptable tradeoff for a personal CLI and simpler daily use.
- Keep audio retention out of the initial config and runtime path. Rationale: avoid persisting sensitive audio before retention and cleanup behavior is designed.
- Prefer blocking HTTP plus `serde`/`serde_json`. Rationale: less implementation overhead than a custom HTTP or config parser.
- Add real backends behind seams. Rationale: preserve unit-test determinism.

## Risks

- Recorder commands differ by platform. Mitigation: detect in `doctor`, fail clearly.
- Config paths and permissions differ by platform. Mitigation: centralize lookup in `config` and create new files with restrictive permissions.
- OpenAI requests may fail or time out. Mitigation: no paste on failure, log error.
- Rules polish may still produce imperfect wording. Mitigation: keep deterministic harness coverage and defer OpenAI polish to a separate plan.

## Rollback

- Disable real backend selection and fall back to text-mode `run --text`.
- Keep rules polish and fake ASR untouched.
