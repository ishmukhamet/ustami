# ExecPlan: OpenAI polish backend

## Purpose

Add an optional OpenAI-backed polish backend after the first real audio path exists:

```bash
ustami once --seconds 10 --profile coding --copy
```

The backend should rewrite dictated text more naturally than the rules baseline while preserving meaning and safety constraints.

## Context

Read first:

- `AGENTS.md`
- `ARCHITECTURE.md`
- `.agent/PLANS.md`
- `docs/product-specs/mvp-cli.md`
- `docs/design-docs/pipeline-contract.md`
- `docs/design-docs/config-contract.md`
- `docs/design-docs/openai-integration.md`
- `docs/design-docs/harness-contract.md`
- `docs/SECURITY.md`
- `docs/RELIABILITY.md`
- `docs/exec-plans/completed/0001-real-audio-and-openai-backends.md`

Existing seams:

- `src/polish.rs`
- `src/pipeline.rs`
- `src/guardrails.rs`
- `src/logstore.rs`

## Non-goals

- No ASR backend changes beyond wiring existing transcript text into polish.
- No toggle-mode UX changes.
- No auto-send.
- No Enter simulation.
- No network dependency in deterministic harness cases.

## Milestones

### Milestone 1: backend selection

Add an explicit way to choose rules polish or OpenAI polish while keeping rules as the deterministic default for tests and harness runs.

Contract:

```bash
ustami repolish <id> --profile coding --polish-backend <rules|openai>
ustami once --seconds 10 --profile coding --polish-backend <rules|openai>
```

Runtime config may add:

```json
{
  "polish_backend": "rules",
  "openai_polish_model": "gpt-4.1-mini"
}
```

Acceptance:

- default behavior remains rules-based polish;
- backend choice can be driven by CLI or runtime config;
- CLI shape and config keys are documented in the product spec and config contract;
- `make check` passes without network.

### Milestone 2: OpenAI polish backend

Implement the OpenAI polish request using the prompt requirements in `docs/design-docs/openai-integration.md`.

Acceptance:

- prompt does not ask the model to answer the dictated content;
- wrapper code does not add new facts;
- final text still passes guardrails;
- API key is never logged.

### Milestone 3: validation and fallback

Add tests and optional network validation for the new backend.

Acceptance:

- deterministic harness continues to use rules polish;
- unit tests use fake or rules-based paths;
- network tests are opt-in and can target a cheap model;
- OpenAI polish errors do not trigger paste.

## Validation

Always run:

```bash
make check
```

Opt-in network validation:

```bash
USTAMI_ENABLE_NETWORK_TESTS=1 cargo test polish_openai -- --ignored
```

## Progress

- 2026-04-20: Plan created after splitting OpenAI polish out of the first real audio bring-up path.
- 2026-04-23: Implemented explicit `rules|openai` polish backend selection through CLI and runtime config for `polish`, `run`, `once`, `toggle`, and `repolish`.
- 2026-04-23: Added OpenAI polish backend via chat completions, deterministic fake-path support for tests, and an ignored opt-in network test.
- 2026-04-23: Added `repolish <id>` to reuse stored raw transcripts and log a new polished result without changing ASR or paste behavior.

## Decision log

- Ship rules polish with the first real audio path. Rationale: smaller scope and easier end-to-end debugging.
- Keep rules polish as the default deterministic backend. Rationale: preserve offline harness stability.

## Risks

- OpenAI polish may change meaning. Mitigation: prompt constraints, harness cases, and final guardrails.
- Network failures may make polish unavailable. Mitigation: keep rules polish available and block paste on backend errors.

## Rollback

- Disable OpenAI polish selection and fall back to rules polish.
- Keep ASR, logging, and toggle behavior unchanged.
