# ExecPlans

An ExecPlan is a self-contained implementation plan that a coding agent can follow to deliver a working behavior. It is a living document, not a static note.

## When to use an ExecPlan

Use an ExecPlan for:

- new backends;
- public CLI changes;
- storage schema changes;
- safety-sensitive paste behavior;
- OpenAI network integration;
- refactors that alter module boundaries;
- tasks that require more than one focused implementation pass.

Small typo fixes and tiny test additions do not require an ExecPlan.

## Required sections

Every ExecPlan must include:

1. `Purpose` — user-visible outcome.
2. `Context` — repository files and docs the agent must read first.
3. `Non-goals` — behavior explicitly out of scope.
4. `Milestones` — independently verifiable stages.
5. `Acceptance criteria` — observable pass/fail conditions.
6. `Validation` — exact commands to run.
7. `Progress` — timestamped update log.
8. `Decision log` — decisions and rationale.
9. `Risks` — failure modes and mitigations.
10. `Rollback` — how to revert or disable the feature.

## Rules

- The plan must be understandable without chat history.
- Define project-specific terms in plain language.
- Update the plan as implementation progresses.
- Prefer small milestones that expose missing harness capabilities early.
- If validation cannot run, record why and what was checked instead.
- Do not ask for next steps after each milestone; continue through the plan unless blocked by a real missing input.
