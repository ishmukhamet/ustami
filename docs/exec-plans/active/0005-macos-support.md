# ExecPlan: macOS support hardening

## Purpose

Make `ustami` a first-class personal dictation tool on macOS rather than a Linux-first CLI with partial macOS branches.

Target user-visible outcome:

```bash
ustami toggle --profile coding --copy
```

On a real macOS desktop session, recording, ASR, polish, notifications, clipboard copy, and optional paste should work with clear failure modes and documented permission/setup steps.

## Context

Read first:

- `AGENTS.md`
- `ARCHITECTURE.md`
- `.agent/PLANS.md`
- `README.md`
- `docs/product-specs/mvp-cli.md`
- `docs/design-docs/config-contract.md`
- `docs/design-docs/pipeline-contract.md`
- `docs/design-docs/storage-contract.md`
- `docs/design-docs/openai-integration.md`
- `docs/SECURITY.md`
- `docs/RELIABILITY.md`
- `docs/exec-plans/completed/0001-real-audio-and-openai-backends.md`
- `docs/exec-plans/completed/0002-toggle-mode.md`
- `docs/exec-plans/completed/0004-desktop-notifications.md`

Current implementation points:

- `src/config.rs`
- `src/audio/external.rs`
- `src/clipboard/mod.rs`
- `src/paste/mod.rs`
- `src/notify/mod.rs`
- `src/doctor.rs`
- `src/cli.rs`

## Non-goals

- No native app bundle.
- No menu-bar app.
- No global hotkey daemon.
- No code signing or notarization in this plan.
- No Homebrew formula or installer packaging.
- No native audio crate migration; keep the external-recorder approach.
- No auto-send, no Enter simulation, no execution of dictated text.

## Milestones

### Milestone 1: supported macOS contract

Turn current partial macOS branches into an explicit contract.

Scope:

- confirm the intended XDG-based state/config paths are used consistently on macOS and Linux;
- confirm the primary macOS backends:
  - recorder: prefer `ffmpeg` with `avfoundation`, keep `sox` as a supported fallback, and allow `afrecord` when available;
  - clipboard: `pbcopy`;
  - paste: `osascript` via `System Events`;
  - notifications: `osascript`.

Acceptance:

- product/docs no longer imply that macOS is only theoretical;
- `doctor` documents and reports macOS backend expectations consistently;
- `ARCHITECTURE.md` still matches the actual dependency direction.

### Milestone 2: recorder and GUI backend hardening

Harden the macOS-specific code paths so they behave predictably in real desktop sessions.

Focus areas:

- recorder command selection and ordering on macOS;
- `ffmpeg`/`avfoundation` invocation and stop semantics for `once` and `toggle`;
- `pbcopy`, `osascript` paste, and `osascript` notification behavior in normal user sessions;
- handling shells or launchers that have a reduced environment compared to an interactive terminal.

Toggle lifecycle rule for this plan:

- the second `toggle` invocation must continue to rely on persisted recorder PID/backend and persisted start options rather than re-resolving recorder or paste/copy choices from the current launcher environment;
- if stop-path processing fails before copy/paste side effects, state should remain retryable;
- if transcription/log/copy already succeeded and only paste fails because of permissions, state should clear and the command should finish copy-only.

Acceptance:

- `once` and `toggle` work with at least one supported recorder backend on a real macOS host;
- clipboard copy works through `pbcopy` when available;
- optional paste never presses Enter and fails clearly when Accessibility/Automation permissions are missing;
- clipboard failure still prints the final text to stdout in terminal-driven use;
- desktop notifications stay best-effort and do not affect command success.

### Milestone 3: permission and failure UX

Document and harden the failure modes that are specific to macOS desktop permissions.

Required user-facing situations:

- microphone permission denied;
- paste blocked by missing Accessibility or Automation permission;
- notification backend present but unavailable in the current session;
- shortcut/launcher environment differing from an interactive shell.

Acceptance:

- permission-related failures are surfaced with clear stderr and, where appropriate, best-effort notifications;
- `toggle` does not leave unusable state after macOS permission failures;
- `doctor` exposes stable permission/setup hints in both human-readable output and `--json` for microphone access, paste permissions, and shortcut-wrapper environment expectations;
- paste-permission failure after successful transcription/log/copy clears state and completes as copy-only rather than leaving a retry loop for paste.

### Milestone 4: validation and usage docs

Run the feature on real macOS and document the setup path.

Acceptance:

- `make check` passes in the development environment;
- manual validation covers `once`, `toggle`, `doctor`, clipboard copy, optional paste, and notifications on macOS;
- docs include a short “how to enable macOS permissions and bind a shortcut” path for personal use.

## Acceptance criteria

- A real macOS desktop user can record, transcribe, polish, log, and copy text with `once` and `toggle`.
- `toggle` remains retryable and does not strand broken state files after macOS-specific failures.
- Clipboard, paste, and notification behavior remain best-effort and never affect the core safety guarantees.
- No dictated transcript text is leaked into notifications or permission diagnostics.

## Validation

Always run:

```bash
make check
```

Manual macOS validation:

```bash
cargo run -- doctor
cargo run -- doctor --json
cargo run -- once --seconds 5 --profile coding --copy
cargo run -- toggle --profile coding --copy
cargo run -- toggle --profile coding --copy
cargo run -- toggle --profile coding --paste
cargo run -- toggle --profile coding --paste
```

Manual permission validation on macOS:

- deny microphone permission and confirm recorder failure is clear;
- deny Accessibility or Automation for `osascript` and confirm paste fails closed;
- verify `pbcopy` still works even when paste is blocked;
- verify notifications remain best-effort if `osascript` notifications fail.

Manual shortcut validation:

- bind the same shortcut to `ustami toggle --profile coding --copy`;
- confirm the shortcut environment behaves the same as an interactive shell for recording start and stop;
- if the shortcut environment differs, document the required wrapper script or environment export.

## Progress

- 2026-04-23: Plan created to turn existing macOS-specific code branches into validated, documented, first-class support.
- 2026-04-23: Clarified the plan after review so `toggle` stop semantics reuse persisted recorder/options, paste-permission failures finish copy-only, and `doctor` must expose stable macOS permission hints.
- 2026-04-23: Implemented platform-specific recorder ordering, clearer macOS paste permission diagnostics, `doctor` permission/setup hints, and README setup notes for shortcut-driven use.
- 2026-04-23: Follow-up hardening fixed startup cleanup for failed `toggle` recording starts and added deterministic tests for macOS doctor hints and paste/copy fallback behavior.
- 2026-04-23: Full macOS manual validation is still pending because this environment is Linux-only; `make check` is the validated subset available here.

## Decision log

- Keep the external-recorder strategy on macOS. Rationale: smaller surface area than moving to native audio capture now.
- Treat permissions and launcher environment as product-level concerns, not just implementation details. Rationale: on macOS they are central to whether the tool feels usable.
- Prefer explicit manual validation on a real macOS host over trying to simulate everything in Linux CI. Rationale: the main risks are desktop-session and permission specific.

## Risks

- macOS recorder commands may differ across local setups. Mitigation: support a clear backend order and verify one primary path end-to-end.
- `osascript` paste can fail due to TCC permissions. Mitigation: fail closed, keep copy path intact, and document the permission fix.
- Shortcut environments may not inherit the same PATH or proxy env as an interactive shell. Mitigation: validate a real shortcut path and document wrappers if needed.
- Notifications may be available in theory but unusable in the current session. Mitigation: keep them best-effort and ensure `doctor`/docs do not overpromise.

## Rollback

- Fall back to the current Linux-first assumptions without removing existing macOS branches.
- Keep `once`, `toggle`, ASR, and polish behavior unchanged on Linux while disabling or simplifying any macOS-specific hardening that proves unreliable.
