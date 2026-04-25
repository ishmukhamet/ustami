# Design doc: pipeline contract

## Purpose

The pipeline coordinates transformation and side effects without hiding them in pure modules.

## Audio pipeline (`once`, `toggle`)

```text
external recorder
  -> ASR backend (OpenAI or fake)
  -> polish backend (rules or OpenAI)
  -> guardrails
  -> SessionRecord
  -> JSONL log
  -> optional clipboard copy
  -> optional safe paste
```

## Text pipeline (`polish`, `run`, `repolish`)

```text
input text (or stored raw transcript)
  -> polish backend (rules or OpenAI)
  -> guardrails
  -> SessionRecord (run/repolish)
  -> JSONL log (run/repolish)
  -> optional clipboard/paste
```

## Invariants

- Raw transcript is never overwritten by final text.
- Final text must not end with newline.
- Pipeline must not press Enter.
- Pipeline must be able to run in copy-only mode.
- Unit tests must be able to run without network.
- Every side-effecting backend must have a seam for fake/test implementations.

## Error handling expectations

- ASR failure logs an error and does not paste.
- Polish failure may fall back to raw transcript only if explicitly configured.
- Clipboard failure prints final text and records the failure.
- Paste failure must not retry by pressing Enter or typing raw keystrokes.

## Public outputs

Commands should return useful stdout:

- `polish`: final text only.
- `run`: final text and log metadata.
- `history`: compact recent records.
- `show`: raw and final text for one record.
- `eval`: per-case pass/fail plus summary.
- `doctor`: human-readable report or JSON with `--json`.
