# Design doc: config contract

## Purpose

Define the runtime config file location, precedence, and minimum safety rules for local secrets and defaults.

## Config path

Lookup order:

1. `USTAMI_CONFIG_PATH`, if set.
2. `$XDG_CONFIG_HOME/ustami/config.json`.
3. Fallback: `~/.config/ustami/config.json`.

Missing config in the default lookup locations is not an error.
If `USTAMI_CONFIG_PATH` is set explicitly, that path becomes required: missing, unreadable, or malformed config should fail clearly.

## Precedence

Resolved values use this order:

1. CLI flags.
2. Environment variables.
3. `config.json`.
4. Built-in defaults.

## Environment variable mapping

Initial env overrides:

- `OPENAI_API_KEY` -> `openai_api_key`
- `USTAMI_OPENAI_ASR_MODEL` -> `openai_asr_model`
- `USTAMI_OPENAI_POLISH_MODEL` -> `openai_polish_model`
- `USTAMI_POLISH_BACKEND` -> `polish_backend`
- `USTAMI_TIMEOUT_SECS` -> `timeout_secs`
- `USTAMI_DEFAULT_PROFILE` -> `default_profile`
- `USTAMI_COPY_BY_DEFAULT` -> `copy_by_default`

Env parsing should fail clearly on invalid values rather than silently ignoring them.

## Minimum schema

The initial config file may include:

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

Notes:

- `openai_api_key` may live in the file for this personal CLI.
- `polish_backend` currently supports `rules` and `openai`.
- `paste` should remain explicit CLI behavior rather than a hidden default.
- `allow_multiline_paste` should remain explicit CLI behavior rather than a hidden default.
- Audio retention stays out of the initial config until there is a dedicated retention contract and cleanup path.

## Future extensions

Later ExecPlans may extend the config with keys such as:

```json
{
  "desktop_notifications": true,
  "notification_sounds": false
}
```

Those keys remain optional follow-up extensions.

## Permissions

If the tool creates config directories or files, it should use restrictive permissions:

- directory `0700`;
- file `0600`.

Do not widen existing permissions automatically.

## Failure behavior

- Missing config file is allowed.
- Missing or unreadable `USTAMI_CONFIG_PATH` is an error.
- Malformed JSON should fail clearly before recording or network calls.
- Unknown keys may be ignored in the initial implementation.
- Secrets from config must never be logged or echoed back to the user.
