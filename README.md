# ustami

`ustami` is a Rust-first CLI tool for personal voice dictation:

```text
record audio -> transcribe -> polish RU speech with EN IT terms -> log raw/final -> copy/paste safely
```

This repository is intentionally designed for agent-assisted development. It includes:

- a short `AGENTS.md` map;
- repository-local product specs, design docs, and ExecPlans;
- deterministic harness cases for the polish layer and guardrails;
- Rust modules with explicit seams for ASR, audio, clipboard, paste, and storage;
- deterministic unit tests and harness evals that run without network.

## Project Notes

This project is developed end-to-end with AI assistance, using spec-driven development (SDD): product specs, design docs, ExecPlans, tests, and deterministic harness cases are the intended source of truth.

`ustami` is a personal tool built for my own dictation workflows. It is provided as-is, without support commitments, warranties, or guarantees of correctness, reliability, privacy outcomes, or fitness for any particular use. Review the code and safety constraints before using it with sensitive text or clipboard/paste workflows.

## Status

Implemented:

- text-mode `ustami polish --text ...` and `ustami run --text ...` using the deterministic rules polish;
- real audio capture via external recorders (`ffmpeg`/`sox`/`afrecord` on macOS, `pw-record`/`arecord`/`parec`/`sox`/`ffmpeg` on Linux);
- OpenAI ASR transcription (`openai_asr_model`, default `gpt-4o-mini-transcribe`);
- OpenAI polish backend via chat completions (`openai_polish_model`, default `gpt-4.1-mini`);
- `ustami once --seconds N` timed recording and `ustami toggle` start/stop with persisted state;
- `ustami repolish <id>` re-runs polish on a stored raw transcript;
- clipboard/paste seams (`pbcopy` + `osascript` on macOS; `wl-copy`/`xclip`/`xsel` + `xdotool`/`wtype`/`ydotool` on Linux);
- passive desktop notifications via `osascript`/`notify-send`;
- JSONL session logs, `ustami history`, `ustami show`, `ustami doctor [--json]`, `ustami eval`.

Open follow-up work tracked in `docs/exec-plans/active/`:

- full manual macOS validation of recorder, paste permissions, and shortcut wrappers (`0005-macos-support.md`).

## Commands

```bash
cargo run -- polish --profile coding --text "ну короче попроси кодекс посмотреть почему падает терраформ план"

USTAMI_STATE_DIR=.ustami-state \
  cargo run -- run --profile coding --text "попроси кодекс проверить гитхаб экшенс" --no-copy

cargo run -- once --seconds 5 --profile coding --copy
cargo run -- toggle --profile coding --copy    # start
cargo run -- toggle --profile coding --copy    # stop + process

cargo run -- eval --cases harness/cases/polish_ru_it.jsonl
cargo run -- doctor --json
make check
```

## Safety defaults

- No command ever presses Enter.
- Auto-send behavior is out of scope.
- Multiline paste is disabled unless `--allow-multiline-paste` is set explicitly.
- Logs are local JSONL records and may contain sensitive dictated text.
- Temporary recordings are deleted after successful audio processing. `toggle` may retain a captured recording in the state directory after a retryable processing failure so the next invocation can retry instead of discarding audio.
- Newly created Unix state directories and files use restrictive permissions where possible (`0700` directories, `0600` files).

## Release notes

Release artifacts are built by GitHub Actions when a `vX.Y.Z` tag is pushed.
The tag version must match the `[package]` version in `Cargo.toml`.
Linux and macOS binaries are built for convenience. Full manual macOS desktop validation of recorder, paste permissions, and shortcut wrappers is still pending, so treat macOS release artifacts as experimental until `docs/exec-plans/active/0005-macos-support.md` is completed.

Optional local hooks can catch mismatched release tags before they reach GitHub:

```bash
git config core.hooksPath .githooks
```

The hooks validate both local tag creation and tag pushes.

## macOS notes

For shortcut-driven use on macOS:

- grant Microphone access to your terminal or shortcut host;
- grant Accessibility and Automation permission for `System Events` if you want safe paste through `osascript`;
- if a launcher does not inherit the same environment as your shell, use a wrapper script that sets `PATH` and any required proxy variables before invoking `ustami toggle --profile coding --copy`.

## Configuration

Config file location (in order of precedence):

1. `$USTAMI_CONFIG_PATH` — if set, this path is required
2. `$XDG_CONFIG_HOME/ustami/config.json`
3. Fallback: `~/.config/ustami/config.json`

Config file is optional. Missing config is not an error.

### Config file format

```json
{
  "openai_api_key": "<OPENAI_API_KEY>",
  "openai_asr_model": "gpt-4o-mini-transcribe",
  "openai_polish_model": "gpt-4.1-mini",
  "polish_backend": "rules",
  "timeout_secs": 60,
  "default_profile": "coding",
  "copy_by_default": true
}
```

**Fields:**

- `openai_api_key` — OpenAI API key (can also use `OPENAI_API_KEY` env var)
- `openai_asr_model` — ASR model for transcription
- `openai_polish_model` — model for text polishing
- `polish_backend` — `rules` (deterministic) or `openai`
- `timeout_secs` — request timeout
- `default_profile` — default profile: `coding`, `confluence`, or `message`
- `copy_by_default` — copy to clipboard by default

**Environment variables** override config file values:

- `OPENAI_API_KEY`
- `USTAMI_OPENAI_ASR_MODEL`
- `USTAMI_OPENAI_POLISH_MODEL`
- `USTAMI_POLISH_BACKEND`
- `USTAMI_TIMEOUT_SECS`
- `USTAMI_DEFAULT_PROFILE`
- `USTAMI_COPY_BY_DEFAULT`

## CLI Reference

### Global

```bash
ustami help              # Show help
ustami doctor [--json]   # Check system capabilities
```

### Text mode (no audio)

```bash
ustami polish --text "..." [--profile coding] [--polish-backend <rules|openai>]
ustami run --text "..." [--profile coding] [--polish-backend <rules|openai>] [--copy|--no-copy] [--paste] [--allow-multiline-paste]
```

**Flags:**

- `--text <text>` — input text to process
- `--profile <name>` — target profile: `coding`, `confluence`, `message`
- `--polish-backend <backend>` — `rules` or `openai`
- `--copy` — copy result to clipboard
- `--no-copy` — do not copy to clipboard
- `--paste` — copy and then paste (requires `--copy` or `--copy-by-default`)
- `--allow-multiline-paste` — allow pasting multiline text

### Audio mode

```bash
ustami once --seconds <N> [--profile coding] [--polish-backend <rules|openai>] [--copy|--no-copy] [--paste] [--allow-multiline-paste]
ustami toggle [--profile coding] [--polish-backend <rules|openai>] [--copy|--no-copy] [--paste] [--allow-multiline-paste]
```

**Flags:**

- `--seconds <N>` — recording duration in seconds (required for `once`)
- Other flags same as text mode

### History and logs

```bash
ustami history [--limit N]     # Show recent sessions (default: 20)
ustami show <id>               # Show session details
ustami repolish <id> [--profile coding] [--polish-backend <rules|openai>]
```

### Evaluation

```bash
ustami eval [--cases path]     # Run harness cases (default: harness/cases/polish_ru_it.jsonl)
```

### Precedence

CLI flags > Environment variables > Config file > Built-in defaults

## State and logs

Default state directory (holds `sessions.jsonl`, `toggle-state.json`, and temporary recordings):

1. `$USTAMI_STATE_DIR` — if set
2. `$XDG_STATE_HOME/ustami`
3. Fallback: `~/.local/state/ustami`

The same XDG-based lookup is used on macOS and Linux.

The state directory contains sensitive local data: raw transcripts, polished text, toggle state, and temporary recordings during audio flows.

## License

Licensed under either of:

- Apache License, Version 2.0 (`LICENSE-APACHE`)
- MIT license (`LICENSE-MIT`)

at your option.
