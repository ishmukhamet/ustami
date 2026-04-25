# Quality score

This document tracks the current scaffold quality and gaps.

| Area | Score | Notes |
|---|---:|---|
| Repository legibility | 4/5 | Specs, design docs, ExecPlans, and module map exist. |
| Deterministic harness | 4/5 | Golden cases exist; more real failures needed later. |
| CLI behavior | 4/5 | Text, `once`, `toggle`, `repolish`, `history`, `show`, `doctor`, `eval` are all wired up. |
| Safety | 4/5 | No Enter, no auto-send, paste guardrails are explicit. |
| Storage | 3/5 | JSONL logs and toggle state exist; new Unix state files use restrictive permissions; no cleanup/search command yet. |
| OpenAI integration | 3/5 | ASR and polish backends shipped; opt-in network tests only. |
| Audio | 3/5 | External recorder works on Linux and macOS; native capture not implemented. |
| Packaging | 3/5 | Cargo project and tag-based GitHub release workflow exist; no Homebrew formula or crates.io publishing yet. |
| macOS support | 3/5 | Code paths landed; full manual desktop validation still pending. |

## Current priority

1. Finish manual macOS validation (`docs/exec-plans/active/0005-macos-support.md`).
2. JSONL cleanup/search command.
3. Packaging polish such as Homebrew or crates.io, if public distribution needs it.
