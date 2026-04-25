# Agent map

This repository is optimized for agent-assisted, spec-driven development. Keep this file short. It is a map, not the source of truth for every detail.

## Project goal

Maintain a personal Rust CLI dictation tool for macOS and Linux:

```text
audio -> ASR -> polish -> local logs -> clipboard -> optional safe paste
```

Primary usage targets: OpenCode, Codex, Claude Code, ChatGPT, Confluence, and occasional messengers. Speech is mostly Russian with English IT terms.

## Non-negotiable product constraints

- Do not implement auto-send.
- Do not press Enter.
- Do not execute pasted text.
- Default to copy-only when paste safety is uncertain.
- Preserve raw transcript and final polished text in logs.
- Keep tests and harness deterministic.
- Do not make network calls from unit tests or deterministic harness cases.

## Sources of truth

Read these before changing behavior:

- `ARCHITECTURE.md` — module boundaries and dependency direction.
- `docs/product-specs/mvp-cli.md` — expected user-visible behavior.
- `docs/design-docs/pipeline-contract.md` — pipeline contracts and invariants.
- `docs/design-docs/harness-contract.md` — eval and regression harness rules.
- `docs/design-docs/config-contract.md` — runtime config paths, precedence, and secrets handling.
- `docs/design-docs/storage-contract.md` — JSONL log format and retention rules.
- `docs/design-docs/openai-integration.md` — OpenAI ASR/polish integration.
- `docs/SECURITY.md` — privacy and safety constraints.
- `docs/RELIABILITY.md` — failure modes and recovery expectations.
- `docs/QUALITY_SCORE.md` — current quality gaps.
- `docs/references/openai-harness-notes.md` — reference patterns for the OpenAI/harness integration.

## ExecPlans

For complex features or refactors, use an ExecPlan as defined in `.agent/PLANS.md`.

Active plans live in:

```text
docs/exec-plans/active/
```

Completed plans live in:

```text
docs/exec-plans/completed/
```

Every ExecPlan must remain self-contained and must include progress, decisions, milestones, validation, and user-visible outcomes.

## Validation commands

Run these before declaring a change complete:

```bash
make check
```

If `make check` cannot run in the environment, run the largest available subset and record the exact missing dependency in the ExecPlan progress log.

## Architecture rules

- CLI parsing lives in `src/cli.rs`.
- Pipeline orchestration lives in `src/pipeline.rs`.
- Polish behavior lives in `src/polish.rs`.
- Paste safety lives in `src/guardrails.rs`.
- JSONL storage lives in `src/logstore.rs`.
- ASR, audio, clipboard, and paste are explicit seams.
- Do not hide network, process, or filesystem side effects inside deterministic polish rules or guardrails.

## Harness rules

- New behavior needs at least one test or harness case.
- Real production failures should become harness cases.
- Harness cases should check observable behavior, not implementation details.
- Keep deterministic cases offline.

## Dependency policy

Current crates: `reqwest` (blocking, rustls, multipart), `serde`, `serde_json`. Deterministic tests and the harness must still run without network. New crates require an ExecPlan that explains why the dependency is worth the extra surface area.

Crates under consideration for later work:

- `clap` for mature CLI parsing;
- `cpal` for native audio capture;
- `ratatui` for a later TUI.
