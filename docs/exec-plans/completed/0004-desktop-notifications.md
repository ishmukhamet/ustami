# ExecPlan: desktop notifications

## Purpose

Add short passive desktop notifications that make `ustami` feel easier to use from OS shortcuts without changing the core dictation flow.

First target behavior:

```bash
ustami toggle --profile coding --copy
```

The user should get a brief popup when recording starts, another popup when text is ready or copied, and a concise popup on important failures.

Clarification for the first pass:

- `toggle` gets a start popup after recording is actually armed;
- `once` gets completion and failure popups only, not a separate start popup.

## Context

Read first:

- `AGENTS.md`
- `ARCHITECTURE.md`
- `.agent/PLANS.md`
- `docs/product-specs/mvp-cli.md`
- `docs/design-docs/config-contract.md`
- `docs/RELIABILITY.md`
- `docs/SECURITY.md`
- `docs/exec-plans/completed/0001-real-audio-and-openai-backends.md`
- `docs/exec-plans/completed/0002-toggle-mode.md`

Current implementation points:

- `src/cli.rs`
- `src/doctor.rs`
- `src/config.rs`
- `src/clipboard/mod.rs`
- `src/paste/mod.rs`

New seam expected in this plan:

- `src/notify/`

The implementation should also update `ARCHITECTURE.md` so the dependency map explicitly allows `cli -> notify` and `doctor -> notify` if backend detection lives in the notification seam.

## Non-goals

- No sound cues.
- No notification actions or buttons.
- No transcript text in popups.
- No modal dialogs.
- No new clipboard or paste behavior.
- No new network calls.
- No Linux daemon or persistent background service.

## Milestones

### Milestone 1: notification seam and backend detection

Add a notification seam that can send best-effort passive popups on Linux through `notify-send` and on macOS through `osascript`.

Acceptance:

- notification sending lives outside `pipeline` and `polish`;
- Linux backend uses `notify-send` when available;
- macOS backend uses `osascript` when available;
- missing notification backend does not fail commands;
- `doctor` reports `notification_backend` in both human-readable output and `--json` output;
- `ARCHITECTURE.md` is updated so notification wiring does not contradict the allowed dependency map.

### Milestone 2: user-visible notification points

Wire the seam into the current `once` and `toggle` flows.

Initial notification set:

- `Recording started` after a successful `toggle` start;
- `Pasted from clipboard` after successful completion when requested paste succeeded;
- `Copied to clipboard` after successful completion when copy worked;
- `Text ready` after successful completion without copy;
- `Text ready, copy failed` when transcript processing succeeded but clipboard copy failed;
- `Copied to clipboard, paste failed` when copy succeeded but requested paste failed;
- `Paste blocked for safety` when requested paste is blocked by guardrails;
- `Recording captured, processing failed. Press the shortcut again after fixing the issue.` for retryable stop-path failures, including repeated retries;
- `Recording failed` for failures before usable audio exists.

Acceptance:

- `toggle` start emits a popup after state is stored successfully;
- `once` does not emit a separate start popup in the first pass;
- success and failure popups are short and do not include dictated text;
- paste-related success/failure states have explicit popup behavior and do not collapse into a misleading generic success popup;
- retryable stop-path failures reuse the same concise retry-oriented message on repeated attempts until processing succeeds;
- preflight config/env/runtime errors that occur before notification setup are allowed to remain stderr-only in the first pass;
- notification failures are ignored after optional local error recording and never replace the main command result;
- current stdout/stderr behavior stays useful for terminal-driven runs.

### Milestone 3: tests and docs

Add tests for notification backend detection and update docs to reflect the new UX layer.

Acceptance:

- unit or integration tests cover backend detection and no-backend fallback;
- unit or integration tests cover the user-visible notification decision branches for `toggle` start, `once` completion, copy failure, explicit paste failure, paste guardrail block, and retryable stop-path failure reuse;
- `doctor` text output and `doctor --json` both include `notification_backend`;
- product/reliability docs mention passive notifications as best-effort UX, not a required success signal;
- `make check` passes.

## Acceptance criteria

- Desktop notifications are best-effort and must never block dictation, copy, paste, logging, or retryability.
- Popup text must never include `raw` transcript or `final_text`.
- `toggle` remains usable from a single repeated OS shortcut.
- If `notify-send` is unavailable, `once` and `toggle` still behave exactly as before.

## Validation

Always run:

```bash
make check
```

Manual Linux validation when `notify-send` is available:

```bash
notify-send "ustami" "test"
USTAMI_DRY_RUN=1 USTAMI_FAKE_ASR_TEXT="попроси кодекс проверить редис" cargo run -- toggle --profile coding --copy
USTAMI_DRY_RUN=1 USTAMI_FAKE_ASR_TEXT="попроси кодекс проверить редис" cargo run -- toggle --profile coding --copy
USTAMI_DRY_RUN=1 USTAMI_FAKE_ASR_TEXT="попроси кодекс проверить редис" cargo run -- toggle --profile coding --paste
USTAMI_DRY_RUN=1 USTAMI_FAKE_ASR_TEXT="попроси кодекс проверить редис" cargo run -- toggle --profile coding --paste
USTAMI_DRY_RUN=1 USTAMI_FAKE_ASR_TEXT=$'первая строка\nвторая строка' cargo run -- toggle --profile coding --paste
USTAMI_DRY_RUN=1 USTAMI_FAKE_ASR_TEXT=$'первая строка\nвторая строка' cargo run -- toggle --profile coding --paste
cargo run -- doctor --json
cargo run -- doctor
```

Manual shortcut-environment validation on Linux/COSMIC:

```bash
env -i HOME="$HOME" PATH="$PATH" WAYLAND_DISPLAY="$WAYLAND_DISPLAY" DBUS_SESSION_BUS_ADDRESS="$DBUS_SESSION_BUS_ADDRESS" XDG_RUNTIME_DIR="$XDG_RUNTIME_DIR" USTAMI_DRY_RUN=1 cargo run -- toggle --profile coding --copy
env -i HOME="$HOME" PATH="$PATH" WAYLAND_DISPLAY="$WAYLAND_DISPLAY" DBUS_SESSION_BUS_ADDRESS="$DBUS_SESSION_BUS_ADDRESS" XDG_RUNTIME_DIR="$XDG_RUNTIME_DIR" USTAMI_DRY_RUN=1 USTAMI_FAKE_ASR_TEXT="попроси кодекс проверить редис" cargo run -- toggle --profile coding --copy
```

Also validate at least one real OS shortcut invocation if the environment allows it, since shortcut launchers may differ from interactive shells.

Manual explicit paste-failure validation if the environment normally has a paste backend:

- temporarily hide the paste backend from `PATH` while keeping the clipboard backend and `notify-send` available;
- run the `toggle --profile coding --paste` start/stop pair again;
- confirm the popup is `Copied to clipboard, paste failed` rather than a generic success notification.

## Progress

- 2026-04-22: Plan created for short passive desktop notifications after `once` and `toggle` became usable on Linux/COSMIC.
- 2026-04-22: Implemented Linux `notify-send` backend, macOS `osascript` backend, `doctor` detection, best-effort notification wiring for `once` and `toggle`, and deterministic integration coverage through a notification capture seam.

## Decision log

- Start with passive popups only. Rationale: lowest-risk UX improvement for shortcut-driven use.
- Do not show dictated text in notifications. Rationale: reduces privacy leakage on shared screens and lock-screen-like surfaces.
- Use `notify-send` first on Linux and `osascript` on macOS. Rationale: both are small native integration surfaces for passive popups.
- Keep notifications best-effort. Rationale: dictation success must not depend on desktop shell integration.

## Risks

- Notification backend may be missing in minimal environments. Mitigation: no-backend path is a no-op.
- Shortcut environments may expose a different env than interactive shells. Mitigation: doctor and backend detection should use the same runtime checks as clipboard/paste.
- Paste outcomes can diverge after copy succeeds. Mitigation: define explicit notifications for paste failure and guardrail blocks rather than reusing generic success text.
- Popup spam may feel noisy. Mitigation: keep the initial event set small and messages short.
- Notifications may reveal sensitive context on-screen. Mitigation: never include transcript text and keep wording generic.

## Rollback

- Remove the `notify` seam wiring from `once` and `toggle`.
- Keep `doctor` output shape stable by returning `notification_backend: none` in text mode and `null` in JSON mode if notification detection is removed.
