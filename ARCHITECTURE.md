# Architecture

`ustami` is a small CLI system with strict seams. The design favors reproducibility and agent legibility over premature completeness.

## Runtime flow

Audio path (`once`, `toggle`):

```text
external recorder (ffmpeg/sox/afrecord on macOS; pw-record/arecord/parec/sox/ffmpeg on Linux)
  -> ASR backend (OpenAI transcription; fake for tests)
  -> polish backend (rules or OpenAI chat completions)
  -> guardrails
  -> JSONL log
  -> optional clipboard copy
  -> optional safe paste
```

Text path (`polish`, `run`, `repolish`):

```text
provided text (or stored raw transcript)
  -> polish backend
  -> guardrails
  -> JSONL log (run/repolish only)
  -> optional clipboard/paste
```

## Module map

```text
src/main.rs          binary entry point
src/lib.rs           module exports
src/cli.rs           manual CLI parser and command routing
src/pipeline.rs      orchestration, no OS-specific process calls
src/profiles.rs      profile registry (coding, confluence, message)
src/polish.rs        rules polish baseline and OpenAI polish backend
src/guardrails.rs    final text safety and paste policy
src/logstore.rs      local JSONL session storage
src/config.rs        state directory and runtime config lookup
src/toggle.rs        toggle state file, lock, and recorder lifecycle helpers
src/eval.rs          deterministic harness runner
src/doctor.rs        local prerequisite inspection
src/notify/          passive desktop notification seam (notify-send/osascript)
src/json.rs          tiny JSON helpers retained for non-config hot paths
src/asr/             ASR seam: fake and OpenAI
src/audio/           audio recorder seam: external commands
src/clipboard/       clipboard copy seam
src/paste/           paste seam, never Enter
```

## Dependency direction

Allowed high-level dependencies:

```text
cli -> config / polish / pipeline / clipboard / paste / notify / doctor / eval / toggle / profiles
doctor -> config / notify
pipeline -> asr / polish / guardrails / logstore
polish -> config (runtime values for the OpenAI backend)
asr -> config (runtime values for the OpenAI backend)
toggle -> config / audio
logstore -> json / config
```

Disallowed:

- The deterministic rules polish path must remain pure and offline.
- The OpenAI polish path may make HTTP calls only through the explicit OpenAI backend selected by CLI/config; deterministic tests and harness cases must not select it.
- `polish` must not call filesystem, clipboard, or shell commands.
- `guardrails` must not call shell commands.
- `logstore` must not run polish logic.
- `clipboard` and `paste` must not mutate transcript content.
- `notify` must not inspect or rewrite transcript content.
- `eval` must not make network calls.

## Crate policy

Current crates (see `Cargo.toml`):

- `reqwest` (blocking, rustls, multipart) for OpenAI ASR and polish HTTP;
- `serde` + `serde_json` for config parsing and OpenAI payloads.

The tiny JSON helpers in `src/json.rs` remain for JSONL log serialization that predates `serde_json`. New dependencies should be justified in an ExecPlan and covered by tests.

## Planned evolution

1. Consider replacing manual CLI parsing with `clap` once the command surface stabilizes further.
2. Consider consolidating JSONL serialization onto `serde_json`.
3. Consider native audio capture (e.g. `cpal`) only if external recorders prove insufficient.
4. Add TUI only after CLI workflows and logs are stable.
