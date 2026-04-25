# ExecPlan: toggle mode

## Purpose

Add a global-shortcut-friendly command:

```bash
ustami toggle --profile coding --paste
```

First invocation starts recording. Second invocation stops recording and runs the pipeline.
This is the intended shortcut-friendly daily UX after the timed `once` bring-up path is stable.

## Context

This plan should be executed only after `once` works with real audio and OpenAI ASR.

Read:

- `docs/product-specs/mvp-cli.md`
- `docs/design-docs/pipeline-contract.md`
- `docs/SECURITY.md`
- `docs/RELIABILITY.md`

## Non-goals

- No internal global hotkey listener.
- No daemon.
- No TUI.
- No auto-send.

## Milestones

1. Add state file with recording PID/session path.
2. Implement start path.
3. Implement stop path.
4. Recover from stale PID/state file.
5. Add tests for state-file parsing and stale-state cleanup.

## Contract details

- The first `toggle` invocation resolves profile and copy/paste flags, starts recording, and persists those resolved options in the state file.
- The second `toggle` invocation uses the options stored in the state file rather than any newly supplied flags.
- If the state file exists but the recorder PID is gone, `toggle` should remove the stale state, clean up leftover audio, and treat the current invocation as a fresh start.
- Dry-run test paths may use a state entry without a live PID so that deterministic tests do not depend on background audio processes.

## Acceptance criteria

- First call starts recording and exits quickly.
- Second call stops recording and runs pipeline.
- Stale state is detected and cleaned.
- The same shortcut command may be used for both invocations because stop uses the stored start options.
- No Enter simulation.
- `make check` passes.

## Progress

- 2026-04-20: Plan created. Blocked on real recorder backend.
- 2026-04-20: Tightened the contract so stop uses the persisted start options and stale state is treated as a fresh start.
- 2026-04-20: Implemented `ustami toggle` with a JSON state file, background recorder spawn, PID-based stop flow, dry-run support, and stale-state cleanup.
- 2026-04-20: Added integration tests for dry-run start/stop, stored-option reuse on stop, and stale-state cleanup.
- 2026-04-20: Manual smoke passed for a real recorder start followed by a fake-ASR stop; `toggle-state.json` and temporary audio were removed after stop.
- 2026-04-20: Hardened the state lifecycle so stop is retryable after config/ASR failures, active recordings are serialized with a lock file, and older state files remain readable.

## Decision log

- Use toggle rather than press-and-hold for MVP. Rationale: easier to bind from OS shortcuts on macOS/Linux without implementing a daemon.
- Keep `once` as a separate bring-up command. Rationale: real recorder and ASR debugging should not depend on toggle state management.
- Persist resolved start options in the state file. Rationale: the same shortcut command should be usable for both invocations without relying on the second call's flags.
