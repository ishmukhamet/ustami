# Product spec: MVP CLI

## Goal

Build a personal CLI dictation tool for macOS and Linux that turns spoken Russian with English IT terms into polished text suitable for coding agents, ChatGPT, Confluence, and messengers.

## Primary command shape

Implemented commands:

```bash
ustami polish --text "..." [--profile coding] [--polish-backend <rules|openai>]
ustami run --text "..." [--profile coding] [--polish-backend <rules|openai>] [--copy|--no-copy] [--paste] [--allow-multiline-paste]
ustami once --seconds <N> [--profile coding] [--polish-backend <rules|openai>] [--copy|--no-copy] [--paste] [--allow-multiline-paste]
ustami toggle [--profile coding] [--polish-backend <rules|openai>] [--copy|--no-copy] [--paste] [--allow-multiline-paste]
ustami repolish <id> [--profile coding] [--polish-backend <rules|openai>]
ustami history [--limit N]
ustami show <id>
ustami eval [--cases harness/cases/polish_ru_it.jsonl]
ustami doctor [--json]
```

`once` is a timed bring-up path and a fallback when shortcut-driven recording is unavailable.
`toggle` is the daily shortcut-friendly UX; the first invocation starts recording, the second stops and processes it using options persisted in the state file.
When copy defaults are enabled through config, audio commands still honor an explicit per-invocation `--no-copy` override.

## Profiles

### `coding`

For OpenCode, Codex, Claude Code, ChatGPT, terminal agents, and programming prompts.

Behavior:

- remove filler words;
- preserve intent;
- canonicalize IT terms;
- avoid trailing newline;
- avoid multiline text unless explicitly requested;
- do not answer the prompt;
- do not execute anything.

### `confluence`

For documentation and long-form notes.

Future behavior:

- allow paragraphs and lists;
- keep factual content unchanged;
- improve readability.

### `message`

For messenger text.

Future behavior:

- short natural tone;
- no over-formal rewrite.

## Safety requirements

- Never press Enter.
- Never auto-send messages.
- Do not paste multiline text into terminal-like targets by default.
- Always log raw and final text unless logging is explicitly disabled in a future config.
- Clipboard copy may be automatic only when requested by CLI flag or default config.
- Passive desktop notifications may report start, ready, copy, paste, or failure states, but must never include dictated transcript text.

## Runtime config

- Runtime defaults may come from `config.json` in the standard per-OS config directory.
- Secrets such as `OPENAI_API_KEY` may come from the same config file or from environment variables.
- CLI flags override environment variables; environment variables override `config.json`; built-in defaults come last.
- If `USTAMI_CONFIG_PATH` is set explicitly and the file is missing or unreadable, the command should fail clearly instead of silently falling back.
- Polish backend selection should be explicit through `--polish-backend <rules|openai>` or matching runtime config keys.

## MVP acceptance criteria

- Deterministic polish cases pass.
- JSONL logs include raw and final text.
- `doctor` reports local clipboard/paste capabilities.
- `run --text` can exercise the whole non-audio pipeline.
- Safety guardrails strip trailing newlines and block unsafe multiline paste by default.
