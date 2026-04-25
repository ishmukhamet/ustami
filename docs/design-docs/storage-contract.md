# Design doc: storage contract

## State directory

Default state directory (same lookup on macOS and Linux):

1. `$USTAMI_STATE_DIR` if set.
2. `$XDG_STATE_HOME/ustami`.
3. Fallback: `~/.local/state/ustami`.

The state directory also holds `toggle-state.json`, its lock file, and temporary recordings that are cleaned up after processing.

Override:

```bash
USTAMI_STATE_DIR=/path/to/state ustami run --text "..."
```

## JSONL log

Path:

```text
<state_dir>/sessions.jsonl
```

Each line is one session record:

```json
{
  "id": "session-id",
  "created_at_ms": "unix-ms",
  "profile": "coding",
  "raw": "raw transcript",
  "final": "polished text",
  "asr_backend": "fake-text",
  "polish_backend": "rules-v0",
  "audio_path": "",
  "copied": false,
  "pasted": false,
  "errors": []
}
```

## Retention

Audio recordings are written to the state dir during `once`/`toggle` and deleted after successful processing. If `toggle` captures audio but processing is blocked before copy/paste side effects, the recording and toggle state may remain so the next `toggle` invocation can retry processing instead of discarding captured audio.

No long-term persistent audio retention is configured.

Future audio retention policy:

- store audio only when configured;
- default retention should be short;
- text logs may be retained longer;
- provide a cleanup command before large-scale use.

## Search

MVP search can be shell-based:

```bash
rg "terraform|GitHub Actions" ~/.local/state/ustami/sessions.jsonl
```

A future SQLite/FTS backend must be introduced through an ExecPlan.

## Permissions

On Unix platforms, newly created state directories should be private (`0700`) and newly created state files should be private (`0600`) where the filesystem supports those modes. Existing paths should not be widened automatically.
