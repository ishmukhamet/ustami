# Design doc: harness contract

## Purpose

The harness turns product expectations into executable checks that an agent can run after each change.

## Types of checks

### Unit tests

Rust unit tests check local invariants:

- polish term canonicalization;
- JSON string extraction and escaping;
- paste safety rules;
- logstore formatting.

### CLI contract tests

Integration tests exercise the binary from the outside. They should use `USTAMI_STATE_DIR` to isolate logs.

### Golden evals

Harness cases live under `harness/cases/`.

Current case format is JSONL with fields:

```json
{
  "id": "case-id",
  "profile": "coding",
  "input": "raw dictated text",
  "expected_contains": ["required substring"],
  "forbid_contains": ["forbidden substring"]
}
```

The deterministic harness still uses the repository's tiny flat-JSON helpers for case parsing. Runtime config and OpenAI payloads use `serde_json`.

## Determinism

Deterministic harness cases must not:

- call OpenAI;
- access the microphone;
- depend on clipboard availability;
- depend on wall-clock text beyond generated session IDs;
- require network.

## Failure promotion rule

When real usage reveals a bad transcript or bad polish result:

1. Add a harness case that captures the failure.
2. Confirm the case fails.
3. Fix the behavior.
4. Confirm the case passes.
5. Record the change in the relevant ExecPlan or design doc.

## Commands

```bash
cargo test
cargo run -- eval --cases harness/cases/polish_ru_it.jsonl
cargo run -- eval --cases harness/cases/guardrails.jsonl
make check
```
